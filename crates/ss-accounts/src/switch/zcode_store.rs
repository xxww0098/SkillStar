//! ZCode 的 `enc:` 字段：格式、密钥与读写。
//!
//! ZCode 的 credentials.json 里每个值都带版本前缀，两代并存：
//!
//! * `enc:v1:{nonce}.{tag}.{ciphertext}`：AES-256-GCM，密钥是一串 secret 的
//!   SHA-256。官方按 [env secret, 去空白的 env secret, 回退材料] 逐个试；回退
//!   材料是 "zcode-credential-fallback:{platform}:{home}:{username}"。
//! * `enc:v2:{source}:{fingerprint}:{nonce}.{tag}.{ciphertext}`（官方 4.x 起）：
//!   同一个原语，但密钥不再由材料推出来，而是随机生成后另存，前缀里记着它存在
//!   哪（`os` = 系统钥匙串，`env` = 托管密钥）以及它的指纹。
//!
//! v2 的 `os` 密钥在系统钥匙串里：service 是 "ZCode Credential Encryption"，
//! 账号是 credentials.json 绝对路径的 SHA-256。**只读不写**：条目由官方客户端
//! 创建，这里读不到就是读不到（D-072 的只读豁免）。
//!
//! 三段 base64 都是 URL-safe 无填充：12 字节 nonce、16 字节 GCM tag、密文。
//! 封存时 tag 单独摊成一段，与客户端一致。
//!
//! 写入跟随这份存储当前说的方案：已是 v2 且那把密钥读得到，就按 v2 原样写回
//! （官方用主密钥直接解，不依赖回退材料两边算得一样）；否则写 v1，官方 4.x
//! 仍按回退材料认它。
//!
//! 不可解析的值一律报错，不原样返回：原样返回会让"写进去了"变成假象。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use super::paths::PathRoots;

pub(crate) const V1_PREFIX: &str = "enc:v1:";
pub(crate) const V2_PREFIX: &str = "enc:v2:";
/// 官方客户端放在系统钥匙串里的服务名。
const SYSTEM_SERVICE: &str = "ZCode Credential Encryption";
/// 托管密钥文件：与 credentials.json 同目录。
const MANAGED_FILE: &str = "credential-secret";
const ENV_SECRET: &str = "ZCODE_CREDENTIAL_SECRET";
const ENV_SECRET_FILE: &str = "ZCODE_CREDENTIAL_SECRET_FILE";

/// 加解密失败的原因。凭据进了这个类型就不再是明文，也不打印明文。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum EncError {
    #[error("ZCode 凭据密文格式无效")]
    Format,
    #[error("ZCode 凭据解密失败，密钥与写入环境不一致")]
    Decrypt,
    #[error("ZCode 凭据密钥读不到：{0}")]
    KeyUnavailable(String),
    #[error("加密 ZCode 凭据失败")]
    Encrypt,
    #[error("ZCode 凭据不是有效 UTF-8")]
    Utf8,
}

// ---------------------------------------------------------------------------
// 原语：两代共用的 AES-256-GCM
// ---------------------------------------------------------------------------

/// `{nonce}.{tag}.{ciphertext}`：随机 12 字节 nonce，tag 单独摊成一段。
fn seal_payload(key: &[u8; 32], plaintext: &str) -> Result<String, EncError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| EncError::Encrypt)?;
    let mut nonce = [0_u8; 12];
    for byte in &mut nonce {
        *byte = rand::random::<u8>();
    }
    let mut sealed = cipher
        .encrypt(Nonce::from_slice(&nonce), plaintext.as_bytes())
        .map_err(|_| EncError::Encrypt)?;
    if sealed.len() < 16 {
        return Err(EncError::Encrypt);
    }
    let tag = sealed.split_off(sealed.len() - 16);
    Ok([
        URL_SAFE_NO_PAD.encode(nonce),
        URL_SAFE_NO_PAD.encode(tag),
        URL_SAFE_NO_PAD.encode(sealed),
    ]
    .join("."))
}

