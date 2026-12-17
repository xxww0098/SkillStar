//! 跨页事件总线。

use std::cell::RefCell;
use std::rc::Rc;

use crate::nav::PageId;
use crate::theme::ThemeMode;

pub type Handler<T> = Rc<dyn Fn(&T)>;

/// TS `channel<T>()` 的 Rust 版。
pub struct Channel<T> {
    handlers: RefCell<Vec<Option<Handler<T>>>>,
}

impl<T> Channel<T> {
    pub const fn new() -> Self {
        Self {
            handlers: RefCell::new(Vec::new()),
        }
    }

    /// 订阅；返回值交给 [Self::unsubscribe]。
    pub fn subscribe(&self, handler: Handler<T>) -> usize {
        let mut handlers = self.handlers.borrow_mut();
        handlers.push(Some(handler));
        handlers.len() - 1
    }

    pub fn unsubscribe(&self, id: usize) {
        if let Some(slot) = self.handlers.borrow_mut().get_mut(id) {
            *slot = None;
        }
    }

    pub fn publish(&self, payload: &T) {
        let handlers = self.handlers.borrow().clone();
        for handler in handlers.into_iter().flatten() {
            handler(payload);
        }
    }
}

impl<T> Default for Channel<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Market drill-down 的发布者引用（`PublisherRef`；`ss_marketplace::OfficialPublisher`
/// 的迁移期镜像，marketplace 波次会换成桥的强类型）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublisherRef {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportSourceRequest {
    pub input: String,
    pub auto_scan: bool,
}

/// My Skills 选择条 → 新建卡组对话框。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateGroupRequest {
    pub initial_members: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone)]
pub struct ToastAction {
    pub label: String,
    pub run: Rc<dyn Fn(&mut gpui_kit::App)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Status,
    Action,
    Progress,
}

#[derive(Clone)]
pub struct ToastRequest {
    pub tone: ToastTone,
    pub message: String,
    /// 同 replace_key 的提示原地更新。
    pub replace_key: Option<String>,
    /// 当前 toast 没有 TTL（新的仍会替换它）。
    pub pinned: bool,
    pub action: Option<ToastAction>,
    /// 未 pinned 的寿命：success/info 3s；warning 留 None（5s band）。
    pub ttl_ms: Option<u32>,
    pub kind: Option<ToastKind>,
    /// progress 直到为 false 才离开。
    pub pending: Option<bool>,
    pub undo: bool,
}

/// Success and info leave on their own. Warning keeps the 5s band.
pub const TOAST_SHORT_TTL_MS: u32 = 3000;

macro_rules! channel_api {
    ($channel:ident, $ty:ty, $subscribe:ident, $unsubscribe:ident, $publish:ident) => {
        thread_local! {
            static $channel: Channel<$ty> = const { Channel::new() };
        }

        pub fn $subscribe(handler: Handler<$ty>) -> usize {
            $channel.with(|channel| channel.subscribe(handler))
        }

        pub fn $unsubscribe(id: usize) {
            $channel.with(|channel| channel.unsubscribe(id));
        }

        pub fn $publish(payload: $ty) {
            $channel.with(|channel| channel.publish(&payload));
        }
    };
}

channel_api!(
    SELECT_PAGE,
    PageId,
    subscribe_select_page,
    unsubscribe_select_page,
    publish_select_page
);
channel_api!(
    SELECT_PUBLISHER,
    PublisherRef,
    subscribe_select_publisher,
    unsubscribe_select_publisher,
    publish_select_publisher
);
channel_api!(
    GROUPS_CHANGED,
    (),
    subscribe_groups_changed,
    unsubscribe_groups_changed,
    publish_groups_changed
);
channel_api!(
    AGENTS_CHANGED,
    (),
    subscribe_agents_changed,
    unsubscribe_agents_changed,
    publish_agents_changed
);
channel_api!(
    TRANSLATION_PREFS_CHANGED,
    (),
    subscribe_translation_prefs_changed,
    unsubscribe_translation_prefs_changed,
    publish_translation_prefs_changed
);
channel_api!(
    REQUEST_THEME_MODE,
    ThemeMode,
    subscribe_request_theme_mode,
    unsubscribe_request_theme_mode,
    publish_request_theme_mode
);
channel_api!(
    REQUEST_IMPORT_SOURCE,
    ImportSourceRequest,
    subscribe_request_import_source,
    unsubscribe_request_import_source,
    publish_request_import_source
);
channel_api!(
    REQUEST_CREATE_GROUP,
    CreateGroupRequest,
    subscribe_request_create_group,
    unsubscribe_request_create_group,
    publish_request_create_group
);
channel_api!(
    REQUEST_CHANNELS_SCOPE,
    (),
    subscribe_request_channels_scope,
    unsubscribe_request_channels_scope,
    publish_request_channels_scope
);
channel_api!(
    NOTIFY,
    ToastRequest,
    subscribe_notify,
    unsubscribe_notify,
    publish_toast_request
);

