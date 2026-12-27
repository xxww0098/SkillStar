#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "performance benchmark harness"
)]

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use ss_core::translation;

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct EnvGuard {
    prev_data: Option<std::ffi::OsString>,
    prev_home: Option<std::ffi::OsString>,
}

impl EnvGuard {
    fn new(root: &std::path::Path) -> Self {
        let prev_data = std::env::var_os("SKILLSTAR_DATA_DIR");
        let prev_home = std::env::var_os("SKILLSTAR_TOOL_SYNC_HOME");
        // SAFETY: serialized by ENV_LOCK across tests in this binary.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", root.join("data"));
            std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", root.join("home"));
        }
        Self {
            prev_data,
            prev_home,
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        // SAFETY: serialized by ENV_LOCK across tests in this binary.
        unsafe {
            match self.prev_data.take() {
                Some(v) => std::env::set_var("SKILLSTAR_DATA_DIR", v),
                None => std::env::remove_var("SKILLSTAR_DATA_DIR"),
            }
            match self.prev_home.take() {
                Some(v) => std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", v),
                None => std::env::remove_var("SKILLSTAR_TOOL_SYNC_HOME"),
            }
        }
    }
}

#[test]
#[ignore = "performance benchmark"]
fn bench_translation_cache_lookup_and_save() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    // Seed 2,000 entries
    let mut initial = HashMap::with_capacity(2_000);
    for i in 0..2_000 {
        initial.insert(
            format!("Skill description number {i} for autonomous coding workflows and benchmarks"),
            format!("用于自主编程工作流和基准测试的技能描述编号 {i}"),
        );
    }
    let pairs: Vec<(String, String)> = initial.into_iter().collect();
    let sample_keys: Vec<String> = pairs.iter().take(200).map(|(k, _)| k.clone()).collect();
    translation::remember_many(
        pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())),
        "zh-CN",
    );

    // Warm lookup benchmark: 10,000 lookups
    let t0 = Instant::now();
    let mut hits = 0usize;
    for round in 0..50 {
        for key in &sample_keys {
            if translation::lookup(key, "zh-CN").is_some() {
                hits += 1;
            }
            let _ = round;
        }
    }
    let lookup_elapsed = t0.elapsed();

    // Save benchmark: 20 remember_many batches of 4 items
    let t1 = Instant::now();
    for batch in 0..20 {
        let items: Vec<(String, String)> = (0..4)
            .map(|j| {
                (
                    format!("New benchmark entry {batch}-{j} describing a tool"),
                    format!("新的基准测试条目 {batch}-{j} 描述一个工具"),
                )
            })
            .collect();
        translation::remember_many(
            items.iter().map(|(k, v)| (k.as_str(), v.as_str())),
            "zh-CN",
        );
    }
    let save_elapsed = t1.elapsed();

    println!(
        "BENCH ss-core::translation_lookup_10k = {:.3} ms (hits={hits})",
        lookup_elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "BENCH ss-core::translation_save_20x4 = {:.3} ms",
        save_elapsed.as_secs_f64() * 1000.0
    );
}
