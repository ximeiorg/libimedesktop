//! 上屏文本只能取一次：两个后端都必须如此。
//!
//! 复现方式：上屏一个字之后连续按别的键，`commit_text()` 必须返回 `None`。
//! 之前 libxime 后端直接回读 `committed_text`（常驻字段），于是每按一个键
//! 都把上一次上屏再插一遍。
//!
//! 需要一份真实方案数据：
//!   XIME_RIME_DATA_DIR=/tmp/xime-qrepro cargo test -p xime-rime --test commit_once \
//!     -- --ignored --nocapture

use std::path::PathBuf;

use xime_rime::RimeEngine;

fn data_dir() -> PathBuf {
    std::env::var("XIME_RIME_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp/xime-qrepro"))
}

#[test]
#[ignore = "需要真实方案数据目录（XIME_RIME_DATA_DIR）"]
fn commit_text_is_taken_once() {
    let dir = data_dir();
    assert!(dir.is_dir(), "数据目录不存在：{}", dir.display());
    xime_rime::rime_init_with(&dir, &dir, "xime-test", None).expect("初始化引擎");

    let mut engine = RimeEngine::new_session().expect("创建会话");
    assert!(
        engine.select_schema("wubi86_pinyin"),
        "切换方案失败（数据目录里没有 wubi86_pinyin？）"
    );

    for ch in "ni".chars() {
        engine.process_key(ch as i32, 0);
    }
    engine.process_key(0x20, 0); // 空格选第一个候选

    let first = engine.commit_text();
    assert!(first.is_some(), "选词后应当有上屏");
    println!("上屏 = {first:?}");

    // 关键：再按任意键，不能再取到同一份上屏。
    for key in ['a', 'b'] {
        engine.process_key(key as i32, 0);
        assert_eq!(engine.commit_text(), None, "按 {key} 后不该重复上屏");
    }

    // 退格同理。
    engine.process_key(0xff08, 0);
    assert_eq!(engine.commit_text(), None, "按退格后不该重复上屏");
}
