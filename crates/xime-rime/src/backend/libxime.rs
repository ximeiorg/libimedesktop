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

/// 记下数据目录（libxime 没有单独的 setup 阶段，这里只为对齐接口）。
pub fn setup(traits: &mut Traits) {
    if traits.user_data_dir.is_empty() {
        return;
    }
    let dir = std::path::PathBuf::from(&traits.user_data_dir);
    let _ = USER_DIR.set(dir.clone());
    api().set_data_dir(dir);
}

pub fn initialize(traits: &mut Traits) -> Result<()> {
    setup(traits);
    Ok(())
}

pub fn finalize() {}

pub fn is_maintenance_mode() -> bool {
    false
}

/// 增量部署：把 `*.schema.yaml` 编成码表。
pub fn start_maintenance(_full_check: bool) -> Result<()> {
    let dir = USER_DIR.get().ok_or(Error::ApiNotInitialized)?.clone();
    api()
        .deploy(&dir)
        .map(|_| ())
        .map_err(|error| Error::Init(error.to_string()))
}

pub fn join_maintenance_thread() {}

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
        api()
            .committed_text(self.id)
            .filter(|text| !text.is_empty())
            .map(|text| Commit { text })
    }

    pub fn status(&self) -> Result<Status> {
        let schema_id = api().get_current_schema(self.id).unwrap_or_default();
        let is_composing = api().input(self.id).is_some_and(|input| !input.is_empty());
        Ok(Status {
            is_composing,
            is_ascii_mode: false,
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
    Ok(Session::new(api().create_session()))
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
        self.inner.get_list_size("schema") == 0 && self.inner.get_string("schema/schema_id").is_none()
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
        self.get(key)
            .and_then(|item| item.as_value().map(rime_config::ConfigValue::to_string_value))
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
