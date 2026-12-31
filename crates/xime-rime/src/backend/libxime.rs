//! 纯 Rust 后端（`../../libxime/crates/api`）。
//!
//! 对外暴露与 `backend::librime` 完全一致的名字和语义，`RimeEngine` 无需区分。
//! 所有会话共用进程内唯一的一台 `XimeApi`（libxime 的 API 是实例式的，
//! 而引擎层是进程级单例）。

use std::sync::{Mutex, MutexGuard, OnceLock};

use libxime_api::XimeApi;

/// 进程级引擎实例。
static API: OnceLock<Mutex<XimeApi>> = OnceLock::new();

/// 用户数据目录（libxime 的 API 不暴露读回接口，这里自己记一份）。
static USER_DIR: OnceLock<std::path::PathBuf> = OnceLock::new();

/// 随包（只读）数据目录：用户目录缺方案时从这里复制。
static SHARED_DIR: OnceLock<std::path::PathBuf> = OnceLock::new();

fn api() -> MutexGuard<'static, XimeApi> {
    API.get_or_init(|| Mutex::new(XimeApi::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 与 librime 的 `librime::Error` 同名同用途的错误类型。
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("rime API 未初始化")]
    ApiNotInitialized,
    #[error("初始化失败：{0}")]
    Init(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// 部署结果（与 librime 一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeployResult {
    Success,
    Failure,
}

/// 初始化参数。libxime 只需要两个数据目录，其余字段保留接口形状。
pub struct Traits {
    shared_data_dir: String,
    user_data_dir: String,
    #[allow(dead_code)]
    distribution_name: String,
    #[allow(dead_code)]
    log_dir: Option<String>,
}

impl Traits {
    pub fn new() -> Self {
        Self {
            shared_data_dir: String::new(),
            user_data_dir: String::new(),
            distribution_name: String::new(),
            log_dir: None,
        }
    }

    pub fn set_shared_data_dir(&mut self, path: &str) -> &mut Self {
        self.shared_data_dir = path.to_string();
        self
    }

    pub fn set_user_data_dir(&mut self, path: &str) -> &mut Self {
        self.user_data_dir = path.to_string();
        self
    }

    pub fn set_distribution_name(&mut self, name: &str) -> &mut Self {
        self.distribution_name = name.to_string();
        self
    }

    pub fn set_distribution_code_name(&mut self, _name: &str) -> &mut Self {
        self
    }

    pub fn set_distribution_version(&mut self, _version: &str) -> &mut Self {
        self
    }

    pub fn set_app_name(&mut self, _name: &str) -> &mut Self {
        self
    }

    pub fn set_min_log_level(&mut self, _level: i32) -> &mut Self {
        self
    }

    pub fn set_log_dir(&mut self, dir: &str) -> &mut Self {
        self.log_dir = Some(dir.to_string());
        self
    }
}

impl Default for Traits {
    fn default() -> Self {
        Self::new()
    }
}

/// 记下数据目录（libxime 没有单独的 setup 阶段，这里只为对齐接口）。
pub fn setup(traits: &mut Traits) {
    if traits.shared_data_dir.is_empty() && traits.user_data_dir.is_empty() {
        return;
    }
    if !traits.user_data_dir.is_empty() {
        let _ = USER_DIR.set(std::path::PathBuf::from(&traits.user_data_dir));
    }
    if !traits.shared_data_dir.is_empty() {
        let _ = SHARED_DIR.set(std::path::PathBuf::from(&traits.shared_data_dir));
    }
}

pub fn initialize(traits: &mut Traits) -> Result<()> {
    setup(traits);
    let dir = USER_DIR.get().ok_or(Error::ApiNotInitialized)?.clone();
    std::fs::create_dir_all(&dir).map_err(|error| Error::Init(error.to_string()))?;

    // libxime 只在 data_dir 里找 `<id>.schema.yaml`，而 rime 的惯例是「共享目录
    // 只读 + 用户目录可写」。用户目录还没有方案时，先把随包数据复制进来，
    // 否则既部署不出码表，也切不了方案（表现就是「打什么都出不来候选」）。
    if !has_schema(&dir) {
        if let Some(shared) = SHARED_DIR.get() {
            if has_schema(shared) {
                copy_tree(shared, &dir).map_err(|error| Error::Init(error.to_string()))?;
            }
        }
    }

    api().set_data_dir(dir.clone());

    // 部署不能占着按键路径那把锁，也不该卡启动：编码表要几秒，而本函数在
    // InputMethodKit 主线程上跑。放到后台线程，用独立的 XimeApi 实例部署。
    // 只认自己的产物标记：目录里的 `.table.bin` 可能是 C++ 引擎编的，
    // libxime 读不通会现场重编（首个会话要二十多秒）。
    if !has_own_artifacts(&dir) {
        std::thread::spawn(move || {
            if let Err(error) = deploy_now(&dir) {
                eprintln!("[xime-rime] libxime 后台部署失败：{error}");
            }
        });
    }
    Ok(())
}

/// 同步部署一次并写产物标记（`full_check` 维护 / 手工重新部署用）。
fn deploy_now(dir: &std::path::Path) -> Result<()> {
    let mut deployer = XimeApi::new();
    deployer.set_data_dir(dir.to_path_buf());
    deployer
        .deploy(dir)
        .map_err(|error| Error::Init(error.to_string()))?;
    let marker = dir.join(DEPLOY_MARKER);
    if let Some(parent) = marker.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&marker, b"libxime\n");
    Ok(())
}

