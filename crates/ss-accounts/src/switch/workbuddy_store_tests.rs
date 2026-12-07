//! 信封、受保护字段、主密钥缓存、写锁与登出标记的测试。密钥全是测试用的；仓库里不出现
//! 任何版本的真实主密钥。

use std::time::{Duration, Instant};

use base64::Engine;

use serde_json::{Value, json};

use super::paths::{self, DesktopOs, PathRoots};
use super::{
    AtRestKey, EnvelopeError, BASE64, LockError, aad, at_rest_key, declared_key_id, is_sealed,
    lock_dir, lock_login_file, lock_login_file_for, logout_marker, open, protect, seal,
    seal_with_nonce, sealed_with, unprotect,
};

/// 客户端自己的实现（Node，2026-12-07）对一个已知输入封出的信封：这里必须原样复现。
const VECTOR: &str = "eyJzdWl0ZSI6MSwia2V5SWQiOiJlZDExMDE0YzFkNWI0M2YxIiwibm9uY2UiOiJBQUVDQXdRRkJnY0lDUW9MIiwiYXV0aFRhZyI6InFybU1RN09mN251Vms1T3ZJQmdEdHc9PSIsImNpcGhlcnRleHQiOiJwRjdVcGpLdVFHN1MwWDhEalB1YmRoSWluSCtaQkE9PSJ9";

fn vector_key() -> AtRestKey {
    AtRestKey::from_secret("0123456789abcdef0123456789abcdef")
}

#[test]
fn an_envelope_matches_the_client_s_own_output_byte_for_byte() {
    let key = vector_key();
    assert_eq!(key.key_id(), "ed11014c1d5b43f1");
    // 照客户端的 buildAuthenticatedContextAad 逐字节对：套件号是裸的 u32。
    assert_eq!(
        aad(key.key_id()),
        vec![
            0x57, 0x42, 0x2d, 0x41, 0x41, 0x44, 0x00, 0x01, //
            0x00, 0x00, 0x00, 0x05, 0x57, 0x42, 0x45, 0x56, 0x31, //
            0x00, 0x00, 0x00, 0x06, 0x73, 0x79, 0x6d, 0x2d, 0x76, 0x31, //
            0x00, 0x00, 0x00, 0x01, //
            0x00, 0x00, 0x00, 0x10, 0x65, 0x64, 0x31, 0x31, 0x30, 0x31, 0x34, 0x63, 0x31, 0x64,
            0x35, 0x62, 0x34, 0x33, 0x66, 0x31, //
            0x02, 0x00, 0x00,
        ]
    );

    let wrapper = seal_with_nonce(
        &key,
        "小王的 access token",
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    )
    .expect("seal");

    assert_eq!(wrapper, json!({"$wbEncrypted": 1, "envelope": VECTOR}));
    assert_eq!(open(&key, &wrapper), Ok("小王的 access token".to_string()));
}

#[test]
fn an_envelope_is_bound_to_its_key() {
    let key = AtRestKey::from_secret("ours");
    let wrapper = seal(&key, "access").expect("seal");
    assert!(is_sealed(&wrapper));
    assert_eq!(declared_key_id(&wrapper).as_deref(), Some(key.key_id()));
    // 换一把主密钥：声明就对不上，不去解。
    assert_eq!(
        open(&AtRestKey::from_secret("theirs"), &wrapper),
        Err(EnvelopeError::OtherKey)
    );
    // 信封 base64 里那一层：密文被动过就验不过。
    let text = wrapper["envelope"].as_str().expect("envelope");
    let mut fields: Value =
        serde_json::from_slice(&BASE64.decode(text).expect("base64")).expect("json");
    let ciphertext = BASE64
        .decode(fields["ciphertext"].as_str().expect("ciphertext"))
        .expect("base64");
    let mut forged = ciphertext.clone();
    forged[0] ^= 0x01;
    fields["ciphertext"] = Value::String(BASE64.encode(forged));
    let mut tampered = wrapper.clone();
    tampered["envelope"] = Value::String(BASE64.encode(serde_json::to_vec(&fields).expect("json")));
    assert_eq!(open(&key, &tampered), Err(EnvelopeError::Decrypt));
    // 多一个字节的明文也验不过（密文长度被当成明文长度）。
    let mut stretched = ciphertext;
    stretched.push(0);
    fields["ciphertext"] = Value::String(BASE64.encode(stretched));
    let mut tampered = wrapper.clone();
    tampered["envelope"] = Value::String(BASE64.encode(serde_json::to_vec(&fields).expect("json")));
    assert_eq!(open(&key, &tampered), Err(EnvelopeError::Decrypt));
}

