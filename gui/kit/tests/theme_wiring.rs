//! Theme wiring 的无头测试：apply 之后 gpui-component 的全局 Theme 是 SkillStar 的调色板。

use gpui_kit::TestAppContext;
use gpui_kit::component::theme::Theme;
use ss_gui_kit::theme::{ThemeMode, Token};
use ss_gui_kit::theme_wiring;

#[gpui_kit::test]
fn apply_writes_the_skillstar_palette(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);

    cx.update(|cx| theme_wiring::apply(cx, ThemeMode::Paper));
    cx.read(|cx| {
        let theme = Theme::global(cx);
        assert!(!theme.mode.is_dark());
        assert_eq!(theme.background, Token::Bg.color(ThemeMode::Paper));
        assert_eq!(theme.foreground, Token::Fg.color(ThemeMode::Paper));
        assert_eq!(theme.accent, Token::AccentSoft.color(ThemeMode::Paper));
        assert_eq!(theme.primary, Token::Primary.color(ThemeMode::Paper));
        assert_eq!(theme.danger, Token::Danger.color(ThemeMode::Paper));
    });

    cx.update(|cx| theme_wiring::apply(cx, ThemeMode::Current));
    cx.read(|cx| {
        let theme = Theme::global(cx);
        assert!(theme.mode.is_dark());
        assert_eq!(theme.background, Token::Bg.color(ThemeMode::Current));
        assert_eq!(theme.foreground, Token::Fg.color(ThemeMode::Current));
        assert_eq!(theme.primary, Token::Primary.color(ThemeMode::Current));
    });
}
