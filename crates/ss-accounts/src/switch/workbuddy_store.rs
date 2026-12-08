//! WorkBuddy 客户端的凭据保护（sym-v1）：信封长什么样、怎么开怎么封，以及登录文件
//! 周边的几样约定——主密钥从哪来、写锁、登出标记。
//!
//! 信封是一次 AES-256-GCM 密封：`{"$wbEncrypted":1,"envelope":"<base64>"}`，base64 里是
//! JSON `{suite:1, keyId, nonce, authTag, ciphertext}`（后三项是标准 base64：12 字节
//! nonce、16 字节 tag、密文）。附加认证数据（AAD）由套件名 `WBEV1`、算法名 `sym-v1`、
//! 版本号和 keyId 拼成，所以信封换了主密钥、换了字段都验不过。主密钥见
//! [`super::workbuddy_build`]。
//!
//! 客户端**认明文**：受保护字段里是普通字符串时它照常读，读到后自己封好再把文件写回。
//! 所以写回时能封就封；封不了写明文，客户端也不会不认（D-130）。
//!
//! 写锁与登出标记是客户端自己的两样约定（它的 `withCredentialFileLock` 与
//! `getLogoutMarkerPath`）：写登录文件时持锁，换了登录要撤掉登出标记。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::paths::{self, PathRoots};
use super::workbuddy_build::{AtRestKey, KeyError, read_key};

/// 开信封、封信封途中的失败。哪一步都不带明文或密钥。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum EnvelopeError {
    #[error("WorkBuddy 的加密信封格式不对")]
    Format,
    #[error("WorkBuddy 的加密信封是另一把主密钥封的")]
    OtherKey,
    #[error("WorkBuddy 的加密信封解不开")]
    Decrypt,
    #[error("加密 WorkBuddy 的凭据失败")]
    Encrypt,
}

// ---------------------------------------------------------------------------
// 主密钥：从用户自己装的那份客户端程序里读，按程序文件的戳缓存
// ---------------------------------------------------------------------------

/// 这台机器上客户端的主密钥。没装（或这个平台不认它的程序）是 `Ok(None)`；装了但认不出
/// 是 `Err`。
type Key = Option<Arc<AtRestKey>>;

/// 文件戳：客户端升级（程序文件变了）就重读。
type Stamp = (u64, u64);

/// 每份程序文件一格：文件戳，和按那个戳读出的结果（连失败一起缓存）。
type KeyCache = HashMap<PathBuf, (Stamp, Arc<Result<Key, KeyError>>)>;

static KEYS: OnceLock<Mutex<KeyCache>> = OnceLock::new();

/// 这台机器上 WorkBuddy 客户端的主密钥。
///
/// 认不出的结果也缓存：可执行段有一百多兆，不能每次列账号都重扫一遍。
pub(crate) fn at_rest_key(roots: &PathRoots) -> Result<Key, KeyError> {
    let Some(framework) = paths::workbuddy_framework(roots) else {
        return Ok(None);
    };
    let Some(stamp) = stamp(&framework) else {
        return Ok(None);
    };
    // 读密钥期间一直持锁：并发的前几个调用方等这一次扫完，然后都拿到同一份缓存。
    let mut cache = KEYS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((seen, cached)) = cache.get(&framework)
        && *seen == stamp
    {
        return cached.as_ref().clone();
    }
    let derived: Arc<Result<Key, KeyError>> =
        Arc::new(read_key(&framework).map(|key| Some(Arc::new(key))));
    cache.insert(framework, (stamp, derived.clone()));
    derived.as_ref().clone()
}

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let modified = metadata.modified().ok()?;
    let nanos = modified.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    Some((nanos as u64, metadata.len()))
}

// ---------------------------------------------------------------------------
// 信封
// ---------------------------------------------------------------------------

/// 一个受凭据保护包装的值：`{"$wbEncrypted":1,"envelope":"…"}`。
pub(crate) fn is_sealed(value: &Value) -> bool {
    value.get("$wbEncrypted").is_some()
}

/// 信封里声明的主密钥 id；不是信封、或是坏信封是 None。
pub(crate) fn declared_key_id(wrapper: &Value) -> Option<String> {
    fields_of(wrapper).ok().map(|fields| fields.key_id)
}

