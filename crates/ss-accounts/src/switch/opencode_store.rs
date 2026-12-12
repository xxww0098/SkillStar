//! OpenCode 的凭据库：数据目录下 `opencode.db` 里的 `credential` 表（见 [`super::paths`]）。
//!
//! 表由官方客户端的迁移建出来，这一层**绝不建表、绝不新建库文件**：库不在就是 OpenCode
//! 还没在这台机器上登录过。表是官方客户端的形状：
//!
//! ```sql
//! CREATE TABLE `credential` (
//!   `id` text PRIMARY KEY,
//!   `integration_id` text,
//!   `label` text NOT NULL,
//!   `value` text NOT NULL,
//!   `connector_id` text,
//!   `method_id` text,
//!   `active` integer,
//!   `time_created` integer NOT NULL,
//!   `time_updated` integer NOT NULL
//! )
//! ```
//!
//! `value` 是一行 JSON：OAuth 是 `{type:"oauth", methodID:"device", access, refresh, expires
//! (毫秒), metadata:{…}}`，API key 是 `{type:"key", key}`。同一个 integration 可以有好几行，
//! 「当前」是 `active` 的那一行；官方的读法是按 `active DESC, time_created DESC, id DESC`
//! 取第一行，这里照抄，所以 [`rows_of`] 的第一行就是当前。

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension};

use super::vscdb;
use crate::error::{AccountError, AccountResult};

/// 一行凭据，连同回滚要原样放回去的每一列。
///
/// 不实现 Debug：`value` 里是令牌或 key 的明文。
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct CredentialRow {
    pub(crate) id: String,
    pub(crate) label: String,
    /// JSON 原文。
    pub(crate) value: String,
    pub(crate) active: bool,
    pub(crate) connector_id: Option<String>,
    pub(crate) method_id: Option<String>,
    /// 毫秒。
    pub(crate) time_created: i64,
    /// 毫秒。
    pub(crate) time_updated: i64,
}

const TABLE: &str = "credential";

/// 官方行 id 的前缀与其后 26 个字符里的字母表：12 位时间的十六进制加 14 位随机 base62。
const ROW_ID_PREFIX: &str = "cred_";
const ROW_ID_STAMP_BITS: u32 = 12;
const ROW_ID_RANDOM_ALPHABET: &[u8; 62] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// 以只读方式打开凭据库；库不在就是 OpenCode 没登录过，由 [`missing_database`] 说话。
pub(crate) fn open_read_only(path: &Path, busy_timeout: Duration) -> AccountResult<Connection> {
    vscdb::open_read_only(path, busy_timeout, missing_database)
}

/// 某一个 integration 的全部凭据行，当前的那一行排在最前（官方的排序）。
///
/// 表还没建出来（库比凭据表更老）当作没有凭据。
pub(crate) fn rows_of(
    connection: &Connection,
    path: &Path,
    integration_id: &str,
) -> AccountResult<Vec<CredentialRow>> {
    if !table_exists(connection, path, "读取凭据")? {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare(&format!(
            "SELECT id, label, value, active, connector_id, method_id, time_created, time_updated \
             FROM {TABLE} WHERE integration_id = ?1 \
             ORDER BY active DESC, time_created DESC, id DESC"
        ))
        .map_err(|error| sqlite_error("读取凭据", path, error))?;
    let rows = statement
        .query_map([integration_id], |row| {
            Ok(CredentialRow {
                id: row.get(0)?,
                label: row.get(1)?,
                value: row.get(2)?,
                active: row.get::<_, i64>(3)? != 0,
                connector_id: row.get(4)?,
                method_id: row.get(5)?,
                time_created: row.get(6)?,
                time_updated: row.get(7)?,
            })
        })
        .map_err(|error| sqlite_error("读取凭据", path, error))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| sqlite_error("读取凭据", path, error))
}

/// 在一个事务里把一族凭据行换成给定的样子：先清掉这个 integration 的全部行，再按快照
/// 原样插回去。回滚走这里。
pub(crate) fn replace_rows(
    path: &Path,
    integration_id: &str,
    rows: &[CredentialRow],
) -> AccountResult<()> {
    with_write_transaction(path, |transaction| {
        if !table_exists(transaction, path, "放回凭据")? {
            // 表从来不在：切号那一步也就什么都没写进去，没有要放回的。
            return Ok(());
        }
        transaction
            .execute(
                &format!("DELETE FROM {TABLE} WHERE integration_id = ?1"),
                [integration_id],
            )
            .map_err(|error| sqlite_error("清理凭据", path, error))?;
        for row in rows {
            insert(transaction, integration_id, row)
                .map_err(|error| sqlite_error("放回凭据", path, error))?;
        }
        Ok(())
    })
}

