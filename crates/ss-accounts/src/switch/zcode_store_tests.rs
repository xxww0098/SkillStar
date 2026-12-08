//! ZCode `enc:` 字段的测试：v1 回环、v2 两种密钥源、写入跟随存储方案。
//!
//! 系统钥匙串一律注入假实现，不碰开发者的钥匙串。缓存按 credentials.json 的
//! 路径与文件戳 keyed，每个测试用自己的临时目录，互不串台。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::switch::{DesktopOs, PathRoots};

use super::{
    CommandOutput, EncError, Keys, Sealer, SystemKeyStore, credential_key, digest, fallback_secret,
    keychain_account, legacy_keys, managed_secret, open, platform_name, seal, seal_v2,
    secret_tool_output, security_output, wincred_password, wincred_target,
};

const LEGACY: [u8; 32] = [7_u8; 32];
/// sha256("vector-key")。
const SYSTEM: [u8; 32] = [
    0x33, 0x75, 0xb9, 0x3f, 0xf7, 0x5a, 0xa8, 0xb2, 0x6d, 0xea, 0x56, 0x87, 0x7a, 0x9c, 0x43, 0x00,
    0x13, 0xd7, 0x78, 0x0b, 0x9d, 0x9e, 0x1e, 0x04, 0x05, 0x23, 0xf2, 0xf2, 0x03, 0x1a, 0xa3, 0x7a,
];
/// 上面那把密钥的指纹。
const SYSTEM_FINGERPRINT: &str = "a19e09b1a7c2a36de83e8fdf";
/// 密钥全 7、nonce 全 1 封 "access-token-1" 的载荷：Node `aes-256-gcm` 生成的已知答案，
/// 与官方客户端封出的是同一个形状。
const OFFICIAL_PAYLOAD: &str = "AQEBAQEBAQEBAQEB.6HrLYMeTMQ-s9VsNTxJArQ.F4Lq0uPMwXq-v7lPXQY";
/// 密钥全 7 的指纹。
const LEGACY_FINGERPRINT: &str = "4bb06f8e4e3a7715d201d573";
const CREDENTIALS: &str = "/Users/dev/.zcode/v2/credentials.json";

/// 假的系统钥匙串：每次读都记一笔，答案可预设。
#[derive(Clone)]
struct FakeStore(Arc<FakeInner>);

struct FakeInner {
    answer: Mutex<Result<Option<String>, EncError>>,
    reads: AtomicUsize,
    seen: Mutex<Vec<PathBuf>>,
}

impl FakeStore {
    fn holding(key: [u8; 32]) -> Self {
        let encoded = URL_SAFE_NO_PAD.encode(key);
        Self::answering(Ok(Some(encoded)))
    }

    fn empty() -> Self {
        Self::answering(Ok(None))
    }

    fn failing(reason: &str) -> Self {
        Self::answering(Err(EncError::KeyUnavailable(reason.to_string())))
    }

    fn answering(answer: Result<Option<String>, EncError>) -> Self {
        Self(Arc::new(FakeInner {
            answer: Mutex::new(answer),
            reads: AtomicUsize::new(0),
            seen: Mutex::new(Vec::new()),
        }))
    }

    fn boxed(&self) -> Box<dyn SystemKeyStore> {
        Box::new(self.clone())
    }

    fn reads(&self) -> usize {
        self.0.reads.load(Ordering::SeqCst)
    }

    fn seen(&self) -> Vec<PathBuf> {
        self.0.seen.lock().expect("seen").clone()
    }
}

impl SystemKeyStore for FakeStore {
    fn read(&self, credentials_path: &Path) -> Result<Option<String>, EncError> {
        self.0.reads.fetch_add(1, Ordering::SeqCst);
        self.0
            .seen
            .lock()
            .expect("seen")
            .push(credentials_path.to_path_buf());
        self.0.answer.lock().expect("answer").clone()
    }
}

/// 一份只认 v1 的密钥集：路径就是这份 credentials.json。
fn legacy_keys_at(dir: &Path, legacy: [u8; 32]) -> Keys {
    Keys::with(&dir.join(".zcode/v2/credentials.json"), legacy, None, None)
}

fn keys_at(dir: &Path, managed: Option<[u8; 32]>, system: Option<Box<dyn SystemKeyStore>>) -> Keys {
    Keys::with(
        &dir.join(".zcode/v2/credentials.json"),
        LEGACY,
        managed,
        system,
    )
}

