//! 译文样式菜单的开合与
//! 当前主题选择。

use crate::pages::my_skills::reader_style::{ReaderLineTheme, reader_line_theme};

pub const READER_THEME_DEFAULT: &str = "quote";
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style_menu.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const STYLE_BUTTON_TIP_KEY: &str = "settings.tranReaderTheme";
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style_menu.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const STYLE_SAMPLE_KEY: &str = "settings.tranStyleSample";
pub const STYLE_MENU_WIDTH: f32 = 320.0;
pub const STYLE_LIST_HEIGHT: f32 = 352.0;
pub const STYLE_SAMPLE_LINE_HEIGHT: f32 = 17.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderStyleMenuState {
    pub open: bool,
    pub current_theme: String,
}

impl Default for ReaderStyleMenuState {
    fn default() -> Self {
        Self {
            open: false,
            current_theme: READER_THEME_DEFAULT.to_string(),
        }
    }
}

impl ReaderStyleMenuState {
    pub fn toggle(&mut self) -> bool {
        self.open = !self.open;
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// `applyTheme`：先收菜单，再写当前样式。返回新当前主题。
    pub fn apply_theme(&mut self, id: &str) -> String {
        self.open = false;
        self.current_theme = id.to_string();
        self.current_theme.clone()
    }

    pub fn is_selected(&self, id: &str) -> bool {
        self.current_theme == id
    }

    /// `activeLineTheme`：当前保存样式 → 译文行主题。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn active_line_theme(&self) -> ReaderLineTheme {
        reader_line_theme(&self.current_theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_defaults_to_quote_and_toggles() {
        let mut state = ReaderStyleMenuState::default();
        assert!(!state.open);
        assert_eq!(state.current_theme, "quote");
        assert!(state.is_selected("quote"));
        assert!(state.toggle());
        assert!(state.open);
        state.close();
        assert!(!state.open);
    }

    #[test]
    fn apply_theme_closes_menu_and_updates_line_theme() {
        let mut state = ReaderStyleMenuState::default();
        state.toggle();
        assert_eq!(state.apply_theme("dot"), "dot");
        assert!(!state.open);
        assert!(state.is_selected("dot"));
        assert_eq!(state.active_line_theme(), reader_line_theme("dot"));
        assert_eq!(STYLE_LIST_HEIGHT, 352.0);
    }
}
