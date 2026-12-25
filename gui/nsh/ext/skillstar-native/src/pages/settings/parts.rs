//! 设置分区共享原语的纯部分。
#![allow(
    dead_code,
    reason = "tone/variant 注册表与 formatBytes 按 Kit parts.rs 原样落盘；nsh 视图的色与按钮直接走 chrome Token，这一层只有 parity 单测在用（钉住枚举全集与字节格式化）"
)]

/// 等宽字体栈：全应用一处（[`crate::theme::MONO_FONT`]），这里留个别名给本页的引用。
pub const MONO_FONT: &str = crate::theme::MONO_FONT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusTone {
    Neutral,
    Accent,
    Ok,
    Warn,
    Danger,
    Info,
    Amber,
    Cyan,
}

impl StatusTone {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Accent => "accent",
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Danger => "danger",
            Self::Info => "info",
            Self::Amber => "amber",
            Self::Cyan => "cyan",
        }
    }
}

pub const STATUS_TONES: [StatusTone; 8] = [
    StatusTone::Neutral,
    StatusTone::Accent,
    StatusTone::Ok,
    StatusTone::Warn,
    StatusTone::Danger,
    StatusTone::Info,
    StatusTone::Amber,
    StatusTone::Cyan,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Secondary,
    Accent,
    Warn,
    Danger,
    Ghost,
}

impl ButtonVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Secondary => "secondary",
            Self::Accent => "accent",
            Self::Warn => "warn",
            Self::Danger => "danger",
            Self::Ghost => "ghost",
        }
    }
}

pub const BUTTON_VARIANTS: [ButtonVariant; 5] = [
    ButtonVariant::Secondary,
    ButtonVariant::Accent,
    ButtonVariant::Warn,
    ButtonVariant::Danger,
    ButtonVariant::Ghost,
];

/// `formatBytes`：B/KB/MB/GB 字节格式化（去尾零）。
pub fn format_bytes(bytes: f64) -> String {
    if bytes == 0.0 {
        return "0 B".to_string();
    }
    let units = ["B", "KB", "MB", "GB"];
    let exp = ((bytes.log(1024.0)).floor() as usize).min(units.len() - 1);
    let value = bytes / 1024f64.powi(exp as i32);
    let text = format!("{value:.2}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    format!("{trimmed} {}", units[exp])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_matches_the_ts_formatter() {
        assert_eq!(format_bytes(0.0), "0 B");
        assert_eq!(format_bytes(512.0), "512 B");
        assert_eq!(format_bytes(1024.0), "1 KB");
        assert_eq!(format_bytes(1536.0), "1.5 KB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 2.5), "2.5 MB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 1024.0 * 3.0), "3 GB");
    }

    #[test]
    fn tone_and_variant_registries_have_all_named_values() {
        assert_eq!(STATUS_TONES.len(), 8);
        assert_eq!(StatusTone::Amber.as_str(), "amber");
        assert_eq!(BUTTON_VARIANTS.len(), 5);
        assert_eq!(ButtonVariant::Danger.as_str(), "danger");
        assert_eq!(MONO_FONT, crate::theme::MONO_FONT, "one monospace stack for the whole app");
    }
}
