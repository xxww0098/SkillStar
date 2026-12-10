//! ZCode 花卡的判读与「发完确认」的那一趟：纯函数，不打网络（上游调用由闭包顶替）。
//!
//! **使用请求的答复不是抓包。** 花卡的接口真打一次就要真花一张卡，所以答复与请求体照官方
//! 客户端（4.2.0，`out/host/index.js`）的 `useCodingPlanReset` 与它的 schema
//! （`{used: true}`、业务码 0）写。状态表「最近一次使用」的读法用的是真实的
//! `coding-plan/reset/status`（`tests/fixtures/zcode/reset_status_live.json` 里的两个时刻）。

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::Duration;

use serde_json::{Value, json};

use super::{USE_URL, accepted, spend_confirmed, use_request, used_at};
use crate::reset_card::{ResetCardWindow, SpendAnswer};
use crate::usage::error::UsageError;
use crate::usage::fetch::zcode::RESET_STATUS_URL;

/// 真实状态表里 5 小时卡「最近一次使用」的时刻（毫秒）。
const FIVE_HOUR_USED: i64 = 1_795_792_675_000;
/// 真实状态表里周卡「最近一次使用」的时刻（毫秒）。
const WEEK_USED: i64 = 1_792_480_393_000;

/// `coding-plan/reset/status` 的形状（真实夹具去掉可用卡之后的骨架）：两份「最近一次使用」
/// 各自可空。
fn status(five_hour: Option<i64>, week: Option<i64>) -> Value {
    json!({
        "code": 0,
        "msg": "success",
        "data": {
            "available_five_hour_resets": [],
            "available_week_resets": [],
            "has_unread_history": false,
            "latest_five_hour_reset_history": five_hour.map(|used_at| json!({ "used_at": used_at })),
            "latest_week_reset_history": week.map(|used_at| json!({ "used_at": used_at })),
            "server_time": 1_796_606_972_i64
        }
    })
}

#[test]
fn the_request_is_the_official_path_and_payload() {
    // 官方客户端的 `${u_}/use`：与状态表同一个前缀。
    assert_eq!(USE_URL, format!("{}/use", RESET_STATUS_URL.trim_end_matches("/status")));
    assert_eq!(
        use_request("6f1c0d8e-KEY", "WEEK"),
        json!({ "idempotency_key": "6f1c0d8e-KEY", "reset_type": "WEEK" })
    );
    assert_eq!(
        use_request("6f1c0d8e-KEY", "FIVE_HOUR")["reset_type"],
        json!("FIVE_HOUR")
    );
}

#[test]
fn the_history_read_is_the_one_of_the_window_being_reset() {
    let live = status(Some(FIVE_HOUR_USED), Some(WEEK_USED));
    assert_eq!(used_at(&live, ResetCardWindow::FiveHour), Some(FIVE_HOUR_USED));
    assert_eq!(used_at(&live, ResetCardWindow::Week), Some(WEEK_USED));
    // Codex 那种不分窗口的卡在 ZCode 的状态表里没有对应的时刻。
    assert_eq!(used_at(&live, ResetCardWindow::Any), None);

    // 从没用过这一类卡：那一条历史是空的。
    let fresh = status(None, Some(WEEK_USED));
    assert_eq!(used_at(&fresh, ResetCardWindow::FiveHour), None);
    assert_eq!(used_at(&fresh, ResetCardWindow::Week), Some(WEEK_USED));
    // 整个键都没有、或不是数字：读不到就是 None，不编一个时刻出来。
    assert_eq!(used_at(&json!({ "code": 0, "data": {} }), ResetCardWindow::Week), None);
    assert_eq!(
        used_at(
            &json!({ "code": 0, "data": { "latest_week_reset_history": { "used_at": "soon" } } }),
            ResetCardWindow::Week
        ),
        None
    );
}

#[test]
fn a_window_comes_from_the_snapshot_key_and_nothing_else() {
    assert_eq!(ResetCardWindow::from_key("five_hour"), Some(ResetCardWindow::FiveHour));
    assert_eq!(ResetCardWindow::from_key(" week "), Some(ResetCardWindow::Week));
    // 不分窗口的卡在快照里记的是空串。
    assert_eq!(ResetCardWindow::from_key(""), Some(ResetCardWindow::Any));
    assert_eq!(ResetCardWindow::from_key("five_hour+week"), None);
    assert_eq!(ResetCardWindow::from_key("month"), None);
}