pub fn finalize() {}

pub fn is_maintenance_mode() -> bool {
    false
}

/// `full_check = true` 时同步部署（`RimeEngine::deploy` / `redeploy` 依赖
/// 它拿到真实结果）；否则交给 [`initialize`] 的后台线程，不阻塞调用方。
pub fn start_maintenance(full_check: bool) -> Result<()> {
    if !full_check {
        return Ok(());
    }
    let dir = USER_DIR.get().ok_or(Error::ApiNotInitialized)?.clone();
    deploy_now(&dir)
}

pub fn join_maintenance_thread() {}

/// 目录里有没有方案文件。
fn has_schema(dir: &std::path::Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .ends_with(".schema.yaml")
        })
    })
}

/// 是否已经用当前版本的纯 Rust 引擎部署过。
///
/// 除了「部署过」标记，还要看两件事：
/// 1. 编译产物格式版本：引擎升级改了编译逻辑后，旧的 `*.table.bin` 必须重编，
///    否则候选排序会和参考实现对不上；
/// 2. 源数据是否比部署标记更新：随包词典/方案升级（宿主 `ensure_bundled_rime_data`
///    把内容变过的文件复制进用户目录）或用户改了配置后，旧产物同样必须重编，
///    否则候选词还是旧词库（表现为「升级了 rime-wubi 但词库没变」）。
fn has_own_artifacts(dir: &std::path::Path) -> bool {
    let marker = dir.join(DEPLOY_MARKER);
    if !marker.is_file() || !libxime_api::compile_format_matches(dir) {
        return false;
    }
    let Ok(marker_mtime) = marker.metadata().and_then(|meta| meta.modified()) else {
        return false;
    };
    !has_newer_source(dir, marker_mtime)
}