/// 拆开的一段密文。
struct Payload {
    nonce: [u8; 12],
    tag: [u8; 16],
    ciphertext: Vec<u8>,
}

/// 拆 `{nonce}.{tag}.{ciphertext}`；段数、字符集或长度不对都是格式错误。
fn split_payload(rest: &str) -> Result<Payload, EncError> {
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|part| !is_base64url(part)) {
        return Err(EncError::Format);
    }
    let decode = |part: &str| URL_SAFE_NO_PAD.decode(part).map_err(|_| EncError::Format);
    let nonce: [u8; 12] = decode(parts[0])?.try_into().map_err(|_| EncError::Format)?;
    let tag: [u8; 16] = decode(parts[1])?.try_into().map_err(|_| EncError::Format)?;
    let ciphertext = decode(parts[2])?;
    if ciphertext.is_empty() {
        return Err(EncError::Format);
    }
    Ok(Payload {
        nonce,
        tag,
        ciphertext,
    })
}

fn open_payload(key: &[u8; 32], payload: &Payload) -> Result<String, EncError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| EncError::Decrypt)?;
    let mut sealed = payload.ciphertext.clone();
    sealed.extend_from_slice(&payload.tag);
    let plain = cipher
        .decrypt(Nonce::from_slice(&payload.nonce), sealed.as_ref())
        .map_err(|_| EncError::Decrypt)?;
    String::from_utf8(plain).map_err(|_| EncError::Utf8)
}