fn is_key_unavailable(error: &EncError, needle: &str) -> bool {
    matches!(error, EncError::KeyUnavailable(reason) if reason.contains(needle))
}

// ---------------------------------------------------------------------------
// v1
// ---------------------------------------------------------------------------

#[test]
fn a_sealed_value_round_trips_and_has_the_client_format() {
    let sealed = seal(&LEGACY, "access-token-1").expect("seal");
    assert!(sealed.starts_with("enc:v1:"), "{sealed}");
    assert_eq!(sealed.matches('.').count(), 2, "{sealed}");
    assert!(
        !sealed.contains("access-token-1"),
        "the plaintext must not travel"
    );

    let dir = tempfile::tempdir().expect("temp");
    let keys = legacy_keys_at(dir.path(), LEGACY);
    assert_eq!(open(&keys, &sealed).expect("open"), "access-token-1");
}

/// 官方算法在固定输入下的已知答案，三种前缀都读得回来。
#[test]
fn a_value_sealed_by_the_official_algorithm_opens_under_every_prefix() {
    let dir = tempfile::tempdir().expect("temp");
    let v1 = legacy_keys_at(dir.path(), LEGACY);
    assert_eq!(
        open(&v1, &format!("enc:v1:{OFFICIAL_PAYLOAD}")).expect("official v1"),
        "access-token-1"
    );

    let env = keys_at(dir.path(), Some(LEGACY), None);
    assert_eq!(
        open(
            &env,
            &format!("enc:v2:env:{LEGACY_FINGERPRINT}:{OFFICIAL_PAYLOAD}")
        )
        .expect("official v2 env"),
        "access-token-1"
    );

    let os = keys_at(dir.path(), None, Some(FakeStore::holding(LEGACY).boxed()));
    assert_eq!(
        open(
            &os,
            &format!("enc:v2:os:{LEGACY_FINGERPRINT}:{OFFICIAL_PAYLOAD}")
        )
        .expect("official v2 os"),
        "access-token-1"
    );
}

#[test]
fn another_key_cannot_open_it() {
    let sealed = seal(&[1_u8; 32], "secret").expect("seal");
    let dir = tempfile::tempdir().expect("temp");
    let keys = legacy_keys_at(dir.path(), [2_u8; 32]);
    assert_eq!(open(&keys, &sealed), Err(EncError::Decrypt));
}

#[test]
fn a_malformed_value_is_an_error_not_a_plaintext() {
    let dir = tempfile::tempdir().expect("temp");
    let keys = keys_at(
        dir.path(),
        Some(LEGACY),
        Some(FakeStore::holding(SYSTEM).boxed()),
    );
    for value in [
        "plain-token",
        "enc:v1:",
        "enc:v1:aa.bb",
        "enc:v1:aa.bb.cc.dd",
        "enc:v1:@@@.@@@.@@@",
        // 版本不认识、source 不认识、指纹不是 24 位小写十六进制，都是格式错误。
        "enc:v3:os:aaaaaaaaaaaaaaaaaaaaaaaa:aa.bb.cc",
        "enc:v2:keyring:aaaaaaaaaaaaaaaaaaaaaaaa:aa.bb.cc",
        "enc:v2:os:AAAAAAAAAAAAAAAAAAAAAAAA:aa.bb.cc",
        "enc:v2:os:aaaaaaaaaaaaaaaaaaaaaaaa",
        "enc:v2:os:aaaaaaaaaaaaaaaaaaaaaaaa:aa.bb.cc:dd",
        "enc:v2:os:aaaaaaaaaaaaaaaaaaaaaaaa:aa.bb",
    ] {
        assert_eq!(open(&keys, value), Err(EncError::Format), "{value}");
    }
    // 段长度不对（nonce 不是 12 / tag 不是 16）。
    let short = format!(
        "enc:v1:{}.{}.{}",
        URL_SAFE_NO_PAD.encode([0_u8; 8]),
        URL_SAFE_NO_PAD.encode([0_u8; 16]),
        URL_SAFE_NO_PAD.encode(b"x")
    );
    assert_eq!(open(&keys, &short), Err(EncError::Format));
}

