//! 账号页写 `gui_prefs.json`（自动刷新周期）的回环：临时数据目录 + 进程环境变量。
//!
//! 迁自原 Kit 的集成测试 `accounts_residual_wiring.rs` 的
//! `real_bridge_save_auto_refresh_writes_gui_prefs_json` 搬来。数据目录经环境变量
//! （`SKILLSTAR_DATA_DIR`）指过去，单独一个测试进程去做，不混进库内的测试、不碰真实的 `$HOME`。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "integration test crate: clippy's test exemptions do not reach it; the floor protects production code"
)]

use std::sync::{Mutex, MutexGuard};

use skillstar_native::testing::accounts_save_auto_refresh;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn read_prefs(path: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("read prefs")).expect("valid json")
}

/// 写了只动自己的键、别的键原样留着；关掉写显式 null，「关闭」跨重启保留。
#[test]
fn save_auto_refresh_writes_gui_prefs_json() {
    let _guard: MutexGuard<'static, ()> = ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = std::env::temp_dir().join(format!(
        "ss-gui-nsh-accounts-bridge-{}",
        std::process::id()
    ));
    match std::fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("clear the old sandbox {}: {error}", dir.display()),
    }
    std::fs::create_dir_all(dir.join("config")).expect("create temp data dir");
    let prefs = dir.join("config").join("gui_prefs.json");
    std::fs::write(
        &prefs,
        r#"{"language":"en","accounts_auto_refresh_ms":60000}"#,
    )
    .expect("seed gui_prefs");
    // SAFETY: 集成测试；整个用例里 ENV_LOCK 都被持有，别的测试线程此刻不会读写环境变量。
    unsafe { std::env::set_var("SKILLSTAR_DATA_DIR", &dir) };
    accounts_save_auto_refresh(Some(30_000)).expect("save interval");
    let saved = read_prefs(&prefs);
    assert_eq!(saved["accounts_auto_refresh_ms"], 30_000);
    assert_eq!(saved["language"], "en");
    accounts_save_auto_refresh(None).expect("save off");
    let saved = read_prefs(&prefs);
    assert!(saved["accounts_auto_refresh_ms"].is_null());
    assert_eq!(saved["language"], "en");
    // SAFETY: 同一把 ENV_LOCK；把进程环境恢复给后面的测试。
    unsafe { std::env::remove_var("SKILLSTAR_DATA_DIR") };
    // 沙盒是本测试自己建的临时目录；清不掉也只是留一段垃圾，不影响断言。
    if let Err(error) = std::fs::remove_dir_all(&dir) {
        eprintln!("sandbox {} was not removed: {error}", dir.display());
    }
}
