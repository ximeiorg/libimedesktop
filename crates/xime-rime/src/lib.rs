pub mod key;

mod backend;

pub mod engine;

pub use engine::{
    rime_init, rime_init_with, user_data_dir, Candidate, CandidateList, Composition, RimeEngine, RimeEngineStatus,
    RimeError,
};

pub use backend::{
    Config, CustomSettings, SchemaInfo, backup_user_dict, deploy_config_file, export_user_dict, import_user_dict,
    initialize, join_maintenance_thread, list_user_dicts, restore_user_dict, setup,
    start_maintenance, Traits,
};