fn is_base64url(part: &str) -> bool {
    part.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn digest(secret: &[u8]) -> [u8; 32] {
    let hashed = Sha256::digest(secret);
    let mut key = [0_u8; 32];
    key.copy_from_slice(&hashed);
    key
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 密钥的指纹：SHA-256 的前 24 个十六进制字符，与官方一致。
fn key_fingerprint(key: &[u8; 32]) -> String {
    hex(&Sha256::digest(key))[..24].to_string()
}

// ---------------------------------------------------------------------------
// 封存：v1 与 v2
// ---------------------------------------------------------------------------

/// 按某个方案封一段明文。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sealer {
    /// v1：官方 4.x 之前的格式，也是 v2 密钥读不到时的回退。
    Legacy([u8; 32]),
    /// v2：跟随这份存储当前的 source 与密钥。
    V2 { source: &'static str, key: [u8; 32] },
}

impl Sealer {
    pub(crate) fn seal(&self, plaintext: &str) -> Result<String, EncError> {
        match self {
            Self::Legacy(key) => seal(key, plaintext),
            Self::V2 { source, key } => seal_v2(source, key, plaintext),
        }
    }
}

/// 按 v1 封一段明文。
pub(crate) fn seal(key: &[u8; 32], plaintext: &str) -> Result<String, EncError> {
    Ok(format!("{V1_PREFIX}{}", seal_payload(key, plaintext)?))
}

/// 按 v2 封一段明文：source 与密钥指纹写进前缀。
pub(crate) fn seal_v2(source: &str, key: &[u8; 32], plaintext: &str) -> Result<String, EncError> {
    Ok(format!(
        "{V2_PREFIX}{source}:{}:{}",
        key_fingerprint(key),
        seal_payload(key, plaintext)?
    ))
}

// ---------------------------------------------------------------------------
// 解密：一个值，按前缀挑密钥
// ---------------------------------------------------------------------------

/// 解开 credentials.json 里的一个值。
pub(crate) fn open(keys: &Keys, value: &str) -> Result<String, EncError> {
    if let Some(rest) = value.strip_prefix(V2_PREFIX) {
        return open_v2(keys, rest);
    }
    let Some(rest) = value.strip_prefix(V1_PREFIX) else {
        return Err(EncError::Format);
    };
    open_v1(keys, rest)
}

/// v1：官方的候选密钥逐个试，第一把解得开就用它。
fn open_v1(keys: &Keys, rest: &str) -> Result<String, EncError> {
    let payload = split_payload(rest)?;
    keys.legacy
        .iter()
        .find_map(|key| open_payload(key, &payload).ok())
        .ok_or(EncError::Decrypt)
}

/// v2：`{source}:{fingerprint}:{payload}`，source 决定密钥从哪来。
fn open_v2(keys: &Keys, rest: &str) -> Result<String, EncError> {
    let Some((source, fingerprint, payload)) = split_v2(rest) else {
        return Err(EncError::Format);
    };
    // 先验载荷再去取密钥：坏载荷是格式错误，不该为它跑一趟钥匙串。
    let payload = split_payload(payload)?;
    let key = keys.key_for(source, fingerprint)?;
    open_payload(&key, &payload)
}

/// v2 前缀之后的三段：source 只能是 os / env，指纹是 24 位小写十六进制。
fn split_v2(rest: &str) -> Option<(&'static str, &str, &str)> {
    let mut parts = rest.split(':');
    let (Some(source), Some(fingerprint), Some(payload), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let source = match source {
        "os" => "os",
        "env" => "env",
        _ => return None,
    };
    let is_fingerprint = fingerprint.len() == 24
        && fingerprint
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    (is_fingerprint && !payload.is_empty()).then_some((source, fingerprint, payload))
}

// ---------------------------------------------------------------------------
// 密钥：v1 候选、v2 托管密钥、v2 系统钥匙串密钥
// ---------------------------------------------------------------------------

/// 解开这份 credentials.json 里任何一个值所需的全部密钥。
pub(crate) struct Keys {
    /// 这份 credentials.json 在哪：钥匙串条目的账号、托管密钥文件的位置都由它定。
    path: PathBuf,
    /// v1 的候选密钥，顺序与官方一致；第一把也是 v1 封存用的。
    legacy: Vec<[u8; 32]>,
    /// v2 `env` 源的密钥（托管密钥的 SHA-256），用到才解析。
    managed: OnceLock<Option<[u8; 32]>>,
    /// v2 `os` 源的密钥读取器。测试沙箱里是 None：沙箱不碰系统钥匙串。
    system: Option<Box<dyn SystemKeyStore>>,
}

impl Keys {
    /// 生产用的密钥集：从进程环境与这份 credentials.json 的位置解析。
    pub(crate) fn resolve(roots: &PathRoots, credentials_path: &Path) -> Self {
        Self {
            path: credentials_path.to_path_buf(),
            legacy: legacy_keys(&roots.home, &current_username()),
            managed: OnceLock::new(),
            system: roots
                .sandbox_home
                .is_none()
                .then(|| Box::new(SystemStore) as Box<dyn SystemKeyStore>),
        }
    }

    /// 测试用的密钥集：路径与三样密钥都直接给。
    #[cfg(test)]
    pub(crate) fn with(
        credentials_path: &Path,
        legacy: [u8; 32],
        managed: Option<[u8; 32]>,
        system: Option<Box<dyn SystemKeyStore>>,
    ) -> Self {
        Self {
            path: credentials_path.to_path_buf(),
            legacy: vec![legacy],
            managed: OnceLock::from(managed),
            system,
        }
    }

    /// v1 封存用的那把密钥。
    pub(crate) fn legacy_key(&self) -> [u8; 32] {
        self.legacy[0]
    }

    /// 这份存储当前说的方案：已是 v2 且那把密钥读得到，就按 v2 原样封回去
    /// （官方用主密钥直接解）；其余情况写 v1。
    pub(crate) fn sealer(&self, existing: Option<&str>) -> Sealer {
        let legacy = || Sealer::Legacy(self.legacy_key());
        let Some(rest) = existing.and_then(|value| value.strip_prefix(V2_PREFIX)) else {
            return legacy();
        };
        let Some((source, fingerprint, _)) = split_v2(rest) else {
            return legacy();
        };
        self.key_for(source, fingerprint)
            .ok()
            .map(|key| Sealer::V2 { source, key })
            .unwrap_or_else(legacy)
    }

    /// v2 某个 source 的密钥，并且必须与凭据里记的指纹对得上。
    fn key_for(&self, source: &str, fingerprint: &str) -> Result<[u8; 32], EncError> {
        let key = match source {
            "env" => self.managed_key().ok_or_else(|| {
                EncError::KeyUnavailable(
                    "这份凭据按托管密钥（ZCODE_CREDENTIAL_SECRET）封存，当前进程里找不到它"
                        .to_string(),
                )
            })?,
            "os" => self.system_key()?,
            _ => return Err(EncError::Format),
        };
        if key_fingerprint(&key) != fingerprint {
            return Err(EncError::KeyUnavailable(
                "密钥与凭据里的指纹对不上，钥匙串条目或托管密钥可能已被重置".to_string(),
            ));
        }
        Ok(key)
    }

    /// v2 `env` 源：环境变量，或 credentials.json 旁的 `credential-secret`。
    fn managed_key(&self) -> Option<[u8; 32]> {
        *self.managed.get_or_init(|| {
            let env_secret = std::env::var(ENV_SECRET)
                .ok()
                .filter(|value| !value.is_empty());
            let env_file = std::env::var_os(ENV_SECRET_FILE)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from);
            managed_secret(
                self.path.parent(),
                env_secret.as_deref(),
                env_file.as_deref(),
            )
            .map(|secret| digest(&secret))
        })
    }

    /// v2 `os` 源：系统钥匙串里的那把密钥，按文件戳缓存。
    fn system_key(&self) -> Result<[u8; 32], EncError> {
        let Some(store) = self.system.as_ref() else {
            return Err(EncError::KeyUnavailable(
                "这份凭据由系统钥匙串加密封存，当前环境（测试沙箱或该平台）读不了".to_string(),
            ));
        };
        match cached_system_key(&self.path, store.as_ref())? {
            SystemKeyState::Ready(key) => Ok(key),
            SystemKeyState::Missing => Err(EncError::KeyUnavailable(
                "系统钥匙串里没有 ZCode 的凭据密钥条目".to_string(),
            )),
            SystemKeyState::Failed(reason) => Err(EncError::KeyUnavailable(reason)),
        }
    }
}

/// `enc:v2:os:` 的密钥所在地：系统钥匙串。
///
/// 只读。生产实现按平台走 `/usr/bin/security`、Credential Manager 或
/// `secret-tool`；测试注入假实现，不碰开发者的钥匙串。
pub(crate) trait SystemKeyStore: Send + Sync {
    /// 密钥的 base64url 文本（32 字节）；条目不存在是 None。
    fn read(&self, credentials_path: &Path) -> Result<Option<String>, EncError>;
}

/// 一次系统钥匙串读取的结果，连失败一起缓存：条目不在、被拒绝，都不该让每次
/// 账号列表刷新再起一个 `security` 进程。
#[derive(Debug, Clone, PartialEq, Eq)]
enum SystemKeyState {
    Missing,
    Failed(String),
    Ready([u8; 32]),
}

/// 文件戳：credentials.json 一变，缓存的密钥就作废（官方换密钥时会重写它）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    modified: Option<std::time::SystemTime>,
    len: Option<u64>,
}

fn stamp(path: &Path) -> FileStamp {
    std::fs::metadata(path)
        .map(|meta| FileStamp {
            modified: meta.modified().ok(),
            len: Some(meta.len()),
        })
        .unwrap_or_default()
}

/// 每份 credentials.json 一格：记着上次读时的文件戳（None = 还没读过）与读到的状态。
type KeyCache = Mutex<HashMap<PathBuf, (Option<FileStamp>, SystemKeyState)>>;

static SYSTEM_KEYS: OnceLock<KeyCache> = OnceLock::new();

fn cached_system_key(path: &Path, store: &dyn SystemKeyStore) -> Result<SystemKeyState, EncError> {
    // 先记文件戳再读：读的过程中文件变了，下一次一定重读。
    let stamp = stamp(path);
    let mut cache = SYSTEM_KEYS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = cache
        .entry(path.to_path_buf())
        .or_insert_with(|| (None, SystemKeyState::Missing));
    if entry.0 != Some(stamp) {
        entry.1 = match store.read(path) {
            Ok(Some(raw)) => decode_system_key(&raw)
                .map(SystemKeyState::Ready)
                .unwrap_or_else(|error| SystemKeyState::Failed(error.to_string())),
            Ok(None) => SystemKeyState::Missing,
            Err(error) => SystemKeyState::Failed(error.to_string()),
        };
        entry.0 = Some(stamp);
    }
    Ok(entry.1.clone())
}

/// 系统钥匙串里的密钥：官方存的是 32 字节随机数的 base64url（43 个字符）。
fn decode_system_key(raw: &str) -> Result<[u8; 32], EncError> {
    let text = raw.trim();
    let invalid =
        || EncError::KeyUnavailable("系统钥匙串里的 ZCode 凭据密钥不是预期的形态".to_string());
    if text.len() != 43 || !is_base64url(text) {
        return Err(invalid());
    }
    let decoded = URL_SAFE_NO_PAD.decode(text).map_err(|_| invalid())?;
    decoded.try_into().map_err(|_| invalid())
}

/// 托管密钥：环境变量优先，其次是环境变量指向的文件，最后是 credentials.json
/// 旁的 `credential-secret`（必须是仅属主可读的常规文件，32–4096 字节）。
fn managed_secret(
    dir: Option<&Path>,
    env_secret: Option<&str>,
    env_file: Option<&Path>,
) -> Option<Vec<u8>> {
    if let Some(secret) = env_secret {
        return Some(secret.as_bytes().to_vec());
    }
    match env_file {
        Some(path) => read_secret_file(path, SecretFileMode::Unchecked),
        None => read_secret_file(&dir?.join(MANAGED_FILE), SecretFileMode::OwnerOnly),
    }
}

/// 环境变量指向的文件不看权限位；旁边的 `credential-secret` 必须仅属主可读。
enum SecretFileMode {
    Unchecked,
    OwnerOnly,
}

fn read_secret_file(path: &Path, mode: SecretFileMode) -> Option<Vec<u8>> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || (matches!(mode, SecretFileMode::OwnerOnly) && !owner_only(&metadata))
    {
        return None;
    }
    let body = std::fs::read(path).ok()?;
    // 官方按 UTF-8 字节数卡 32–4096。
    (32..=4096).contains(&body.len()).then_some(body)
}

