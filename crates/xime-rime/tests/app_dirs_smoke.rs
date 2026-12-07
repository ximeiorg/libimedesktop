//! 用「真实安装目录」验证后端能出候选。
//!
//! ```sh
//! XIME_SHARED_DIR="$PWD/../XimeYi/dist/XimeYi.app/Contents/SharedSupport/rime" \
//! XIME_USER_DIR="$HOME/Library/Application Support/XimeYi/rime" \
//!   cargo test -p xime-rime --test app_dirs_smoke --no-default-features --features libxime \
//!   -- --ignored --nocapture
//! ```
use std::path::PathBuf;

use xime_rime::RimeEngine;

fn dir(name: &str, fallback: &str) -> PathBuf {
    std::env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(fallback))
}

#[test]
#[ignore = "需要真实安装目录（XIME_SHARED_DIR / XIME_USER_DIR）"]
fn candidates_come_up_with_real_dirs() {
    let shared = dir("XIME_SHARED_DIR", "/tmp/xime-qrepro");
    let user = dir("XIME_USER_DIR", "/tmp/xime-qrepro");
    println!("shared={} user={}", shared.display(), user.display());

    xime_rime::rime_init_with(&shared, &user, "XimeYi", None).expect("初始化引擎");
    let mut engine = RimeEngine::new_session().expect("创建会话");

    let schemas = engine.get_schema_list();
    println!("方案数 = {}", schemas.len());
    assert!(!schemas.is_empty(), "没有可用方案");

    let target = std::env::var("XIME_SCHEMA").unwrap_or_else(|_| {
        schemas
            .iter()
            .find(|(id, _)| id == "wubi86_pinyin" || id == "wubi86")
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| schemas[0].0.clone())
    });
    assert!(engine.select_schema(&target), "切换方案失败：{target}");
    println!("方案 = {target}");

    for ch in "ni".chars() {
        engine.process_key(ch as i32, 0);
    }
    let list = engine.get_candidates();
    println!("候选 = {:?}", list.candidates.iter().take(5).map(|c| &c.text).collect::<Vec<_>>());
    assert!(!list.candidates.is_empty(), "输入 ni 没有候选");
}
