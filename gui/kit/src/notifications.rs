//! 系统通知权限与通知中心的状态模型。

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationPermission {
    #[default]
    Default,
    Granted,
    Denied,
    Unavailable,
}

impl NotificationPermission {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Granted => "granted",
            Self::Denied => "denied",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShowNotificationOptions {
    pub id: String,
    pub title: String,
    pub body: Option<String>,
    pub silent: Option<bool>,
    pub sound: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationPress {
    pub id: String,
}

/// 系统通知的最小纯模型：show 只在 granted 时成功；同 id 覆盖；close 移除；press 返回 id。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationCenter {
    pub permission: NotificationPermission,
    pub active: BTreeMap<String, ShowNotificationOptions>,
}

impl NotificationCenter {
    pub fn request_permission(&mut self, granted: bool) -> NotificationPermission {
        self.permission = if granted {
            NotificationPermission::Granted
        } else {
            NotificationPermission::Denied
        };
        self.permission
    }

    pub fn show(&mut self, options: ShowNotificationOptions) -> bool {
        if self.permission != NotificationPermission::Granted {
            return false;
        }
        self.active.insert(options.id.clone(), options);
        true
    }

    pub fn close(&mut self, id: &str) -> bool {
        self.active.remove(id).is_some()
    }

    pub fn press(&mut self, id: &str) -> Option<NotificationPress> {
        self.active.remove(id).map(|_| NotificationPress { id: id.to_string() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(id: &str) -> ShowNotificationOptions {
        ShowNotificationOptions { id: id.into(), title: "t".into(), ..Default::default() }
    }

    #[test]
    fn notifications_require_permission_and_replace_duplicate_ids() {
        assert_eq!(NotificationPermission::Granted.as_str(), "granted");
        let mut center = NotificationCenter::default();
        assert!(!center.show(notice("a")));
        assert_eq!(center.request_permission(true), NotificationPermission::Granted);
        assert!(center.show(notice("a")));
        assert_eq!(center.active.len(), 1);
        assert!(center.show(notice("a")));
        assert_eq!(center.active.len(), 1);
        assert_eq!(center.press("a"), Some(NotificationPress { id: "a".into() }));
        assert!(!center.close("a"));
        assert!(center.show(notice("b")));
        assert!(center.close("b"));
    }
}