/// 数据目录里是否存在比部署标记更新的 yaml 源文件。
///
/// 只看编译要用到的 `*.yaml` / `*.yml`，并跳过 `build/`（编译产物）、
/// `*.userdb/`（运行期高频变动）和隐藏文件。
fn has_newer_source(dir: &std::path::Path, marker_mtime: std::time::SystemTime) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "build" || name.ends_with(".userdb") {
            continue;
        }
        let path = entry.path();
        match entry.file_type() {
            Ok(file_type) if file_type.is_dir() => {
                if has_newer_source(&path, marker_mtime) {
                    return true;
                }
            }
            Ok(file_type) if file_type.is_file() => {
                if !(name.ends_with(".yaml") || name.ends_with(".yml")) {
                    continue;
                }
                if let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) {
                    if modified > marker_mtime {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

const DEPLOY_MARKER: &str = "build/.libxime-deployed";

#[cfg(test)]
mod deploy_state_tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn unique_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("xime-rime-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn set_mtime(path: &std::path::Path, time: SystemTime) {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(time)
            .unwrap();
    }

    #[test]
    fn newer_source_forces_redeploy() {
        let dir = unique_dir("deploy-state");
        std::fs::create_dir_all(dir.join("build")).unwrap();
        std::fs::write(
            dir.join("build").join(libxime_api::COMPILE_FORMAT_FILE),
            format!("{}\n", libxime_api::COMPILE_FORMAT),
        )
        .unwrap();
        let marker = dir.join(DEPLOY_MARKER);
        std::fs::write(&marker, b"libxime\n").unwrap();

        assert!(has_own_artifacts(&dir), "刚部署完应视为最新");

        // 随包词典升级后文件比部署标记新 → 必须重新部署
        let dict = dir.join("wubi86.dict.yaml");
        std::fs::write(&dict, "---\nname: wubi86\n...\n").unwrap();
        let now = SystemTime::now();
        set_mtime(&marker, now);
        set_mtime(&dict, now + Duration::from_secs(5));
        assert!(!has_own_artifacts(&dir), "源数据更新后必须重新部署");

        // 用户词典（*.userdb）运行期变动不应触发部署
        std::fs::create_dir_all(dir.join("wubi86.userdb")).unwrap();
        let userdb = dir.join("wubi86.userdb").join("CURRENT");
        std::fs::write(&userdb, "x").unwrap();
        set_mtime(&userdb, now + Duration::from_secs(20));
        set_mtime(&marker, now + Duration::from_secs(10));
        assert!(has_own_artifacts(&dir), "userdb 变动不应要求重新部署");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 复制随包数据：用户定制与既有部署产物不动。
fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)?.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.ends_with(".custom.yaml") || name_str == "build" || name_str.starts_with('.') {
            continue;
        }
        let src = entry.path();
        let dest = to.join(&name);
        if src.is_dir() {
            std::fs::create_dir_all(&dest)?;
            copy_tree(&src, &dest)?;
        } else if src.is_file() {
            std::fs::copy(&src, &dest)?;
        }
    }
    Ok(())
}

pub fn full_deploy_and_wait() -> DeployResult {
    match start_maintenance(true) {
        Ok(()) => DeployResult::Success,
        Err(_) => DeployResult::Failure,
    }
}

/// 已部署的方案：扫描 `<user_dir>/*.schema.yaml`，读 `schema/name`。
pub fn schema_list() -> Vec<(String, String)> {
    let Some(dir) = USER_DIR.get() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(id) = name.strip_suffix(".schema.yaml") else {
            continue;
        };
        let display = XimeApi::load_schema_config_cached(&path)
            .ok()
            .and_then(|config| config.get_string("schema/name"))
            .unwrap_or_else(|| id.to_string());
        list.push((id.to_string(), display));
    }
    list.sort();
    list
}

pub fn version() -> Option<String> {
    Some(env!("CARGO_PKG_VERSION").to_string())
}

// ---------------------------------------------------------------------------
// 会话
// ---------------------------------------------------------------------------

pub struct Session {
    id: u64,
    /// 已取走的提交序号：`committed_text` 会一直留在会话里，
    /// 这里模拟 librime `commit()` 的「取一次就没了」语义。
    last_commit_serial: std::cell::Cell<u64>,
}

impl Session {
    fn new(id: u64) -> Self {
        Self {
            id,
            last_commit_serial: std::cell::Cell::new(0),
        }
    }

    pub fn process_key(&mut self, keycode: i32, modifiers: i32) -> bool {
        api().process_key(self.id, keycode as u32, modifiers)
    }

