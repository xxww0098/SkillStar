//! 两个技能阅读器共用的 Markdown。
//!
//! 文档取不到任意的文件和远程图片：图片一律画成它的 alt 文字；链接只上报不放行，
//! http/https 的才开出去。代码块不另起一层标签（语言的高亮照在）。

use nsh_core::{
    element::{Style, StyleRefinement},
    prelude::*,
};
use nsh_base::text_view::{
    Image, PartStyle, TextViewElement, TextViewImageContext, TextViewLinkPressEvent, TextViewStyles,
    text_view,
};

/// Markdown 视图的公共行为：文字可选可复制、不取图、不放行任意链接。
///
/// 与 Kit 的一处已确认差异：Kit 的 `translated` 用 `paragraph_gap(0.)` 把段落
/// 间距压到零（译文紧贴原文标题），nsh 的 [`text_view`] 没有按视图配段距的
/// 旋钮——块间距是引擎写死的列 gap（`BLOCK_GAP` = 正文 0.75 倍字号，与 Kit
/// 正文的默认段距一致），只有译名文档的「零段距」对不齐，真机画廊里核对观感。
fn markdown_view(markdown: impl Into<SharedString>) -> TextViewElement {
    text_view()
        .markdown(markdown.into())
        .selectable(true)
        .render_image(
            |InContext(image, _context): &InContext<Image, TextViewImageContext>| {
                text(image.alt.clone())
            },
        )
        .code_block_actions(vec![])
        .on_link_press(|event: &TextViewLinkPressEvent| {
            if openable(&event.url) {
                // 开出去就好；平台答不答得上来不用等（nsh 自己的链接也是这个写法）。
                drop(open_url(event.url.to_string()));
            }
        })
}

/// 链接只放行 http/https（照 Kit 的判断，大小写敏感）。
fn openable(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// 一段 [`PartStyle`]：从空白样式起手改。
fn part_style(refine: impl FnOnce(StyleRefinement) -> StyleRefinement) -> PartStyle {
    PartStyle(Style::from(refine(StyleRefinement::default())))
}

/// 阅读器的正文：16/24 的正文，代码块 13/21、内边距 32×28。
pub(crate) fn document(markdown: impl Into<SharedString>) -> TextViewElement {
    markdown_view(markdown)
        .styles(TextViewStyles {
            code_block: Some(part_style(|s| {
                s.rounded(px(6.))
                    .px(px(32.))
                    .py(px(28.))
                    .text_size(px(13.))
                    .line_height(px(21.))
            })),
            ..Default::default()
        })
        .text_size(px(16.))
        .line_height(px(24.))
}

/// 译名文档：14/20 的正文，标题收到 14——译名标题标注在原文标题旁边，
/// 不另起一节。
pub(crate) fn translated(markdown: impl Into<SharedString>) -> TextViewElement {
    markdown_view(markdown)
        .styles(TextViewStyles {
            heading: Some(part_style(|s| s.text_size(px(14.)).line_height(px(20.)))),
            ..Default::default()
        })
        .text_size(px(14.))
        .line_height(px(20.))
}

/// 画廊演示件：一小段阅读器正文和一小段译名节奏，无状态，调用方直接
/// `.child(markdown::gallery_demo(mode))`。
pub(crate) fn gallery_demo(_mode: crate::theme::ThemeMode) -> AnyElement {
    view()
        .test_id("gallery-markdown")
        .flex()
        .flex_col()
        .w_full()
        .child(document("## Install\n\nInstall the runtime, then pull the repo.\n\n```bash\nskillstar install ./my-skill\n```\n"))
        .child(translated("## Install\n\n安装说明的译名。\n"))
        .into_element()
}

#[cfg(test)]
mod tests {
    use nsh_core::prelude::*;

    use super::{gallery_demo, openable};
    use crate::test_support::{self, desktop};

    /// 链接只放行 http/https；别的（锚点、伪协议）不开。
    #[test]
    fn links_open_http_and_https_only() {
        assert!(openable("https://github.com/a/b"));
        assert!(openable("http://localhost:8080/readme"));
        assert!(!openable("#heading"));
        assert!(!openable("file:///etc/passwd"));
        assert!(!openable("javascript:alert(1)"));
        assert!(!openable("HTTPS://github.com/a/b"));
    }

    /// 正文渲染出标题、段落和代码块的文字。
    #[test]
    fn a_document_renders_headings_paragraphs_and_code() -> Result<(), String> {
        const DOC: &str = "## 安装\n\n先装好运行时，再拉仓库。\n\n```bash\nnpm install -g skillstar\n```\n";

        #[component]
        fn Harness() -> impl IntoElement {
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .test_id("doc")
                    .w_full()
                    .child(super::document(DOC))
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:doc")?;
        app.wait_for("text:安装")?;
        app.wait_for("text:先装好运行时，再拉仓库。")?;
        app.wait_for("text:npm install -g skillstar")?;
        Ok(())
    }

    /// 译名文档渲染出标题和正文。
    #[test]
    fn a_translated_document_renders_with_the_small_rhythm() -> Result<(), String> {
        const DOC: &str = "## Install\n\n安装说明的译名。\n";

        #[component]
        fn Harness() -> impl IntoElement {
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .test_id("translated")
                    .w_full()
                    .child(super::translated(DOC))
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:translated")?;
        app.wait_for("text:Install")?;
        app.wait_for("text:安装说明的译名。")?;
        Ok(())
    }

    /// 演示件：正文的标题、段落、代码块与译名的标题都上屏。
    #[test]
    fn the_gallery_demo_paints_both_readers() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(gallery_demo(crate::theme::ThemeMode::Current))
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:gallery-markdown")?;
        app.wait_for("text:Install the runtime, then pull the repo.")?;
        app.wait_for("text:skillstar install ./my-skill")?;
        app.wait_for("text:安装说明的译名。")?;
        Ok(())
    }
}
