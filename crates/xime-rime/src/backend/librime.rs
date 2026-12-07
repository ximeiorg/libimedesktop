//! C++ librime 后端。
//!
//! 大部分能力由 `crates/librime` 提供；这里把它**借用视图**（`Option<&str>`、
//! `&[Candidate]`）统一成 owned 结构，使上层拿到的类型与 `backend::libxime`
//! 完全一致，`engine.rs` 不需要任何 `#[cfg]`。

pub use librime::levers::CustomSettings;
pub use librime::{
    create_session as raw_create_session, finalize, full_deploy_and_wait, initialize,
    is_maintenance_mode, join_maintenance_thread, setup, start_maintenance, Config, DeployResult,
    Traits,
};

use librime::get_api;

/// 与 libxime 后端同名的错误类型。
pub type Error = librime::error::Error;
pub type Result<T> = std::result::Result<T, Error>;

// ---------------------------------------------------------------------------
// 会话
// ---------------------------------------------------------------------------

/// librime 会话的包装：把借用返回值统一成 owned。
pub struct Session(librime::Session);

impl Session {
    pub fn session_id(&self) -> librime_sys2::RimeSessionId {
        self.0.session_id()
    }

    pub fn process_key(&mut self, keycode: i32, modifiers: i32) -> bool {
        self.0.process_key(keycode, modifiers)
    }

    pub fn close(&mut self) -> Result<()> {
        self.0.close()
    }

    pub fn context(&self) -> Option<Context> {
        self.0.context().map(Context::from_raw)
    }

    pub fn commit(&self) -> Option<Commit> {
        self.0.commit().map(|commit| Commit {
            text: commit.text().to_string(),
        })
    }

    pub fn status(&self) -> Result<Status> {
        self.0.status().map(|status| Status {
            is_composing: status.is_composing,
            is_ascii_mode: status.is_ascii_mode,
            schema_id: status.schema_id().to_string(),
            schema_name: status.schema_name().to_string(),
        })
    }

    pub fn get_input(&self) -> Option<String> {
        self.0.get_input().map(str::to_string)
    }

    pub fn set_option(&self, option: &str, value: bool) -> Result<()> {
        self.0.set_option(option, value)
    }

    pub fn get_option(&self, option: &str) -> Result<bool> {
        self.0.get_option(option)
    }

    pub fn select_schema(&self, schema_id: &str) -> Result<()> {
        self.0.select_schema(schema_id)
    }

    pub fn simulate_key_sequence(&self, sequence: &str) -> Result<()> {
        self.0.simulate_key_sequence(sequence)
    }
}

pub fn create_session() -> Result<Session> {
    raw_create_session().map(Session)
}

// ---------------------------------------------------------------------------
// 视图
// ---------------------------------------------------------------------------

pub struct Context {
    composition: Composition,
    menu: Menu,
}