    pub fn close(&mut self) -> Result<()> {
        api().destroy_session(self.id);
        Ok(())
    }

    pub fn context(&self) -> Option<Context> {
        api().get_context(self.id).map(Context::from_raw)
    }

    pub fn commit(&self) -> Option<Commit> {
        // libxime 的 `committed_text` 是常驻字段（读多少次都是同一份），
        // librime 的 `commit()` 则是「取一次就没了」。用上屏序号比对，
        // 把语义对齐过来——否则每按一个键都会把上一次上屏再插一遍。
        let serial = api().commit_serial(self.id)?;
        if serial <= self.last_commit_serial.get() {
            return None;
        }
        let text = api().committed_text(self.id)?;
        if text.is_empty() {
            return None;
        }
        self.last_commit_serial.set(serial);
        Some(Commit { text })
    }

    pub fn status(&self) -> Result<Status> {
        let schema_id = api().get_current_schema(self.id).unwrap_or_default();
        let is_composing = api().input(self.id).is_some_and(|input| !input.is_empty());
        Ok(Status {
            is_composing,
            // 必须读引擎的真实选项：以前写死 false，导致 `ToggleAsciiMode`
            // 每次都算出 new_mode=true，一旦切到英文就再也切不回中文。
            is_ascii_mode: api().get_option("ascii_mode"),
            schema_id,
            schema_name: String::new(),
        })
    }

    pub fn get_input(&self) -> Option<String> {
        api().input(self.id)
    }

    pub fn set_option(&self, option: &str, value: bool) -> Result<()> {
        api().set_option(option, value);
        Ok(())
    }

    pub fn get_option(&self, option: &str) -> Result<bool> {
        Ok(api().get_option(option))
    }

    pub fn select_schema(&self, schema_id: &str) -> Result<()> {
        if api().switch_schema(self.id, schema_id) {
            Ok(())
        } else {
            Err(Error::Init(format!("切换方案失败：{schema_id}")))
        }
    }

    pub fn simulate_key_sequence(&self, sequence: &str) -> Result<()> {
        for ch in sequence.chars() {
            api().process_key(self.id, ch as u32, 0);
        }
        Ok(())
    }
}

pub fn create_session() -> Result<Session> {
    if API.get().is_none() {
        return Err(Error::ApiNotInitialized);
    }
    let id = api().create_session();
    // librime 建会话时会沿用 `default.yaml` 里 `schema_list` 的第一项；libxime
    // 不会——不显式切一次，会话就没有可用方案，敲什么都只进组合区、没有候选。
    if let Some(schema) = default_schema_id() {
        api().switch_schema(id, &schema);
    }
    Ok(Session::new(id))
}

/// 默认方案：`user.yaml` 的 `var/previously_selected_schema`（仍在启用列表里时
/// 优先，对齐 librime/Switcher 恢复上次方案的行为）→ `default.custom.yaml` 的
/// `schema_list` 第一项 → `default.yaml` 的同名字段 → 目录里第一个
/// `*.schema.yaml`。
fn default_schema_id() -> Option<String> {
    let dir = USER_DIR.get()?;
    let previous = rime_config::Config::load_from_file(dir.join("user.yaml"))
        .ok()
        .and_then(|config| config.get_string("var/previously_selected_schema"))
        .filter(|id| !id.is_empty());
    for name in ["default.custom.yaml", "default.yaml"] {
        let path = dir.join(name);
        if !path.is_file() {
            continue;
        }
        let config = rime_config::Config::load_from_file(&path).ok()?;
        let fix_order = config
            .get_bool("switcher/fix_schema_list_order")
            .unwrap_or(false);
        let list = config
            .get_list("patch/schema_list")
            .or_else(|| config.get_list("schema_list"));
        if let Some(list) = list {
            if !fix_order {
                if let Some(previous) = previous.as_deref() {
                    if list_contains_schema(list, previous) {
                        return Some(previous.to_string());
                    }
                }
            }
            if let Some(id) = first_schema_in(list) {
                return Some(id);
            }
        }
    }
    let mut schemas: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .strip_suffix(".schema.yaml")
                .map(str::to_string)
        })
        .collect();
    schemas.sort();
    schemas.into_iter().next()
}