#[test]
fn a_wrapper_that_is_not_a_well_formed_envelope_is_a_format_error() {
    let key = AtRestKey::from_secret("ours");
    let text = BASE64.encode(br#"{"suite":1,"keyId":"x","nonce":"AA","authTag":"AA","ciphertext":"AA"}"#);
    for broken in [
        json!("just a string"),
        json!({"$wbEncrypted": 2, "envelope": text}),
        json!({"$wbEncrypted": 1}),
        json!({"$wbEncrypted": 1, "envelope": "%%%"}),
        json!({"$wbEncrypted": 1, "envelope": BASE64.encode(br#"{"suite":2}"#)}),
        json!({"$wbEncrypted": 1, "envelope": BASE64.encode(br#"not json"#)}),
    ] {
        assert_eq!(open(&key, &broken), Err(EnvelopeError::Format), "{broken}");
        assert_eq!(declared_key_id(&broken), None, "{broken}");
    }
    assert!(!is_sealed(&json!("plain")));
}

#[test]
fn the_protected_fields_are_the_client_s() {
    let key = AtRestKey::from_secret("doc secret");
    let plain = json!({
        "auth": {"accessToken": "access", "refreshToken": "refresh", "tokenType": "Bearer", "domain": "www.workbuddy.cn"},
        "account": {"uid": "uid-1", "nickname": "小王", "phoneNumber": "13800000000", "departmentFullName": "部门"},
        "accounts": [
            {"uid": "uid-1", "nickname": "小王", "pluginEnabled": true},
            {"uid": "uid-2", "nickname": "阿李", "pluginEnabled": false}
        ],
        "allAccounts": [
            {"uid": "uid-1", "nickname": "小王"},
            {"uid": "uid-2", "nickname": "阿李"}
        ]
    });
    let mut document = plain.clone();

    protect(&mut document, &key).expect("protect");

    // 受保护的全成了信封，其余原样；名单里不是对象的项、没有的字段都不碰。
    for sealed in [
        &document["auth"]["accessToken"],
        &document["auth"]["refreshToken"],
        &document["account"]["nickname"],
        &document["account"]["phoneNumber"],
        &document["account"]["departmentFullName"],
        &document["accounts"][0]["nickname"],
        &document["accounts"][1]["nickname"],
        &document["allAccounts"][1]["nickname"],
    ] {
        assert!(is_sealed(sealed), "{sealed}");
    }
    assert_eq!(document["auth"]["tokenType"], "Bearer");
    assert_eq!(document["account"]["uid"], "uid-1");
    assert_eq!(document["accounts"][1]["pluginEnabled"], false);
    // 同一段明文封两次是两个信封（nonce 随机），但都解得开。
    assert_ne!(document["account"]["nickname"], document["allAccounts"][0]["nickname"]);
    assert_eq!(open(&key, &document["allAccounts"][0]["nickname"]), Ok("小王".to_string()));
    assert!(sealed_with(&document, &key));
    assert!(!sealed_with(&document, &AtRestKey::from_secret("theirs")));
    assert!(!sealed_with(&plain, &key), "a plaintext file is not a sealed one");

    unprotect(&mut document, &key).expect("unprotect");
    assert_eq!(document, plain);
    // 封过的再封一次：已是信封的原样留着。
    protect(&mut document, &key).expect("protect");
    let twice = document.clone();
    protect(&mut document, &key).expect("protect");
    assert_eq!(document, twice);
}

#[test]
fn an_unopenable_token_fails_and_an_unopenable_name_is_dropped() {
    let ours = AtRestKey::from_secret("ours");
    let theirs = AtRestKey::from_secret("theirs");
    let mut document = json!({
        "auth": {"accessToken": seal(&ours, "access").expect("seal"), "refreshToken": "refresh"},
        "account": {
            "uid": "uid-1",
            "nickname": seal(&theirs, "小王").expect("seal"),
            "phoneNumber": seal(&ours, "13800000000").expect("seal")
        }
    });

    unprotect(&mut document, &ours).expect("the tokens open");

    assert_eq!(document["auth"]["accessToken"], "access");
    assert_eq!(document["account"]["phoneNumber"], "13800000000");
    assert_eq!(document["account"]["nickname"], Value::Null, "a name that cannot be opened is no name");
    // 令牌是别的主密钥封的：这是错误，不交出半个登录。
    document["auth"]["refreshToken"] = seal(&theirs, "refresh").expect("seal");
    assert_eq!(unprotect(&mut document, &ours), Err(EnvelopeError::OtherKey));
}

#[test]
fn a_mixed_file_does_not_count_as_sealed_with_our_key() {
    let ours = AtRestKey::from_secret("ours");
    let theirs = AtRestKey::from_secret("theirs");
    let mut mixed = json!({"auth": {
        "accessToken": seal(&ours, "access").expect("seal"),
        "refreshToken": seal(&theirs, "refresh").expect("seal")
    }});
    assert!(!sealed_with(&mixed, &ours));
    mixed["auth"]["refreshToken"] = json!({"$wbEncrypted": 1, "envelope": "garbage"});
    assert!(!sealed_with(&mixed, &ours));
}

#[test]
fn the_key_comes_from_the_installed_client_and_a_failed_read_is_remembered() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut roots = PathRoots::for_os(DesktopOs::Macos, dir.path().join("home"));
    roots.sandbox_home = Some(dir.path().join("home"));
    let mut framework = dir.path().join("home/Applications/WorkBuddy.app");
    framework.push("Contents/Frameworks/Electron Framework.framework/Versions/A/Electron Framework");

    // 没装客户端：没有主密钥，这不是错误。
    assert_eq!(paths::workbuddy_framework(&roots), None);
    assert_eq!(at_rest_key(&roots), Ok(None));

    // 装了一份认不出的：如实报错，并且记住这个结果。
    std::fs::create_dir_all(framework.parent().expect("dir")).expect("dir");
    std::fs::write(&framework, b"not a Mach-O at all").expect("framework");
    assert_eq!(paths::workbuddy_framework(&roots), Some(framework.clone()));
    let failed = at_rest_key(&roots).expect_err("unrecognized");
    assert!(
        matches!(&failed, super::KeyError::Unrecognized { path, .. } if path == &framework),
        "{failed}"
    );
    // 再问一次不重扫：认不出的结果按程序文件的戳记住了。
    let scans = super::super::workbuddy_build::SCANS.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(at_rest_key(&roots), Err(failed.clone()));
    assert_eq!(super::super::workbuddy_build::SCANS.load(std::sync::atomic::Ordering::Relaxed), scans);
    // 程序文件变了（升级、换了一份）才重读。
    let mut image = 0xfeedfacf_u32.to_le_bytes().to_vec();
    image.extend_from_slice(&[0_u8; 28]);
    std::fs::write(&framework, image).expect("framework");
    let changed = at_rest_key(&roots).expect_err("still unrecognized");
    assert_ne!(changed, failed);
    assert_eq!(super::super::workbuddy_build::SCANS.load(std::sync::atomic::Ordering::Relaxed), scans + 1);
}

#[test]
fn the_lock_is_the_client_s_and_is_exclusive_while_held() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("auth").join("workbuddy-desktop.info");
    assert_eq!(
        lock_dir(&path),
        dir.path().join("auth/.workbuddy-desktop.info.workbuddy.lock")
    );
    assert_eq!(
        logout_marker(&path),
        dir.path().join("auth/workbuddy-desktop.info.logged-out")
    );

    let held = lock_login_file(&path).expect("lock");
    assert!(lock_dir(&path).is_dir());
    let busy = lock_login_file_for(&path, Duration::ZERO, Duration::from_secs(10))
        .expect_err("someone holds it");
    assert!(matches!(busy, LockError::Busy { ref path } if path.ends_with("workbuddy-desktop.info")));
    drop(held);
    assert!(!lock_dir(&path).exists(), "released");

    // 等一会儿还是拿不到，才说客户端在写；等到一半就不再等下去。
    let _held = lock_login_file(&path).expect("lock");
    let started = Instant::now();
    let busy = lock_login_file_for(&path, Duration::from_millis(120), Duration::from_secs(10))
        .expect_err("held");
    assert!(matches!(busy, LockError::Busy { .. }));
    assert!(started.elapsed() >= Duration::from_millis(100));
}

#[test]
fn a_lock_left_behind_by_a_crashed_client_is_taken_over() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("workbuddy-desktop.info");
    let lost = lock_login_file(&path).expect("lock");
    std::mem::forget(lost);
    assert!(lock_dir(&path).is_dir());

    // 还没过期（按 10 秒算）：照旧等不到。
    assert!(lock_login_file_for(&path, Duration::ZERO, Duration::from_secs(10)).is_err());
    // 过了客户端的 10 秒：清掉重取。
    let taken = lock_login_file_for(&path, Duration::ZERO, Duration::ZERO).expect("stale lock");
    drop(taken);
    assert!(!lock_dir(&path).exists());
}

#[test]
fn a_lock_path_that_is_a_file_does_not_hang() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("workbuddy-desktop.info");
    std::fs::write(lock_dir(&path), "not a directory").expect("file");

    let error = lock_login_file_for(&path, Duration::from_millis(10), Duration::ZERO).expect_err("busy");

    assert!(matches!(error, LockError::Busy { .. }));
    assert_eq!(std::fs::read_to_string(lock_dir(&path)).expect("file"), "not a directory");
}

#[test]
fn a_lock_cannot_be_made_where_the_login_file_cannot_live() {
    // 父目录的位置上是个文件：父目录和锁目录都建不出来，这不是「客户端在写」。
    let dir = tempfile::tempdir().expect("temp dir");
    let blocker = dir.path().join("file");
    std::fs::write(&blocker, "in the way").expect("file");
    let path = blocker.join("workbuddy-desktop.info");

    let error = lock_login_file(&path).expect_err("no directory");

    assert!(
        matches!(error, LockError::Io { ref reason, .. } if !reason.is_empty()),
        "{error}"
    );
}