#[test]
fn the_fallback_key_material_names_platform_home_and_user() {
    let _sandbox = crate::test_support::Sandbox::new();
    let home = Path::new("/Users/dev");
    assert_eq!(
        fallback_secret("darwin", home, "dev"),
        "zcode-credential-fallback:darwin:/Users/dev:dev"
    );
    // 官方向量钉死 darwin 这串材料。真正用来封存的钥匙跟当前系统走：
    // macOS 是 darwin，Linux 是 linux，Windows 是 win32。
    assert_eq!(
        digest(fallback_secret("darwin", home, "dev").as_bytes()),
        digest(b"zcode-credential-fallback:darwin:/Users/dev:dev")
    );
    let first = credential_key(home, "dev");
    assert_eq!(
        first,
        digest(fallback_secret(platform_name(), home, "dev").as_bytes())
    );
    // 同一个输入给同一把钥匙，换一个输入就换一把。
    assert_eq!(first, credential_key(home, "dev"));
    assert_ne!(first, credential_key(Path::new("/Users/other"), "dev"));
    assert_eq!(first.len(), 32);
}

#[test]
fn the_platform_name_matches_the_client_spelling() {
    let name = platform_name();
    assert!(matches!(name, "darwin" | "win32" | "linux"), "{name}");
}

/// 官方按 [env secret, 去空白的 env secret, 回退材料] 逐个试：三把密钥封的值都
/// 读得回来，封存用的始终是第一把。
#[test]
fn the_legacy_candidates_follow_the_official_order() {
    let _sandbox = crate::test_support::Sandbox::new();
    let home = Path::new("/Users/dev");
    assert_eq!(
        legacy_keys(home, "dev").len(),
        1,
        "没有 env secret 时只有回退材料"
    );

    // SAFETY: test code; the test env lock is held, so environment writes are serialised.
    unsafe { std::env::set_var("ZCODE_CREDENTIAL_SECRET", "  padded-secret  ") };
    let candidates = legacy_keys(home, "dev");
    assert_eq!(candidates.len(), 3);
    assert_eq!(candidates[0], digest(b"  padded-secret  "));
    assert_eq!(candidates[1], digest(b"padded-secret"));
    assert_eq!(
        candidates[2],
        digest(fallback_secret(platform_name(), home, "dev").as_bytes())
    );
    assert_eq!(credential_key(home, "dev"), candidates[0]);

    let dir = tempfile::tempdir().expect("temp");
    let keys = Keys {
        path: dir.path().join("credentials.json"),
        legacy: candidates,
        managed: OnceLock::new(),
        system: None,
    };
    for key in keys.legacy.clone() {
        let sealed = seal(&key, "at-1").expect("seal");
        assert_eq!(open(&keys, &sealed).expect("open"), "at-1");
    }
}

// ---------------------------------------------------------------------------
// v2
// ---------------------------------------------------------------------------

#[test]
fn a_v2_value_opens_with_the_system_key_and_carries_its_fingerprint() {
    let dir = tempfile::tempdir().expect("temp");
    let store = FakeStore::holding(SYSTEM);
    let keys = keys_at(dir.path(), None, Some(store.boxed()));
    let sealed = seal_v2("os", &SYSTEM, "at-linked").expect("seal");
    assert!(
        sealed.starts_with(&format!("enc:v2:os:{SYSTEM_FINGERPRINT}:")),
        "{sealed}"
    );
    assert!(!sealed.contains("at-linked"));

    assert_eq!(open(&keys, &sealed).expect("open"), "at-linked");
    // 读取器拿到的就是这份 credentials.json 的路径。
    assert_eq!(
        store.seen(),
        vec![dir.path().join(".zcode/v2/credentials.json")]
    );
}

#[test]
fn a_v2_value_opens_with_the_managed_secret() {
    let dir = tempfile::tempdir().expect("temp");
    let keys = keys_at(dir.path(), Some(SYSTEM), None);
    let sealed = seal_v2("env", &SYSTEM, "at-managed").expect("seal");
    assert!(
        sealed.starts_with(&format!("enc:v2:env:{SYSTEM_FINGERPRINT}:")),
        "{sealed}"
    );
    assert_eq!(open(&keys, &sealed).expect("open"), "at-managed");
}