impl Context {
    fn from_raw(raw: librime::context::Context) -> Self {
        let composition = {
            let comp = raw.composition();
            Composition {
                length: comp.length,
                cursor_pos: comp.cursor_pos,
                sel_start: comp.sel_start,
                sel_end: comp.sel_end,
                preedit: comp.preedit.map(str::to_string),
            }
        };
        let menu = {
            let menu = raw.menu();
            Menu {
                candidates: menu
                    .candidates
                    .iter()
                    .map(|candidate| Candidate {
                        text: candidate.text.to_string(),
                        comment: candidate.comment.map(str::to_string),
                    })
                    .collect(),
                highlighted_candidate_index: menu.highlighted_candidate_index,
                page_no: menu.page_no,
                is_last_page: menu.is_last_page,
            }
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
// 会话级操作（裸 C API）
// ---------------------------------------------------------------------------

/// 提交当前组合（原始输入）。
pub fn commit_composition(session: &Session) -> bool {
    unsafe {
        let api = get_api();
        if api.is_null() {
            return false;
        }
        match (*api).commit_composition {
            Some(commit) => commit(session.session_id()) != 0,
            None => false,
        }
    }
}

/// 清空组合。
pub fn clear_composition(session: &Session) {
    unsafe {
        let api = get_api();
        if api.is_null() {
            return;
        }
        if let Some(clear) = (*api).clear_composition {
            clear(session.session_id());
        }
    }
}

/// 选中当前页的第 `index` 个候选。
pub fn select_candidate(session: &Session, index: usize) -> bool {
    unsafe {
        let api = get_api();
        if api.is_null() {
            return false;
        }
        if let Some(select) = (*api).select_candidate {
            select(session.session_id(), index) != 0
        } else if let Some(select_on_page) = (*api).select_candidate_on_current_page {
            select_on_page(session.session_id(), index) != 0
        } else {
            false
        }
    }
}

/// 翻页；`backward` 为真时上一页。
pub fn change_page(session: &Session, backward: bool) -> bool {
    unsafe {
        let api = get_api();
        if api.is_null() {
            return false;
        }
        match (*api).change_page {
            Some(change) => change(session.session_id(), i32::from(backward)) != 0,
            None => false,
        }
    }
}

/// 直接设置输入串。
pub fn set_input(session: &Session, input: &str) -> bool {
    unsafe {
        let api = get_api();
        if api.is_null() {
            return false;
        }
        match (*api).set_input {
            Some(set_input) => {
                let Ok(text) = std::ffi::CString::new(input) else {
                    return false;
                };
                set_input(session.session_id(), text.as_ptr()) != 0
            }
            None => false,
        }
    }
}

/// 已部署的方案列表：`(schema_id, 显示名)`。
pub fn schema_list() -> Vec<(String, String)> {
    unsafe {
        let api = get_api();
        if api.is_null() {
            return Vec::new();
        }
        let Some(get_list) = (*api).get_schema_list else {
            return Vec::new();
        };
        let mut list = librime_sys2::RimeSchemaList {
            size: 0,
            list: std::ptr::null_mut(),
        };
        if get_list(&mut list) == 0 {
            return Vec::new();
        }
        let mut result = Vec::with_capacity(list.size);
        for i in 0..list.size {
            let item = list.list.add(i);
            let id = std::ffi::CStr::from_ptr((*item).schema_id)
                .to_string_lossy()
                .to_string();
            let name = std::ffi::CStr::from_ptr((*item).name)
                .to_string_lossy()
                .to_string();
            result.push((id, name));
        }
        if let Some(free) = (*api).free_schema_list {
            free(&mut list);
        }
        result
    }
}

/// librime 版本号。
pub fn version() -> Option<String> {
    unsafe {
        let api = get_api();
        if api.is_null() {
            return None;
        }
        let get_version = (*api).get_version?;
        let ptr = get_version();
        if ptr.is_null() {
            None
        } else {
            std::ffi::CStr::from_ptr(ptr)
                .to_str()
                .ok()
                .map(str::to_string)
        }
    }
}

// ---------------------------------------------------------------------------
// 配置部署与用户词典（原 `librime::levers`，上游只该经过这一层）
// ---------------------------------------------------------------------------

/// 已部署方案的基本信息。
#[derive(Debug, Clone)]
pub struct SchemaInfo {
    pub schema_id: String,
    pub name: String,
}

/// 重新部署某个配置文件（`deploy_config_file`，幂等）。
pub fn deploy_config_file(config_file: &str, version_key: &str) -> bool {
    unsafe {
        let api = get_api();
        if api.is_null() {
            return false;
        }
        let Some(deploy) = (*api).deploy_config_file else {
            return false;
        };
        let Ok(config) = std::ffi::CString::new(config_file) else {
            return false;
        };
        let Ok(version) = std::ffi::CString::new(version_key) else {
            return false;
        };
        deploy(config.as_ptr(), version.as_ptr()) != 0
    }
}

/// 用户资料同步（用户词典快照导出 + 合并回 leveldb）。
pub fn sync_user_data() -> Result<()> {
    librime::sync_user_data()
}

/// 列出全部用户词典名。
pub fn list_user_dicts() -> Vec<String> {
    librime::levers::list_user_dicts()
}

/// 备份用户词典快照到同步目录。
pub fn backup_user_dict(dict_name: &str) -> Result<()> {
    librime::levers::backup_user_dict(dict_name)
}

/// 从快照文件恢复用户词典。
pub fn restore_user_dict(snapshot_file: &str) -> Result<()> {
    librime::levers::restore_user_dict(snapshot_file)
}

/// 导出用户词典为文本（TSV），返回条数。
pub fn export_user_dict(dict_name: &str, text_file: &str) -> Result<i32> {
    librime::levers::export_user_dict(dict_name, text_file)
}

/// 从文本导入用户词典，返回条数。
pub fn import_user_dict(dict_name: &str, text_file: &str) -> Result<i32> {
    librime::levers::import_user_dict(dict_name, text_file)
}