#[cfg(unix)]
fn owner_only(metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o077 == 0
}

#[cfg(not(unix))]
fn owner_only(_metadata: &std::fs::Metadata) -> bool {
    true
}

// ---------------------------------------------------------------------------
// v1 的密钥材料
// ---------------------------------------------------------------------------

/// 这个平台该用哪个名字拼回退密钥（与官方客户端的命名一致）。
pub(crate) fn platform_name() -> &'static str {
    match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    }
}

/// 回退密钥的材料：平台 + home + 用户名。
pub(crate) fn fallback_secret(platform: &str, home: &Path, username: &str) -> String {
    format!(
        "zcode-credential-fallback:{platform}:{}:{username}",
        home.to_string_lossy()
    )
}

/// v1 的候选密钥，顺序与官方一致：env secret、去空白的 env secret、回退材料。
/// 第一把也是 v1 封存用的。
pub(crate) fn legacy_keys(home: &Path, username: &str) -> Vec<[u8; 32]> {
    let env = std::env::var(ENV_SECRET)
        .ok()
        .filter(|value| !value.is_empty());
    let mut candidates = Vec::new();
    if let Some(env) = env.as_deref() {
        candidates.push(digest(env.as_bytes()));
    }
    if let Some(trimmed) = env
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        candidates.push(digest(trimmed.as_bytes()));
    }
    candidates.push(digest(
        fallback_secret(platform_name(), home, username).as_bytes(),
    ));
    candidates
}