/// 拿不到密钥是"密钥读不到"，不是"解密失败"，也不是把值当明文。
///
/// 密钥缓存跟着 credentials.json 的路径走，所以每种情形各用一个目录。
#[test]
fn a_v2_value_without_its_key_is_a_key_error_not_a_decrypt_error() {
    let os = seal_v2("os", &SYSTEM, "at-linked").expect("seal");
    let env = seal_v2("env", &SYSTEM, "at-managed").expect("seal");

    // 没有读取器（测试沙箱、不支持的平台）。
    let dir = tempfile::tempdir().expect("temp");
    let error = open(&keys_at(dir.path(), None, None), &os).expect_err("no store");
    assert!(is_key_unavailable(&error, "读不了"), "{error}");

    // 钥匙串里没有这个条目。
    let dir = tempfile::tempdir().expect("temp");
    let error = open(
        &keys_at(dir.path(), None, Some(FakeStore::empty().boxed())),
        &os,
    )
    .expect_err("missing");
    assert!(is_key_unavailable(&error, "没有"), "{error}");

    // 读取失败（被拒绝）：原因原样带出来。
    let dir = tempfile::tempdir().expect("temp");
    let error = open(
        &keys_at(
            dir.path(),
            None,
            Some(FakeStore::failing("用户拒绝").boxed()),
        ),
        &os,
    )
    .expect_err("denied");
    assert!(is_key_unavailable(&error, "用户拒绝"), "{error}");

    // 密钥与凭据里的指纹对不上（条目被重置过）。
    let dir = tempfile::tempdir().expect("temp");
    let error = open(
        &keys_at(dir.path(), None, Some(FakeStore::holding(LEGACY).boxed())),
        &os,
    )
    .expect_err("rotated");
    assert!(is_key_unavailable(&error, "指纹对不上"), "{error}");

    // 托管密钥缺失。
    let dir = tempfile::tempdir().expect("temp");
    let error = open(&keys_at(dir.path(), None, None), &env).expect_err("no managed secret");
    assert!(is_key_unavailable(&error, "托管密钥"), "{error}");
}

#[test]
fn a_forged_fingerprint_does_not_help_a_wrong_key() {
    // 指纹写成本机密钥的，载荷却是另一把密钥封的：过了指纹这关也解不开。
    let dir = tempfile::tempdir().expect("temp");
    let keys = keys_at(dir.path(), None, Some(FakeStore::holding(SYSTEM).boxed()));
    let forged = format!("enc:v2:os:{SYSTEM_FINGERPRINT}:{OFFICIAL_PAYLOAD}");
    assert_eq!(open(&keys, &forged), Err(EncError::Decrypt));
}

/// 每次账号列表刷新都会新建一份 Keys：系统密钥只随 credentials.json 的文件戳读一次。
#[test]
fn the_system_key_is_read_once_per_file_stamp() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join(".zcode/v2/credentials.json");
    std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    std::fs::write(&path, b"{}").expect("credentials");
    let store = FakeStore::holding(SYSTEM);
    let keys = keys_at(dir.path(), None, Some(store.boxed()));
    let sealed = seal_v2("os", &SYSTEM, "at-linked").expect("seal");
    let again = keys_at(
        dir.path(),
        None,
        Some(FakeStore::failing("不该被读到").boxed()),
    );

    for keys in [&keys, &again, &keys] {
        assert_eq!(open(keys, &sealed).expect("open"), "at-linked");
    }
    assert_eq!(
        store.reads(),
        1,
        "an unchanged file never re-reads the keychain"
    );
}

#[test]
fn a_failed_system_read_is_cached_too() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join(".zcode/v2/credentials.json");
    std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    std::fs::write(&path, b"{}").expect("credentials");
    let store = FakeStore::failing("钥匙串被锁");
    let keys = keys_at(dir.path(), None, Some(store.boxed()));
    let sealed = seal_v2("os", &SYSTEM, "at-linked").expect("seal");

    for _ in 0..3 {
        assert!(open(&keys, &sealed).is_err());
    }
    assert_eq!(
        store.reads(),
        1,
        "a denial must not respawn security on every list"
    );
}

/// 官方重写了 credentials.json（换密钥时会这么做）：缓存的密钥作废，重读一次。
#[test]
fn a_rewritten_credentials_file_invalidates_the_cached_key() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join(".zcode/v2/credentials.json");
    std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    std::fs::write(&path, b"{}").expect("credentials");
    let store = FakeStore::holding(SYSTEM);
    let keys = keys_at(dir.path(), None, Some(store.boxed()));
    let sealed = seal_v2("os", &SYSTEM, "at-linked").expect("seal");
    assert_eq!(open(&keys, &sealed).expect("open"), "at-linked");
    assert_eq!(store.reads(), 1);

    std::fs::write(&path, b"{\"changed\":true}").expect("credentials");
    assert_eq!(open(&keys, &sealed).expect("open"), "at-linked");
    assert_eq!(store.reads(), 2);
}

