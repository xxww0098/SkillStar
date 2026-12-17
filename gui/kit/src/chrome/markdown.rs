//! Markdown shown by both skill readers. Documents cannot fetch arbitrary files or remote images.
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::*;
use std::sync::Arc;

fn markdown(id: impl Into<ElementId>, text: impl Into<SharedString>) -> TextView {
    TextView::markdown(id, text)
        .selectable(true)
        .scrollable(false)
        // Keep the fence language for highlighting without a second label over the content.
        .code_block_actions(|_, _, _| div())
        .image_source(|_| ImageSource::Custom(Arc::new(|_, _| None)))
        .on_link_click(|url, _, _, cx| {
            if url.starts_with("https://") || url.starts_with("http://") {
                cx.open_url(url);
            }
        })
}

pub(crate) fn document(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
) -> impl IntoElement {
    markdown(id, text)
        .style(TextViewStyle {
            code_block: StyleRefinement::default()
                .rounded(px(6.))
                .px(px(32.))
                .py(px(28.))
                .text_size(px(13.))
                .line_height(px(21.)),
            ..Default::default()
        })
        .text_size(px(16.))
        .line_height(px(24.))
}

pub(crate) fn translated(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
) -> impl IntoElement {
    // Translated headings annotate the preceding heading without starting a second section.
    markdown(id, text)
        .style(TextViewStyle {
            paragraph_gap: rems(0.),
            heading_font_size: Some(Arc::new(|_, _| px(14.))),
            ..Default::default()
        })
        .text_size(px(14.))
        .line_height(px(20.))
}