/// 信封 base64 里的那层 JSON。
#[derive(Serialize, Deserialize)]
struct Fields {
    suite: u8,
    #[serde(rename = "keyId")]
    key_id: String,
    nonce: String,
    #[serde(rename = "authTag")]
    auth_tag: String,
    ciphertext: String,
}

fn fields_of(wrapper: &Value) -> Result<Fields, EnvelopeError> {
    let Some(object) = wrapper.as_object() else {
        return Err(EnvelopeError::Format);
    };
    if object.get("$wbEncrypted").and_then(Value::as_u64) != Some(1) {
        return Err(EnvelopeError::Format);
    }
    let Some(text) = object.get("envelope").and_then(Value::as_str) else {
        return Err(EnvelopeError::Format);
    };
    let fields: Fields =
        serde_json::from_slice(&BASE64.decode(text).map_err(|_| EnvelopeError::Format)?)
            .map_err(|_| EnvelopeError::Format)?;
    (fields.suite == 1).then_some(fields).ok_or(EnvelopeError::Format)
}

/// 附加认证数据，照客户端的 `buildAuthenticatedContextAad`（字段信封、sym-v1）：
/// `WB-AAD\0`、一个版本字节，带 u32 长度前缀的套件名与算法名，裸的 u32 套件号，带长度
/// 前缀的 keyId，最后三个定值字节（framing = 字段、没有序号、没有结尾标记）。
fn aad(key_id: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(64);
    let part = |aad: &mut Vec<u8>, bytes: &[u8]| {
        aad.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        aad.extend_from_slice(bytes);
    };
    aad.extend_from_slice(b"WB-AAD\0");
    aad.push(0x01);
    part(&mut aad, b"WBEV1");
    part(&mut aad, b"sym-v1");
    aad.extend_from_slice(&1_u32.to_be_bytes());
    part(&mut aad, key_id.as_bytes());
    aad.extend_from_slice(&[0x02, 0x00, 0x00]);
    aad
}

/// 开一个信封。声明的主密钥不是这一把是 `OtherKey`：不是解不开，是根本不该拿它解。
pub(crate) fn open(key: &AtRestKey, wrapper: &Value) -> Result<String, EnvelopeError> {
    let fields = fields_of(wrapper)?;
    if fields.key_id != key.key_id() {
        return Err(EnvelopeError::OtherKey);
    }
    let decode = |text: &str| BASE64.decode(text).map_err(|_| EnvelopeError::Format);
    let nonce: [u8; 12] = decode(&fields.nonce)?
        .try_into()
        .map_err(|_| EnvelopeError::Format)?;
    let tag: [u8; 16] = decode(&fields.auth_tag)?
        .try_into()
        .map_err(|_| EnvelopeError::Format)?;
    let mut sealed = decode(&fields.ciphertext)?;
    if sealed.is_empty() {
        return Err(EnvelopeError::Format);
    }
    sealed.extend_from_slice(&tag);
    let cipher = Aes256Gcm::new_from_slice(key.raw()).map_err(|_| EnvelopeError::Decrypt)?;
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: sealed.as_slice(),
                aad: &aad(key.key_id()),
            },
        )
        .map_err(|_| EnvelopeError::Decrypt)?;
    String::from_utf8(plain).map_err(|_| EnvelopeError::Decrypt)
}

/// 封一个信封：随机 12 字节 nonce。
pub(crate) fn seal(key: &AtRestKey, plaintext: &str) -> Result<Value, EnvelopeError> {
    let mut nonce = [0_u8; 12];
    for byte in &mut nonce {
        *byte = rand::random::<u8>();
    }
    seal_with_nonce(key, plaintext, &nonce)
}

fn seal_with_nonce(
    key: &AtRestKey,
    plaintext: &str,
    nonce: &[u8; 12],
) -> Result<Value, EnvelopeError> {
    let cipher = Aes256Gcm::new_from_slice(key.raw()).map_err(|_| EnvelopeError::Encrypt)?;
    let sealed = cipher
        .encrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: plaintext.as_bytes(),
                aad: &aad(key.key_id()),
            },
        )
        .map_err(|_| EnvelopeError::Encrypt)?;
    if sealed.len() < 16 {
        return Err(EnvelopeError::Encrypt);
    }
    let (ciphertext, tag) = sealed.split_at(sealed.len() - 16);
    let envelope = serde_json::to_string(&Fields {
        suite: 1,
        key_id: key.key_id().to_string(),
        nonce: BASE64.encode(nonce),
        auth_tag: BASE64.encode(tag),
        ciphertext: BASE64.encode(ciphertext),
    })
    .map_err(|_| EnvelopeError::Encrypt)?;
    let mut wrapper = Map::new();
    wrapper.insert("$wbEncrypted".to_string(), Value::from(1));
    wrapper.insert(
        "envelope".to_string(),
        Value::String(BASE64.encode(envelope.as_bytes())),
    );
    Ok(Value::Object(wrapper))
}

