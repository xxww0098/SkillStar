//! 设置页状态的纯计算。
#![allow(
    dead_code,
    reason = "滚动定位与代理表单的纯逻辑按 Kit settings_state 落盘；本页滚动未接 scroll spy（Kit 亦未接线）、桥传 typed 表单，这一层只有单测在用"
)]

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProxyScheme {
    #[default]
    Http,
    Https,
    Socks5,
    Socks5h,
}

impl ProxyScheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
            Self::Socks5 => "socks5",
            Self::Socks5h => "socks5h",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "https" => Self::Https,
            "socks5" => Self::Socks5,
            "socks5h" => Self::Socks5h,
            _ => Self::Http,
        }
    }
}

pub const PROXY_SCHEMES: [ProxyScheme; 4] = [
    ProxyScheme::Http,
    ProxyScheme::Https,
    ProxyScheme::Socks5,
    ProxyScheme::Socks5h,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefsDto {
    pub language: String,
    pub background_style: String,
    pub background_run: bool,
    pub tray_quota_enabled: bool,
    /// 只在 macOS 有效：关掉后应用不进 Dock 与 ⌘Tab，只留菜单栏图标。
    pub dock_icon: bool,
}

impl Default for PrefsDto {
    fn default() -> Self {
        Self {
            language: "zh-CN".to_string(),
            background_style: "current".to_string(),
            background_run: false,
            tray_quota_enabled: true,
            dock_icon: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxyDto {
    pub enabled: bool,
    pub proxy_type: ProxyScheme,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub bypass: Option<String>,
}

impl Default for ProxyDto {
    fn default() -> Self {
        Self {
            enabled: false,
            proxy_type: ProxyScheme::Http,
            host: String::new(),
            port: 7897,
            username: None,
            password: None,
            bypass: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyFormField {
    Host,
    Port,
    User,
    Pass,
    Bypass,
}

impl ProxyFormField {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::Port => "port",
            Self::User => "user",
            Self::Pass => "pass",
            Self::Bypass => "bypass",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProxyForm {
    pub host: String,
    pub port: String,
    pub user: String,
    pub pass: String,
    pub bypass: String,
}

/// 从落盘的 ProxyDto 得到受控表单初值。
pub fn proxy_form_from_dto(proxy: &ProxyDto) -> ProxyForm {
    ProxyForm {
        host: proxy.host.clone(),
        port: proxy.port.to_string(),
        user: proxy.username.clone().unwrap_or_default(),
        pass: proxy.password.clone().unwrap_or_default(),
        bypass: proxy.bypass.clone().unwrap_or_default(),
    }
}

/// `editProxyField`：字段写入表单（并把状态行清空由调用方做）。
pub fn edit_proxy_field(form: &mut ProxyForm, field: ProxyFormField, value: &str) {
    let slot = match field {
        ProxyFormField::Host => &mut form.host,
        ProxyFormField::Port => &mut form.port,
        ProxyFormField::User => &mut form.user,
        ProxyFormField::Pass => &mut form.pass,
        ProxyFormField::Bypass => &mut form.bypass,
    };
    *slot = value.to_string();
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProxyPatch {
    pub enabled: Option<bool>,
    pub proxy_type: Option<ProxyScheme>,
}

/// `commitProxy` 的纯计算半边：从当前 dto + 表单 + 可选 patch 组出 next。
pub fn commit_proxy(proxy: &ProxyDto, form: &ProxyForm, patch: ProxyPatch) -> ProxyDto {
    let parsed: i64 = form.port.trim().parse().unwrap_or(-1);
    let port = if (1..=65_535).contains(&parsed) { parsed as u16 } else { 7897 };
    ProxyDto {
        enabled: patch.enabled.unwrap_or(proxy.enabled),
        proxy_type: patch.proxy_type.unwrap_or(proxy.proxy_type),
        host: form.host.clone(),
        port,
        username: if form.user.is_empty() { None } else { Some(form.user.clone()) },
        password: if form.pass.is_empty() { None } else { Some(form.pass.clone()) },
        bypass: if form.bypass.is_empty() { None } else { Some(form.bypass.clone()) },
    }
}

/// `activeSectionFromScroll`（sync_active_from_scroll 的纯计算半边）。
pub fn active_section_from_scroll(
    tops: &[f32],
    offset: f32,
    content_height: f32,
    viewport_height: f32,
) -> usize {
    if tops.is_empty() {
        return 0;
    }
    let max = content_height - viewport_height;
    if max > 24.0 && max - offset < 24.0 {
        return tops.len() - 1;
    }
    let mut index = 0;
    for (i, top) in tops.iter().enumerate() {
        if *top <= offset + 1.0 {
            index = i;
        }
    }
    index
}

/// `reportSectionTop`：把第 index 个分区的顶坐标写进数组（必要时补齐）。
pub fn report_section_top(tops: &mut Vec<f32>, index: usize, top: f32) {
    if tops.len() <= index {
        tops.resize(index + 1, 0.0);
    }
    tops[index] = top;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_scheme_and_defaults_match_bridge_defaults() {
        assert_eq!(ProxyScheme::parse("socks5h").as_str(), "socks5h");
        assert_eq!(ProxyScheme::parse("nope"), ProxyScheme::Http);
        assert_eq!(PROXY_SCHEMES.len(), 4);
        assert_eq!(ProxyDto::default().port, 7897);
        assert_eq!(PrefsDto::default().language, "zh-CN");
    }

    #[test]
    fn proxy_form_and_commit_follow_the_ts_logic() {
        let proxy = ProxyDto::default();
        let mut form = proxy_form_from_dto(&proxy);
        assert_eq!(form.port, "7897");
        edit_proxy_field(&mut form, ProxyFormField::Host, "127.0.0.1");
        edit_proxy_field(&mut form, ProxyFormField::Port, "99999");
        edit_proxy_field(&mut form, ProxyFormField::User, "u");
        let next = commit_proxy(&proxy, &form, ProxyPatch { enabled: Some(true), proxy_type: None });
        assert!(next.enabled);
        assert_eq!(next.host, "127.0.0.1");
        assert_eq!(next.port, 7897); // out of range falls back
        assert_eq!(next.username.as_deref(), Some("u"));
        assert_eq!(next.password, None);
        edit_proxy_field(&mut form, ProxyFormField::Port, "1080");
        let next = commit_proxy(&proxy, &form, ProxyPatch { enabled: None, proxy_type: Some(ProxyScheme::Socks5) });
        assert_eq!(next.port, 1080);
        assert_eq!(next.proxy_type, ProxyScheme::Socks5);
    }

    #[test]
    fn active_section_from_scroll_and_report_top_follow_the_ts_helpers() {
        let tops = [0.0, 300.0, 700.0];
        assert_eq!(active_section_from_scroll(&[], 0.0, 0.0, 0.0), 0);
        assert_eq!(active_section_from_scroll(&tops, 0.0, 1000.0, 500.0), 0);
        assert_eq!(active_section_from_scroll(&tops, 350.0, 1000.0, 500.0), 1);
        assert_eq!(active_section_from_scroll(&tops, 490.0, 1000.0, 500.0), 2);

        let mut report = Vec::new();
        report_section_top(&mut report, 2, 9.0);
        assert_eq!(report, vec![0.0, 0.0, 9.0]);
        report_section_top(&mut report, 1, 3.0);
        assert_eq!(report[1], 3.0);
    }
}