/// 在一个事务里切到一条凭据：这个 integration 的其他行置为不活跃；已有同一条凭据的行
/// 就地更新并顶起（行 id 不变，客户端自己对它的引用还在），没有就插一行新的。
///
/// `same` 判断一行是不是同一条凭据（拿到的是那一行的 JSON 原文）。
pub(crate) fn activate<F>(
    path: &Path,
    integration_id: &str,
    label: &str,
    value: &str,
    same: F,
) -> AccountResult<()>
where
    F: Fn(&str) -> bool,
{
    with_write_transaction(path, |transaction| {
        let existing = rows_of(transaction, path, integration_id)?;
        transaction
            .execute(
                &format!("UPDATE {TABLE} SET active = 0 WHERE integration_id = ?1"),
                [integration_id],
            )
            .map_err(|error| sqlite_error("切换凭据", path, error))?;
        let now = now_millis();
        if let Some(row) = existing.iter().find(|row| same(&row.value)) {
            return transaction
                .execute(
                    &format!(
                        "UPDATE {TABLE} SET active = 1, label = ?2, value = ?3, time_updated = ?4 \
                         WHERE id = ?1"
                    ),
                    rusqlite::params![row.id, label, value, now],
                )
                .map(|_| ())
                .map_err(|error| sqlite_error("切换凭据", path, error));
        }
        insert(
            transaction,
            integration_id,
            &CredentialRow {
                id: new_row_id(now),
                label: label.to_string(),
                value: value.to_string(),
                active: true,
                connector_id: None,
                method_id: None,
                time_created: now,
                time_updated: now,
            },
        )
        .map(|_| ())
        .map_err(|error| sqlite_error("写入凭据", path, error))
    })
}

/// 造一个官方形状的行 id：`cred_` 加 26 个字符，前 12 位是时间的十六进制，后 14 位随机。
///
/// 官方取 `(Date.now() * 0x1000 + 计数)` 的低 48 位：同一个毫秒里连着建行也各不相同。
pub(crate) fn new_row_id(now_ms: i64) -> String {
    let stamp = (((now_ms.max(0) as u64) << ROW_ID_STAMP_BITS)
        | u64::from(rand::random::<u16>() & 0xFFF))
        & 0xFFFF_FFFF_FFFF;
    let mut id = format!("{ROW_ID_PREFIX}{stamp:012x}");
    for _ in 0..14 {
        id.push(ROW_ID_RANDOM_ALPHABET[rand::random::<u8>() as usize % 62] as char);
    }
    id
}

/// 库不在的统一说法。
pub(crate) fn missing_database(path: &Path) -> AccountError {
    AccountError::Client(format!(
        "OpenCode 还没有凭据库（{}）；先在官方客户端里登录一次",
        path.display()
    ))
}

fn with_write_transaction<F>(path: &Path, apply: F) -> AccountResult<()>
where
    F: FnOnce(&Connection) -> AccountResult<()>,
{
    let mut connection = open_for_write(path)?;
    let transaction = connection
        .transaction()
        .map_err(|error| sqlite_error("开始事务", path, error))?;
    // 事务在 `apply` 失败时随 `transaction` 一起丢掉，SQLite 自己回滚。
    apply(&transaction)?;
    transaction
        .commit()
        .map_err(|error| sqlite_error("提交凭据事务", path, error))
}

/// 打开已有的库来写。不带建库标志：库不在就是不在，这里绝不替官方客户端新建一个空库。
fn open_for_write(path: &Path) -> AccountResult<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags)
        .map_err(|error| sqlite_error("打开", path, error))?;
    connection
        .busy_timeout(vscdb::DEFAULT_BUSY_TIMEOUT)
        .map_err(|error| sqlite_error("设置忙等待", path, error))?;
    Ok(connection)
}

fn table_exists(connection: &Connection, path: &Path, action: &str) -> AccountResult<bool> {
    connection
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [TABLE],
            |_| Ok(()),
        )
        .optional()
        .map(|found| found.is_some())
        .map_err(|error| sqlite_error(action, path, error))
}

fn insert(connection: &Connection, integration_id: &str, row: &CredentialRow) -> rusqlite::Result<usize> {
    connection.execute(
        &format!(
            "INSERT INTO {TABLE} \
             (id, integration_id, label, value, connector_id, method_id, active, time_created, time_updated) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"
        ),
        rusqlite::params![
            row.id,
            integration_id,
            row.label,
            row.value,
            row.connector_id,
            row.method_id,
            row.active,
            row.time_created,
            row.time_updated,
        ],
    )
}

fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn sqlite_error(action: &str, path: &Path, error: rusqlite::Error) -> AccountError {
    vscdb::sqlite_error(action, path, error)
}