fn list_contains_schema(list: &rime_config::ConfigList, schema_id: &str) -> bool {
    list.iter().any(|item| {
        item.as_map()
            .and_then(|map| map.get_value("schema"))
            .is_some_and(|value| value.to_string_value() == schema_id)
    })
}

fn first_schema_in(list: &rime_config::ConfigList) -> Option<String> {
    list.iter().find_map(|item| {
        item.as_map()
            .and_then(|map| map.get_value("schema"))
            .map(|value| value.to_string_value())
    })
}

// ---------------------------------------------------------------------------
// 视图（owned：libxime 每次取上下文都是新数据）
// ---------------------------------------------------------------------------

pub struct Context {
    composition: Composition,
    menu: Menu,
}

impl Context {
    fn from_raw(raw: libxime_api::XimeContext) -> Self {
        let composition = Composition {
            length: raw.composition.chars().count(),
            cursor_pos: raw.caret_pos,
            sel_start: 0,
            sel_end: 0,
            preedit: Some(raw.preedit.clone()).filter(|text| !text.is_empty()),
        };
        let menu = Menu {
            candidates: raw
                .candidates
                .iter()
                .zip(raw.candidate_comments.iter())
                .map(|(text, comment)| Candidate {
                    text: text.clone(),
                    comment: Some(comment.clone()).filter(|value| !value.is_empty()),
                })
                .collect(),
            highlighted_candidate_index: raw.highlighted_candidate,
            page_no: 0,
            is_last_page: true,
        };
        Self { composition, menu }
    }

    pub fn composition(&self) -> &Composition {
        &self.composition
    }

    pub fn menu(&self) -> &Menu {
        &self.menu
    }
}

pub struct Composition {
    pub length: usize,
    pub cursor_pos: usize,
    pub sel_start: usize,
    pub sel_end: usize,
    pub preedit: Option<String>,
}

pub struct Menu {
    pub candidates: Vec<Candidate>,
    pub highlighted_candidate_index: usize,
    pub page_no: usize,
    pub is_last_page: bool,
}

pub struct Candidate {
    pub text: String,
    pub comment: Option<String>,
}

pub struct Commit {
    text: String,
}

impl Commit {
    pub fn text(&self) -> &str {
        &self.text
    }
}

pub struct Status {
    pub is_composing: bool,
    pub is_ascii_mode: bool,
    schema_id: String,
    schema_name: String,
}

impl Status {
    pub fn schema_id(&self) -> &str {
        &self.schema_id
    }

    pub fn schema_name(&self) -> &str {
        &self.schema_name
    }
}

// ---------------------------------------------------------------------------
// 会话级操作（librime 后端里是裸 C API）
// ---------------------------------------------------------------------------

pub fn commit_composition(session: &Session) -> bool {
    api().commit(session.id).is_some()
}

pub fn clear_composition(session: &Session) {
    api().set_input(session.id, "");
}

pub fn select_candidate(session: &Session, index: usize) -> bool {
    api().select_candidate_on_page(session.id, index)
}

pub fn change_page(session: &Session, backward: bool) -> bool {
    if backward {
        api().page_up(session.id)
    } else {
        api().page_down(session.id)
    }
}

pub fn set_input(session: &Session, input: &str) -> bool {
    api().set_input(session.id, input)
}

// ---------------------------------------------------------------------------
// 配置部署与用户词典
// ---------------------------------------------------------------------------

/// 已部署方案的基本信息。
#[derive(Debug, Clone)]
pub struct SchemaInfo {
    pub schema_id: String,
    pub name: String,
}

/// libxime 的 `deploy` 一次编完全部方案配置，这里无需额外动作。
pub fn deploy_config_file(_config_file: &str, _version_key: &str) -> bool {
    true
}