/// Short-hand: `Notice::info / success / warning / error`。
pub fn toast(message: impl Into<String>, tone: ToastTone) {
    let message = message.into();
    if tone == ToastTone::Error {
        publish_toast_request(ToastRequest {
            tone,
            message,
            replace_key: None,
            pinned: true,
            action: None,
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
        });
        return;
    }
    publish_toast_request(ToastRequest {
        tone,
        message,
        replace_key: None,
        pinned: false,
        action: None,
        ttl_ms: if tone == ToastTone::Warning {
            None
        } else {
            Some(TOAST_SHORT_TTL_MS)
        },
        kind: None,
        pending: None,
        undo: false,
    });
}

// ---- GPUI 侧的适配：一个 Entity 事件 --------------------------------
//
// TS 的命名 channel 在 GPUI 里对应的惯用写法是 Entity 事件：ShellView 持有一个
// `Entity<ShellEventBus>`，用 `cx.subscribe(&bus, |this, _bus, event, cx| ...)`
// 订阅（`Context::subscribe`）。TS 里各 channel 的类型在这里合成一个 enum。

use gpui_kit::EventEmitter;

/// Shell 订阅的跨页事件。
pub enum ShellEvent {
    /// `selectPage`
    SelectPage(PageId),
    DismissNotice(&'static str),
    /// `selectPublisher`：marketplace → publisher detail
    SelectPublisher(PublisherRef),
    ReadMarketDocument {
        title: String,
        markdown: String,
    },
    /// `groupsChanged`
    GroupsChanged,
    SkillsChanged,
    GitHubFlowChanged,
    GitHubRefresh,
    GitHubLogout,
    GitHubExpired,
    /// `agentsChanged`
    AgentsChanged,
    /// `translationPrefsChanged`
    TranslationPrefsChanged,
    /// `requestThemeMode`
    RequestThemeMode(ThemeMode),
    /// `requestImportSource`
    RequestImportSource(ImportSourceRequest),
    /// `requestCreateGroup`
    RequestCreateGroup(CreateGroupRequest),
    /// `requestChannelsScope`
    RequestChannelsScope,
    /// 关于页「安装并重启」：壳先看有没有可取消的后台任务，再暂存更新并退出。
    RestartForUpdate,
}

/// `impl EventEmitter<ShellEvent>` 的空 Entity：ShellView 用 `cx.subscribe` 听它。
pub struct ShellEventBus;

impl EventEmitter<ShellEvent> for ShellEventBus {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_publishes_to_subscribers_and_unsubscribe_stops_it() {
        let channel: Channel<u32> = Channel::new();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let seen_clone = seen.clone();
        let id = channel.subscribe(Rc::new(move |value: &u32| {
            seen_clone.borrow_mut().push(*value)
        }));
        channel.publish(&1);
        channel.publish(&2);
        assert_eq!(*seen.borrow(), vec![1, 2]);
        channel.unsubscribe(id);
        channel.publish(&3);
        assert_eq!(*seen.borrow(), vec![1, 2]);
    }

    #[test]
    fn select_page_round_trips_through_the_thread_local_channel() {
        let seen = Rc::new(RefCell::new(None));
        let seen_clone = seen.clone();
        let id = subscribe_select_page(Rc::new(move |page: &PageId| {
            *seen_clone.borrow_mut() = Some(*page)
        }));
        publish_select_page(PageId::Mcp);
        assert_eq!(*seen.borrow(), Some(PageId::Mcp));
        unsubscribe_select_page(id);
    }

    #[test]
    fn toast_pins_errors_and_leaves_warnings_unpinned_without_ttl() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let seen_clone = seen.clone();
        let id = subscribe_notify(Rc::new(move |req: &ToastRequest| {
            seen_clone
                .borrow_mut()
                .push((req.tone, req.pinned, req.ttl_ms))
        }));
        toast("boom", ToastTone::Error);
        toast("careful", ToastTone::Warning);
        toast("yay", ToastTone::Success);
        let seen = seen.borrow().clone();
        assert_eq!(seen[0], (ToastTone::Error, true, None));
        assert_eq!(seen[1], (ToastTone::Warning, false, None));
        assert_eq!(
            seen[2],
            (ToastTone::Success, false, Some(TOAST_SHORT_TTL_MS))
        );
        unsubscribe_notify(id);
    }
}