/// v1 的第一把候选密钥。生产代码走 [Keys]（候选全带上），只有测试直接拿它封值。
#[cfg(test)]
pub(crate) fn credential_key(home: &Path, username: &str) -> [u8; 32] {
    legacy_keys(home, username)[0]
}

/// 当前用户名（平台环境变量各有各的写法）。
pub(crate) fn current_username() -> String {
    ["USER", "USERNAME", "LOGNAME"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(|value| value.trim().to_string())
        .find(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

// ---------------------------------------------------------------------------
// 系统钥匙串
// ---------------------------------------------------------------------------

/// 生产用的读取器：条目命名与官方客户端（keyring 库的约定）一致。
struct SystemStore;

impl SystemKeyStore for SystemStore {
    fn read(&self, credentials_path: &Path) -> Result<Option<String>, EncError> {
        system::read(credentials_path)
    }
}

/// 钥匙串条目的账号：credentials.json 绝对路径的 SHA-256，十六进制。
#[cfg_attr(
    not(any(target_os = "macos", target_os = "windows", target_os = "linux", test)),
    allow(
        dead_code,
        reason = "the macOS, Windows and Linux stores call it; on any other system only tests do"
    )
)]
fn keychain_account(credentials_path: &Path) -> String {
    hex(&Sha256::digest(
        credentials_path.to_string_lossy().as_bytes(),
    ))
}

#[cfg(target_os = "macos")]
mod system {
    use std::path::Path;

    use super::super::antigravity_credential::{CommandRunner, SystemRunner};
    use super::{CommandOutput, EncError, SYSTEM_SERVICE, keychain_account, security_output};

    const SECURITY_PROGRAM: &str = "/usr/bin/security";

    pub(super) fn read(credentials_path: &Path) -> Result<Option<String>, EncError> {
        let account = keychain_account(credentials_path);
        let args = [
            "find-generic-password",
            "-s",
            SYSTEM_SERVICE,
            "-a",
            account.as_str(),
            "-w",
        ];
        let output = SystemRunner.run(SECURITY_PROGRAM, &args).map_err(|error| {
            EncError::KeyUnavailable(format!("执行 macOS Keychain 读取失败: {error}"))
        })?;
        security_output(&CommandOutput::from(&output))
    }
}

/// 一条钥匙串命令的输出，按纯数据解读：测试不必为此起子进程。
#[cfg(any(target_os = "macos", target_os = "linux", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct CommandOutput {
    success: bool,
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

#[cfg(any(target_os = "macos", target_os = "linux", test))]
impl From<&std::process::Output> for CommandOutput {
    fn from(output: &std::process::Output) -> Self {
        Self {
            success: output.status.success(),
            code: output.status.code(),
            stdout: output.stdout.clone(),
            stderr: output.stderr.clone(),
        }
    }
}

/// `security find-generic-password -w` 的输出：成功时 stdout 是密码本身（带换行），
/// 退出码 44 是"没有这个条目"，其余是钥匙串被锁或用户拒绝。
#[cfg(any(target_os = "macos", test))]
fn security_output(output: &CommandOutput) -> Result<Option<String>, EncError> {
    let utf8 = |output: &CommandOutput| {
        String::from_utf8(output.stdout.clone())
            .map(Some)
            .map_err(|_| {
                EncError::KeyUnavailable("系统钥匙串里的 ZCode 凭据密钥不是有效 UTF-8".to_string())
            })
    };
    if output.success {
        return utf8(output);
    }
    if output.code == Some(44) {
        return Ok(None);
    }
    Err(EncError::KeyUnavailable(format!(
        "macOS 钥匙串无法读取（可能被锁定，或在授权框里点了拒绝）: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

/// Windows 凭据管理器的条目名：keyring 的约定是 `{账号}.{服务名}`。
#[cfg(any(target_os = "windows", test))]
fn wincred_target(credentials_path: &Path) -> String {
    format!("{}.{SYSTEM_SERVICE}", keychain_account(credentials_path))
}

/// Windows 凭据里存的密码：keyring 的写法是 UTF-16LE（ASCII 文本表现为奇数字节
/// 全 0），也认直接存 UTF-8 的实现。
#[cfg(any(target_os = "windows", test))]
fn wincred_password(bytes: &[u8]) -> Option<String> {
    let utf16 = bytes.len().is_multiple_of(2)
        && !bytes.is_empty()
        && bytes.iter().skip(1).step_by(2).all(|byte| *byte == 0);
    let units: Vec<u16> = if utf16 {
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect()
    } else {
        std::str::from_utf8(bytes).ok()?.encode_utf16().collect()
    };
    let text = String::from_utf16(&units).ok()?;
    let trimmed = text.trim().to_string();
    (!trimmed.is_empty()).then_some(trimmed)
}

#[cfg(target_os = "windows")]
mod system {
    use std::path::Path;

    use super::super::antigravity_wincred::read_generic;
    use super::{EncError, wincred_password, wincred_target};

    pub(super) fn read(credentials_path: &Path) -> Result<Option<String>, EncError> {
        let bytes = read_generic(&wincred_target(credentials_path)).map_err(|error| {
            EncError::KeyUnavailable(format!("读取 Windows 凭据管理器失败: {error}"))
        })?;
        Ok(bytes.as_deref().and_then(wincred_password))
    }
}

/// `secret-tool lookup` 的输出：退出码非 0 且 stdout 为空即"没有这个条目"。
#[cfg(any(target_os = "linux", test))]
fn secret_tool_output(output: &CommandOutput) -> Result<Option<String>, EncError> {
    if output.success {
        return String::from_utf8(output.stdout.clone())
            .map(Some)
            .map_err(|_| {
                EncError::KeyUnavailable("系统钥匙串里的 ZCode 凭据密钥不是有效 UTF-8".to_string())
            });
    }
    if output.stdout.is_empty() {
        return Ok(None);
    }
    Err(EncError::KeyUnavailable(format!(
        "读取 Linux Secret Service 失败: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

#[cfg(target_os = "linux")]
mod system {
    use std::path::Path;
    use std::process::Command;

    use super::{CommandOutput, EncError, SYSTEM_SERVICE, keychain_account, secret_tool_output};

    const SECRET_TOOL: &str = "secret-tool";

    pub(super) fn read(credentials_path: &Path) -> Result<Option<String>, EncError> {
        let account = keychain_account(credentials_path);
        let output = Command::new(SECRET_TOOL)
            .args([
                "lookup",
                "service",
                SYSTEM_SERVICE,
                "username",
                account.as_str(),
            ])
            .output()
            .map_err(|_| {
                EncError::KeyUnavailable(
                    "读取 ZCode 凭据密钥需要 libsecret 的 secret-tool，或改用 ZCODE_CREDENTIAL_SECRET"
                        .to_string(),
                )
            })?;
        secret_tool_output(&CommandOutput::from(&output))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod system {
    use std::path::Path;

    use super::EncError;

    pub(super) fn read(_credentials_path: &Path) -> Result<Option<String>, EncError> {
        Err(EncError::KeyUnavailable(
            "这个平台没有读取系统钥匙串的实现，请改用 ZCODE_CREDENTIAL_SECRET".to_string(),
        ))
    }
}

#[cfg(test)]
#[path = "zcode_store_tests.rs"]
mod tests;