/// 用户资料同步：librime 的 `sync_user_data` 会把用户词典写成快照并与
/// leveldb 合并。libxime 没有同名 API，这里用「导出快照 → 再导入」走一遍同样
/// 的落盘路径，多端拿到的 `sync/user_dict/*.userdb.txt` 与 C++ 版一致。
pub fn sync_user_data() -> Result<()> {
    let dir = USER_DIR.get().ok_or(Error::ApiNotInitialized)?;
    let sync_dir = dir.join("sync").join("user_dict");
    std::fs::create_dir_all(&sync_dir).map_err(|error| Error::Init(error.to_string()))?;
    for name in list_user_dicts() {
        let snapshot = sync_dir.join(format!("{name}.userdb.txt"));
        let snapshot = snapshot.to_string_lossy().into_owned();
        export_user_dict(&name, &snapshot)?;
        import_user_dict(&name, &snapshot)?;
    }
    Ok(())
}

/// 列出全部用户词典名：扫 `<user_dir>/*.userdb` 与 `*.userdb.txt`。
pub fn list_user_dicts() -> Vec<String> {
    let Some(dir) = USER_DIR.get() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            name.strip_suffix(".userdb")
                .or_else(|| name.strip_suffix(".userdb.txt"))
                .map(str::to_string)
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// 备份用户词典：导出到 `<user_dir>/sync/user_dict/<name>.userdb.txt`。
pub fn backup_user_dict(dict_name: &str) -> Result<()> {
    let dir = USER_DIR.get().ok_or(Error::ApiNotInitialized)?;
    let target_dir = dir.join("sync").join("user_dict");
    std::fs::create_dir_all(&target_dir).map_err(|error| Error::Init(error.to_string()))?;
    let snapshot = target_dir.join(format!("{dict_name}.userdb.txt"));
    export_user_dict(dict_name, &snapshot.to_string_lossy())?;
    Ok(())
}

/// 从快照恢复：快照文件名即词典名。
pub fn restore_user_dict(snapshot_file: &str) -> Result<()> {
    let path = std::path::Path::new(snapshot_file);
    let Some(name) = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".userdb.txt"))
    else {
        return Err(Error::Init(format!("快照文件名不认识：{snapshot_file}")));
    };
    let count = api()
        .restore_user_dict_file(name, path)
        .map_err(|error| Error::Init(error.to_string()))?;
    if count == 0 {
        return Err(Error::Init("恢复后词典为空".to_string()));
    }
    Ok(())
}

/// 导出用户词典为文本（TSV），返回条数。
pub fn export_user_dict(dict_name: &str, text_file: &str) -> Result<i32> {
    let count = api()
        .export_user_dict(dict_name, text_file)
        .map_err(|error| Error::Init(error.to_string()))?;
    Ok(count as i32)
}

/// 从文本导入用户词典，返回条数。
pub fn import_user_dict(dict_name: &str, text_file: &str) -> Result<i32> {
    let count = api()
        .import_user_dict_file(dict_name, text_file)
        .map_err(|error| Error::Init(error.to_string()))?;
    Ok(count as i32)
}

// ---------------------------------------------------------------------------
// 配置读取 / 写入
// ---------------------------------------------------------------------------

/// 已部署配置的只读视图（读 `<user>/build/<id>.{schema,}yaml`）。
pub struct Config {
    inner: rime_config::Config,
}

impl Config {
    /// 打开某方案的生效配置（部署产物）。
    pub fn open_schema(schema_id: &str) -> Result<Self> {
        Self::open_deployed(schema_id)
    }