/// 条目的账号 = credentials.json 绝对路径的 sha256，与官方（keyring）一致。
#[test]
fn keychain_entries_are_named_the_way_the_official_client_names_them() {
    let account = "c11278d0eb95576c101339cd2f2d5cfc31c76f80f22ec3e2e0b271590a60d733";
    assert_eq!(keychain_account(Path::new(CREDENTIALS)), account);
    // Windows：条目名是 {账号}.{服务名}（keyring 的约定），密码是 UTF-16LE。
    assert_eq!(
        wincred_target(Path::new(CREDENTIALS)),
        format!("{account}.ZCode Credential Encryption")
    );
    let key = URL_SAFE_NO_PAD.encode(SYSTEM);
    let utf16: Vec<u8> = key.encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(wincred_password(&utf16).as_deref(), Some(key.as_str()));
    // 也认直接存 UTF-8 的实现；空值不是密码。
    assert_eq!(
        wincred_password(key.as_bytes()).as_deref(),
        Some(key.as_str())
    );
    assert_eq!(wincred_password(b""), None);
    assert_eq!(wincred_password("  \n".as_bytes()), None);
}

#[test]
fn platform_outputs_are_interpreted() {
    let output = |success, code, stdout: &[u8], stderr: &[u8]| CommandOutput {
        success,
        code,
        stdout: stdout.to_vec(),
        stderr: stderr.to_vec(),
    };
    let key = URL_SAFE_NO_PAD.encode(SYSTEM);
    // 成功时 stdout 就是密钥（带换行，由 decode_system_key 去掉）。
    assert_eq!(
        security_output(&output(true, Some(0), format!("{key}\n").as_bytes(), b"")).expect("key"),
        Some(format!("{key}\n"))
    );
    // 退出码 44 是"没有这个条目"。
    assert_eq!(
        security_output(&output(false, Some(44), b"", b"")).expect("missing"),
        None
    );
    // 其它失败带上 stderr。
    let error = security_output(&output(
        false,
        Some(36),
        b"",
        b"User interaction is not allowed.",
    ))
    .expect_err("denied");
    assert!(is_key_unavailable(&error, "User interaction"), "{error}");

    // Linux：退出码非 0 且 stdout 为空即没有条目。
    assert_eq!(
        secret_tool_output(&output(false, Some(1), b"", b"")).expect("missing"),
        None
    );
    assert_eq!(
        secret_tool_output(&output(true, Some(0), key.as_bytes(), b"")).expect("key"),
        Some(key)
    );
}

// ---------------------------------------------------------------------------
// 写入跟随存储方案
// ---------------------------------------------------------------------------

#[test]
fn the_sealer_follows_the_scheme_the_store_already_speaks() {
    let dir = tempfile::tempdir().expect("temp");
    let v2 = format!("enc:v2:os:{SYSTEM_FINGERPRINT}:{OFFICIAL_PAYLOAD}");
    let readable = keys_at(dir.path(), None, Some(FakeStore::holding(SYSTEM).boxed()));

    // 没有旧值、v1 存储、认不出的 v2 前缀：都写 v1。
    for existing in [
        None,
        Some(format!("enc:v1:{OFFICIAL_PAYLOAD}")),
        Some("enc:v2:os:zz:aa.bb.cc".to_string()),
    ] {
        let sealed = readable
            .sealer(existing.as_deref())
            .seal("at")
            .expect("seal");
        assert!(sealed.starts_with("enc:v1:"), "{sealed}");
    }
    // v2 存储且密钥读得到：按 v2 原样写回，指纹不变。
    let sealed = readable.sealer(Some(&v2)).seal("at").expect("seal");
    assert!(
        sealed.starts_with(&format!("enc:v2:os:{SYSTEM_FINGERPRINT}:")),
        "{sealed}"
    );
    assert_eq!(open(&readable, &sealed).expect("open"), "at");

    // v2 存储但密钥读不到（钥匙串被拒）：退回 v1。换一份 credentials.json，
    // 否则命中的还是上面那份文件缓存的密钥。
    let other = tempfile::tempdir().expect("temp");
    let blind = keys_at(other.path(), None, Some(FakeStore::failing("拒绝").boxed()));
    let sealed = blind.sealer(Some(&v2)).seal("at").expect("seal");
    assert!(sealed.starts_with("enc:v1:"), "{sealed}");
}

