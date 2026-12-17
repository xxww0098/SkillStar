//! 账号标题按实际字宽给首尾各留一半。中间省略不能拆开组合字符。
use gpui_kit::*;

#[derive(IntoElement)]
pub(super) struct AccountTitle(pub(super) String);

impl RenderOnce for AccountTitle {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let style = window.text_style();
        let size = style.font_size.to_pixels(window.rem_size());
        let height = style.line_height_in_pixels(window.rem_size());
        let text: SharedString = self.0.replace(['\n', '\r'], " ").into();
        let line =
            window
                .text_system()
                .shape_line(text.clone(), size, &[style.to_run(text.len())], None);
        // 先向上取整再交给布局，避免半个像素的误差让短标题也被省略。
        let width = line.width().ceil();
        canvas(
            move |bounds, window, cx| {
                if line.width() <= bounds.size.width {
                    return line;
                }
                let mut wrapper = cx.text_system().line_wrapper(style.font(), size);
                let dots = window.text_system().shape_line(
                    "…".into(),
                    size,
                    &[style.to_run("…".len())],
                    None,
                );
                let half = (bounds.size.width - dots.width()) / 2.;
                if half <= px(0.) {
                    return dots;
                }
                let start = wrapper
                    .truncation_range(&text, half, "", TruncateFrom::End)
                    .map_or(0, |range| range.start);
                let end = wrapper
                    .truncation_range(&text, half, "", TruncateFrom::Start)
                    .map_or(text.len(), |range| range.end);
                let short: SharedString = format!("{}…{}", &text[..start], &text[end..]).into();
                window.text_system().shape_line(
                    short.clone(),
                    size,
                    &[style.to_run(short.len())],
                    None,
                )
            },
            move |bounds, line, window, cx| {
                if let Err(error) =
                    line.paint(bounds.origin, height, TextAlign::Left, None, window, cx)
                {
                    eprintln!("Cannot paint account title: {error}");
                }
            },
        )
        .w(width)
        .max_w_full()
        .h(height)
    }
}
