//! 状态栏 / 系统托盘额度下拉窗偏好。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrayQuotaPrefsDto {
    pub enabled: bool,
}

impl Default for TrayQuotaPrefsDto {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// `raw.enabled !== false`：缺失 / 异常默认开启。
pub fn parse_tray_quota_prefs(raw: Option<bool>) -> TrayQuotaPrefsDto {
    TrayQuotaPrefsDto { enabled: raw.unwrap_or(true) }
}

pub trait TrayQuotaPrefsBridge {
    fn load(&self) -> TrayQuotaPrefsDto;
    fn save(&self, prefs: TrayQuotaPrefsDto);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayQuotaPrefs {
    pub enabled: bool,
    pub seeded: bool,
}

impl Default for TrayQuotaPrefs {
    fn default() -> Self {
        Self { enabled: true, seeded: false }
    }
}

impl TrayQuotaPrefs {
    /// `seedTrayQuotaPrefs`：启动时读一次磁盘偏好。
    pub fn seed(&mut self, bridge: &dyn TrayQuotaPrefsBridge) {
        self.enabled = bridge.load().enabled;
        self.seeded = true;
    }

    /// `setTrayQuotaEnabled`：内存真源 + 回写。
    pub fn set_enabled(&mut self, enabled: bool, bridge: &dyn TrayQuotaPrefsBridge) {
        self.enabled = enabled;
        bridge.save(TrayQuotaPrefsDto { enabled });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct FakeBridge { stored: Cell<bool>, saves: Cell<usize> }

    impl TrayQuotaPrefsBridge for FakeBridge {
        fn load(&self) -> TrayQuotaPrefsDto {
            TrayQuotaPrefsDto { enabled: self.stored.get() }
        }
        fn save(&self, prefs: TrayQuotaPrefsDto) {
            self.stored.set(prefs.enabled);
            self.saves.set(self.saves.get() + 1);
        }
    }

    #[test]
    fn tray_quota_prefs_default_enabled_and_round_trips() {
        assert!(parse_tray_quota_prefs(None).enabled);
        assert!(!parse_tray_quota_prefs(Some(false)).enabled);
        let mut prefs = TrayQuotaPrefs::default();
        assert!(prefs.enabled && !prefs.seeded);
        let bridge = FakeBridge { stored: Cell::new(false), saves: Cell::new(0) };
        prefs.seed(&bridge);
        assert!(!prefs.enabled);
        assert!(prefs.seeded);
        prefs.set_enabled(true, &bridge);
        assert!(prefs.enabled);
        assert_eq!(bridge.saves.get(), 1);
    }
}