#[test]
fn the_env_sealer_follows_the_managed_secret() {
    let dir = tempfile::tempdir().expect("temp");
    let env = seal_v2("env", &SYSTEM, "seed").expect("seal");
    let keys = keys_at(dir.path(), Some(SYSTEM), None);
    assert_eq!(
        keys.sealer(Some(&env)),
        Sealer::V2 {
            source: "env",
            key: SYSTEM
        }
    );
    // 托管密钥换了一把：指纹对不上，退回 v1。
    let rotated = keys_at(dir.path(), Some(LEGACY), None);
    assert_eq!(rotated.sealer(Some(&env)), Sealer::Legacy(LEGACY));
}

// ---------------------------------------------------------------------------
// 托管密钥与沙箱
// ---------------------------------------------------------------------------

#[test]
fn the_managed_secret_is_the_env_var_then_its_file_then_the_neighbouring_file() {
    let dir = tempfile::tempdir().expect("temp");
    let secret = dir.path().join("credential-secret");
    std::fs::write(&secret, "x".repeat(40)).expect("secret");
    owner_only(&secret);

    assert_eq!(
        managed_secret(Some(dir.path()), Some("env-secret"), None).as_deref(),
        Some(b"env-secret".as_slice())
    );
    assert_eq!(
        managed_secret(Some(dir.path()), None, Some(&secret)),
        Some(b"x".repeat(40))
    );
    // 没有 env 时读 credentials.json 旁的同名文件。
    assert_eq!(
        managed_secret(Some(dir.path()), None, None),
        Some(b"x".repeat(40))
    );
    assert_eq!(managed_secret(None, None, None), None);
}

#[cfg(unix)]
fn owner_only(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).expect("0600");
}

#[cfg(not(unix))]
fn owner_only(_path: &Path) {}

#[cfg(unix)]
#[test]
fn a_managed_secret_file_readable_by_others_is_refused() {
    let _sandbox = crate::test_support::Sandbox::new();
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp");
    let secret = dir.path().join("credential-secret");
    std::fs::write(&secret, "x".repeat(40)).expect("secret");
    let roots = PathRoots::for_os(DesktopOs::Macos, dir.path().to_path_buf());
    let credentials = dir.path().join("credentials.json");
    let fresh = || Keys::resolve(&roots, &credentials);

    owner_only(&secret);
    assert_eq!(
        fresh().managed_key(),
        Some(digest(b"x".repeat(40).as_slice()))
    );

    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o644)).expect("0644");
    assert_eq!(
        fresh().managed_key(),
        None,
        "group/other-readable is not a managed secret"
    );

    // 太短的文件不算密钥。
    owner_only(&secret);
    std::fs::write(&secret, "short").expect("secret");
    assert_eq!(fresh().managed_key(), None);
}

/// 测试沙箱里永远不去读系统钥匙串。
#[test]
fn a_sandboxed_store_never_gets_a_system_key() {
    let sandbox = crate::test_support::Sandbox::new();
    let roots = PathRoots::from_env();
    assert!(roots.sandbox_home.is_some(), "the sandbox must be active");
    let keys = Keys::resolve(&roots, &sandbox.tool_path(&["credentials.json"]));
    let sealed = seal_v2("os", &SYSTEM, "at").expect("seal");
    let error = open(&keys, &sealed).expect_err("sandboxed");
    assert!(is_key_unavailable(&error, "读不了"), "{error}");
}

#[test]
fn the_real_store_is_wired_outside_the_sandbox() {
    let _sandbox = crate::test_support::Sandbox::new();
    let dir = tempfile::tempdir().expect("temp");
    let roots = PathRoots::for_os(DesktopOs::Macos, dir.path().to_path_buf());
    let keys = Keys::resolve(&roots, &dir.path().join("credentials.json"));
    assert!(
        keys.system.is_some(),
        "the real store is wired outside the sandbox"
    );
    assert_eq!(
        keys.legacy_key(),
        credential_key(&roots.home, &super::current_username())
    );
}