/// 答复判读的结果，错误压成原话：`UsageError` 不比相等，比的是它说了什么。
fn read(status: u16, body: &str) -> Result<(), String> {
    accepted(status, body).map_err(|error| error.to_string())
}

#[test]
fn the_use_reply_needs_2xx_a_zero_code_and_used_true() {
    assert_eq!(read(200, r#"{"code":0,"data":{"used":true}}"#), Ok(()));
    assert_eq!(
        read(200, r#"{"code":200,"msg":"success","data":{"used":true}}"#),
        Ok(())
    );
    for body in [
        r#"{"code":0,"data":{"used":false}}"#,
        r#"{"code":0,"data":{}}"#,
        r#"{"code":0}"#,
    ] {
        let error = accepted(200, body).expect_err("the reply does not say the card was used");
        assert!(
            matches!(&error, UsageError::Unreadable(message) if message.contains("does not say the card was used")),
            "{body}: {error:?}"
        );
    }
    // 业务码不是 0：上游拒绝了，原话（msg）跟着走。
    let refused = accepted(200, r#"{"code":1301,"msg":"no reset available"}"#).expect_err("refused");
    assert!(
        matches!(&refused, UsageError::Unreadable(message) if message.contains("no reset available")),
        "{refused:?}"
    );
    let parsed = accepted(200, "not json").expect_err("not JSON");
    assert!(
        matches!(&parsed, UsageError::Unreadable(message) if message.contains("cannot parse the response")),
        "{parsed:?}"
    );
    assert_eq!(read(401, ""), Err("credential rejected: zcode coding-plan reset/use: HTTP 401".to_string()));
    assert_eq!(
        read(429, ""),
        Err("provider temporarily unavailable: zcode coding-plan reset/use: HTTP 429".to_string())
    );
}

// ---------------------------------------------------------------------------
// 发完确认的那一趟
// ---------------------------------------------------------------------------

/// 一次测试里的上游：读按顺序交出脚本里的条目，记下每次读到的时刻；发只记次数；等待只记
/// 时长，不真睡。
struct Fake {
    reads: RefCell<VecDeque<Result<Option<i64>, UsageError>>>,
    waits: RefCell<Vec<Duration>>,
    sends: Cell<u32>,
}

impl Fake {
    fn new(reads: Vec<Result<Option<i64>, UsageError>>) -> Self {
        Self {
            reads: RefCell::new(reads.into()),
            waits: RefCell::new(Vec::new()),
            sends: Cell::new(0),
        }
    }

    /// 脚本用完了还来读：这条测试把读的次数写少了，直接当测试写错。
    fn read(&self) -> Result<Option<i64>, UsageError> {
        self.reads
            .borrow_mut()
            .pop_front()
            .expect("every read of the status was scripted")
    }

    fn run(&self) -> Result<SpendAnswer, String> {
        spend_confirmed(
            || self.read(),
            || {
                self.sends.set(self.sends.get() + 1);
                Ok(())
            },
            |wait| self.waits.borrow_mut().push(wait),
        )
        .map_err(|error| error.to_string())
    }

    /// 还剩几读没用到：0 = 脚本里的读正好用完。
    fn unread(&self) -> usize {
        self.reads.borrow().len()
    }
}

fn old() -> Result<Option<i64>, UsageError> {
    Ok(Some(WEEK_USED))
}

fn refused() -> Result<Option<i64>, UsageError> {
    Err(UsageError::Transient("status: HTTP 503".to_string()))
}

#[test]
fn a_baseline_that_cannot_be_read_spends_nothing() {
    // 读不到基线就不花这张卡：登录被拒、上游忙都原样报出去，请求一次都没发。
    let fake = Fake::new(vec![refused()]);
    assert_eq!(fake.run(), Err("provider temporarily unavailable: status: HTTP 503".to_string()));
    assert_eq!(fake.sends.get(), 0, "nothing is sent without a baseline");
    assert!(fake.waits.borrow().is_empty());
    assert_eq!(fake.unread(), 0);
}

#[test]
fn a_changed_history_confirms_the_spend_on_the_first_read() {
    let fake = Fake::new(vec![old(), Ok(Some(WEEK_USED + 60_000))]);
    assert_eq!(fake.run(), Ok(SpendAnswer::Spent));
    assert_eq!(fake.sends.get(), 1);
    assert!(
        fake.waits.borrow().is_empty(),
        "the first read follows the send at once"
    );
    assert_eq!(fake.unread(), 0, "a confirmed spend is not read again");
}

#[test]
fn the_first_ever_use_of_a_kind_is_a_change() {
    // 之前那一条历史是空的：出现任何时刻都是「用了」。
    let fake = Fake::new(vec![Ok(None), Ok(Some(FIVE_HOUR_USED))]);
    assert_eq!(fake.run(), Ok(SpendAnswer::Spent));
}

#[test]
fn the_confirmation_is_waited_for_at_the_official_pace() {
    // 发完先读一次（还是旧时刻），等 250ms 再读（还是旧的），再等 500ms 读到新时刻。
    let fake = Fake::new(vec![old(), old(), old(), Ok(Some(WEEK_USED + 3_600_000))]);
    assert_eq!(fake.run(), Ok(SpendAnswer::Spent));
    assert_eq!(
        *fake.waits.borrow(),
        [Duration::from_millis(250), Duration::from_millis(500)]
    );
    assert_eq!(fake.unread(), 0);
}

#[test]
fn an_unchanged_history_is_unconfirmed_after_every_read() {
    // 四读都是旧时刻：没等到。累计等了官方那 1.5 秒，不再多等，也不再读。
    let fake = Fake::new(vec![old(), old(), old(), old(), old()]);
    assert_eq!(fake.run(), Ok(SpendAnswer::Unconfirmed));
    assert_eq!(fake.sends.get(), 1);
    assert_eq!(
        *fake.waits.borrow(),
        [
            Duration::from_millis(250),
            Duration::from_millis(500),
            Duration::from_millis(750)
        ]
    );
    assert_eq!(fake.unread(), 0);
}

#[test]
fn a_failed_confirmation_read_is_not_a_failed_spend() {
    // 请求已经发出去了：确认读失败只当这一读没读到，接着读。
    let recovered = Fake::new(vec![old(), refused(), Ok(Some(WEEK_USED + 1))]);
    assert_eq!(recovered.run(), Ok(SpendAnswer::Spent));
    assert_eq!(*recovered.waits.borrow(), [Duration::from_millis(250)]);

    // 始终读不到也是「没等到」，不报错——卡多半已经花了，报错只会让人以为没花。
    let never = Fake::new(vec![old(), refused(), refused(), refused(), refused()]);
    assert_eq!(never.run(), Ok(SpendAnswer::Unconfirmed));
    assert_eq!(never.waits.borrow().len(), 3);
    assert_eq!(never.unread(), 0);
}

#[test]
fn a_history_that_goes_back_is_still_a_change() {
    // 只比「换没换」：上游把时刻改早了也算记上了这次使用，不替它判断先后。
    let fake = Fake::new(vec![old(), Ok(Some(WEEK_USED - 1))]);
    assert_eq!(fake.run(), Ok(SpendAnswer::Spent));
}

#[test]
fn a_failed_send_is_reported_and_never_confirmed() {
    // 使用请求自己失败了：原样报出去，不再读状态表（基线读了一次，发之后一次都没读）。
    let fake = Fake::new(vec![old(), Ok(Some(WEEK_USED + 1))]);
    let result = spend_confirmed(
        || fake.read(),
        || Err(UsageError::Transient("use: HTTP 504".to_string())),
        |wait| fake.waits.borrow_mut().push(wait),
    );
    assert!(matches!(result, Err(UsageError::Transient(_))));
    assert_eq!(
        fake.unread(),
        1,
        "the status is not read again once the send itself failed"
    );
    assert!(fake.waits.borrow().is_empty());
}