// ---------------------------------------------------------------------------
// 登录文件里受保护的字段
// ---------------------------------------------------------------------------

/// 客户端逐个过信封的字段（它的 credential-protection 表）。路径里的 `*` 是数组的每一项。
const PROTECTED_FIELDS: [(&[&str], &str); 11] = [
    (&["auth"], "accessToken"),
    (&["auth"], "refreshToken"),
    (&["account"], "phoneNumber"),
    (&["account"], "departmentFullName"),
    (&["account"], "nickname"),
    (&["accounts", "*"], "phoneNumber"),
    (&["accounts", "*"], "departmentFullName"),
    (&["accounts", "*"], "nickname"),
    (&["allAccounts", "*"], "phoneNumber"),
    (&["allAccounts", "*"], "departmentFullName"),
    (&["allAccounts", "*"], "nickname"),
];

fn for_each_field(
    document: &mut Value,
    path: &[&str],
    field: &str,
    action: &mut dyn FnMut(&mut Value) -> Result<(), EnvelopeError>,
) -> Result<(), EnvelopeError> {
    match path.split_first() {
        None => {
            if let Some(value) = document.as_object_mut().and_then(|map| map.get_mut(field)) {
                action(value)?;
            }
        }
        Some((&"*", rest)) => {
            if let Some(items) = document.as_array_mut() {
                for item in items {
                    for_each_field(item, rest, field, action)?;
                }
            }
        }
        Some((&name, rest)) => {
            if let Some(child) = document.as_object_mut().and_then(|map| map.get_mut(name)) {
                for_each_field(child, rest, field, action)?;
            }
        }
    }
    Ok(())
}