    /// 打开任意已部署配置文件，`stem` 不带扩展名。
    pub fn open_deployed(stem: &str) -> Result<Self> {
        let dir = USER_DIR.get().ok_or(Error::ApiNotInitialized)?;
        let candidates = [
            dir.join("build").join(format!("{stem}.schema.yaml")),
            dir.join("build").join(format!("{stem}.yaml")),
            dir.join(format!("{stem}.schema.yaml")),
            dir.join(format!("{stem}.yaml")),
        ];
        for path in candidates {
            if path.is_file() {
                let inner = rime_config::Config::load_from_file(&path)
                    .map_err(|error| Error::Init(error.to_string()))?;
                return Ok(Self { inner });
            }
        }
        Err(Error::Init(format!("找不到已部署的配置：{stem}")))
    }

    pub fn is_empty(&self) -> bool {
        self.inner.get_list_size("schema") == 0
            && self.inner.get_string("schema/schema_id").is_none()
    }

    pub fn get_string(&self, key: &str) -> Option<String> {
        self.inner.get_string(key)
    }

    pub fn get_int(&self, key: &str) -> Option<i32> {
        self.inner.get_int(key).map(|value| value as i32)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.inner.get_bool(key)
    }

    pub fn get_double(&self, key: &str) -> Option<f64> {
        self.inner.get_double(key)
    }

    pub fn list_len(&self, key: &str) -> usize {
        self.inner.get_list_size(key)
    }
}

/// 用户侧配置的读写（`<config_id>.custom.yaml` 的 `patch:` 段）。
pub struct CustomSettings {
    path: std::path::PathBuf,
    config: rime_config::Config,
    #[allow(dead_code)]
    generator_id: String,
}

impl CustomSettings {
    pub fn new(config_id: &str, generator_id: &str) -> Result<Self> {
        let dir = USER_DIR.get().ok_or(Error::ApiNotInitialized)?;
        let path = dir.join(format!("{config_id}.custom.yaml"));
        let config = if path.is_file() {
            rime_config::Config::load_from_file(&path)
                .map_err(|error| Error::Init(error.to_string()))?
        } else {
            rime_config::Config::from_yaml_str("patch: {}\n")
                .map_err(|error| Error::Init(error.to_string()))?
        };
        Ok(Self {
            path,
            config,
            generator_id: generator_id.to_string(),
        })
    }

    fn get(&self, key: &str) -> Option<&rime_config::ConfigItem> {
        self.config.get_item(&format!("patch/{key}"))
    }

    pub fn get_string(&self, key: &str) -> Option<String> {
        self.get(key).and_then(|item| {
            item.as_value()
                .map(rime_config::ConfigValue::to_string_value)
        })
    }

    pub fn get_int(&self, key: &str) -> Option<i32> {
        self.get(key).and_then(|item| {
            item.as_value().and_then(|value| match value {
                rime_config::ConfigValue::Int(value) => Some(*value as i32),
                rime_config::ConfigValue::Double(value) => Some(*value as i32),
                rime_config::ConfigValue::String(text) => text.parse().ok(),
                _ => None,
            })
        })
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(|item| {
            item.as_value().and_then(|value| match value {
                rime_config::ConfigValue::Bool(value) => Some(*value),
                _ => None,
            })
        })
    }

    pub fn set_int(&self, key: &str, value: i32) -> Result<()> {
        self.set_value(key, rime_config::ConfigValue::from(value))
    }

    pub fn set_bool(&self, key: &str, value: bool) -> Result<()> {
        self.set_value(key, rime_config::ConfigValue::from(value))
    }

    pub fn set_string(&self, key: &str, value: &str) -> Result<()> {
        self.set_value(key, rime_config::ConfigValue::from(value))
    }

    fn set_value(&self, key: &str, value: impl Into<rime_config::ConfigItem>) -> Result<()> {
        // 保存走「读 → 改 → 写」，`Config` 是值语义，这里用内部可变保存。
        let mut config = self.config.clone();
        config.set_item(&format!("patch/{key}"), value.into());
        config
            .save_to_file(&self.path)
            .map_err(|error| Error::Init(error.to_string()))
    }

    pub fn save(&self) -> Result<()> {
        self.config
            .save_to_file(&self.path)
            .map_err(|error| Error::Init(error.to_string()))
    }
}