/// 把文件里受保护的明文字段封起来；已经是信封的原样留着。
pub(crate) fn protect(document: &mut Value, key: &AtRestKey) -> Result<(), EnvelopeError> {
    for (path, field) in PROTECTED_FIELDS {
        for_each_field(document, path, field, &mut |value| {
            if let Some(text) = value.as_str() {
                *value = seal(key, text)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// 解开文件里受保护的字段。令牌解不开是错误；昵称、手机号、部门解不开就去掉——客户端
/// 也这么做：解不开的信封不进它的会话。
pub(crate) fn unprotect(document: &mut Value, key: &AtRestKey) -> Result<(), EnvelopeError> {
    for (path, field) in PROTECTED_FIELDS {
        let essential = *path == ["auth"];
        for_each_field(document, path, field, &mut |value| {
            if !is_sealed(value) {
                return Ok(());
            }
            match open(key, value) {
                Ok(text) => *value = Value::String(text),
                Err(error) if essential => return Err(error),
                Err(_) => *value = Value::Null,
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// 文件里现有的信封是不是都是这一把主密钥封的。一个信封都没有（明文文件）、有解不出
/// 声明的、或声明的是别的主密钥，都不是。
pub(crate) fn sealed_with(document: &Value, key: &AtRestKey) -> bool {
    let mut sealed = 0;
    let mut foreign = 0;
    for (path, field) in PROTECTED_FIELDS {
        read_each_field(document, path, field, &mut |value| {
            if is_sealed(value) {
                sealed += 1;
                foreign += usize::from(
                    declared_key_id(value).is_none_or(|id| id != key.key_id()),
                );
            }
        });
    }
    sealed > 0 && foreign == 0
}

/// 文件里有没有信封：受保护的字段里但凡有一个是，就是开着凭据保护的文件。
pub(crate) fn carries_envelopes(document: &Value) -> bool {
    let mut carried = false;
    for (path, field) in PROTECTED_FIELDS {
        read_each_field(document, path, field, &mut |value| {
            carried |= is_sealed(value);
        });
    }
    carried
}

/// 只读地走一遍受保护的字段。
fn read_each_field(document: &Value, path: &[&str], field: &str, action: &mut dyn FnMut(&Value)) {
    match path.split_first() {
        None => {
            if let Some(value) = document.as_object().and_then(|map| map.get(field)) {
                action(value);
            }
        }
        Some((&"*", rest)) => {
            if let Some(items) = document.as_array() {
                for item in items {
                    read_each_field(item, rest, field, action);
                }
            }
        }
        Some((&name, rest)) => {
            if let Some(child) = document.as_object().and_then(|map| map.get(name)) {
                read_each_field(child, rest, field, action);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 写锁与登出标记
// ---------------------------------------------------------------------------

/// 拿不到登录文件的写锁。
#[derive(Debug, thiserror::Error)]
pub(crate) enum LockError {
    #[error("WorkBuddy 正在写它的登录文件（{}），稍后再试", path.display())]
    Busy { path: PathBuf },
    #[error("拿不到 WorkBuddy 登录文件的写锁（{}）：{reason}", path.display())]
    Io { path: PathBuf, reason: String },
}

/// 客户端的写锁等这么久：它的 proper-lockfile 默认 `maxWait` 2 秒、每 50 毫秒重试。
const LOCK_WAIT: Duration = Duration::from_secs(2);
const LOCK_RETRY: Duration = Duration::from_millis(50);
/// 锁目录的修改时间这么久没动就算过期（它的 `stale` 10 秒）。
const LOCK_STALE: Duration = Duration::from_secs(10);

/// 客户端写登录文件时持有的那把锁，与它同一个约定：登录文件旁的
/// `.<文件名>.workbuddy.lock` 目录，建得出来就是拿到了；放下时把目录删掉。
pub(crate) struct FileLock {
    dir: PathBuf,
}

impl std::fmt::Debug for FileLock {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("FileLock").field("dir", &self.dir).finish()
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // A directory left behind holds the client's next write off until it
        // counts as stale, so it is worth a trace rather than silence.
        if let Err(error) = std::fs::remove_dir(&self.dir) {
            tracing::warn!(target: "accounts", path = %self.dir.display(), error = %error, "the WorkBuddy login-file lock directory was not removed");
        }
    }
}

/// 按客户端的约定拿登录文件的写锁，最多等 [`LOCK_WAIT`]。
pub(crate) fn lock_login_file(path: &Path) -> Result<FileLock, LockError> {
    lock_login_file_for(path, LOCK_WAIT, LOCK_STALE)
}

fn lock_login_file_for(
    path: &Path,
    wait: Duration,
    stale_after: Duration,
) -> Result<FileLock, LockError> {
    let dir = lock_dir(path);
    // 客户端持锁前也先把登录文件的目录建出来（它的 prepareTarget）。
    if let Some(parent) = dir.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        return Err(LockError::Io {
            path: path.to_path_buf(),
            reason: error.to_string(),
        });
    }
    let started = Instant::now();
    loop {
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(FileLock { dir }),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(LockError::Io {
                    path: path.to_path_buf(),
                    reason: error.to_string(),
                });
            }
        }
        // 过期的锁是客户端崩溃留下的：清掉重取。清不掉（它不是目录、或者刚好被放了）就等一等。
        if lock_is_stale(&dir, stale_after) && std::fs::remove_dir_all(&dir).is_ok() {
            continue;
        }
        if started.elapsed() >= wait {
            return Err(LockError::Busy {
                path: path.to_path_buf(),
            });
        }
        std::thread::sleep(LOCK_RETRY);
    }
}

fn lock_is_stale(dir: &Path, stale_after: Duration) -> bool {
    std::fs::metadata(dir)
        .ok()
        .and_then(|metadata| metadata.modified().ok())
        .is_none_or(|modified| {
            modified
                .elapsed()
                .map_or(true, |age| age >= stale_after)
        })
}

/// 锁目录：与客户端的 `resolveCredentialFileLockPath` 同一个名字。
pub(crate) fn lock_dir(path: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(".workbuddy.lock");
    path.with_file_name(name)
}

/// 客户端的登出标记：登录文件旁边有它，客户端就不认文件里的登录（它自己登出时写下）。
pub(crate) fn logout_marker(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".logged-out");
    path.with_file_name(name)
}

#[cfg(test)]
#[path = "workbuddy_store_tests.rs"]
mod tests;
