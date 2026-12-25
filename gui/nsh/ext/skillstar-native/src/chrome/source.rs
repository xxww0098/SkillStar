//! 技能卡来源标签的纯解析（`distinctSource`、`browserUrl`、`githubPageUrl`）。
//!
//! 照 Kit 的 `chrome/source.rs` 原样搬来；Kit 的用例钉在 marketplace 的
//! `card_state.rs` 与 my_skills 的 `skill_card_logic.rs` 里，页面搬过来时
//! 各自归位，这里先放一份纯函数层的（见 tests）。

use nsh_core::prelude::*;

use crate::repo_avatar::sanitize_github_owner;

/// `distinctSource`：source 去空后若等于技能名当没有。
pub fn distinct_source(source: Option<&str>, skill_name: &str) -> Option<String> {
    let trimmed = source?.trim();
    if trimmed.is_empty() || trimmed == skill_name.trim() {
        return None;
    }
    Some(trimmed.to_string())
}

/// `browserUrl`：http(s) 地址去掉尾斜杠与 .git 克隆后缀；不是地址 null。
pub fn browser_url(value: Option<&str>) -> Option<String> {
    let mut url = value.unwrap_or("").trim().to_string();
    let lower = url.to_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return None;
    }
    while url.ends_with('/') {
        url.pop();
    }
    if url.to_lowercase().ends_with(".git") {
        url.truncate(url.len() - 4);
    }
    while url.ends_with('/') {
        url.pop();
    }
    if url.is_empty() { None } else { Some(url) }
}

/// `githubPageUrl`：owner/repo[/path] → GitHub 页面地址；非法字符 null。
pub fn github_page_url(source: &str) -> Option<String> {
    let path = source.trim_matches('/');
    if path.is_empty() {
        return None;
    }
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() < 2 {
        return None;
    }
    sanitize_github_owner(Some(parts[0]))?;
    let rest_ok = parts[1..].iter().all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
    });
    if !rest_ok {
        return None;
    }
    Some(format!("https://github.com/{}", parts.join("/")))
}

/// 画廊演示件：技能卡底部的来源标签——可点的（带 URL，悬停变强调色）和不带
/// URL 的各一枚。Kit 画在 marketplace 的 board 卡上；无状态，调用方直接
/// `.child(source::gallery_demo(mode))`。
pub(crate) fn gallery_demo(mode: crate::theme::ThemeMode) -> AnyElement {
    use crate::theme::Token;
    let label = |source: &str, url: Option<&str>, id: &str| {
        let mut label = view()
            .test_id(id)
            .text_size(px(10.0))
            .line_height(px(14.0))
            .text_color(Token::FgMuted.color(mode))
            .max_w(px(168.0))
            .child(text(source.to_owned()).truncate())
            .tooltip(crate::chrome::tip(source.to_owned()));
        if let Some(url) = url {
            let url = url.to_owned();
            label = label
                .cursor_pointer()
                .hover(move |s| s.text_color(Token::Accent.color(mode)))
                .on_press(move || {
                    // 平台答不答得上来不用等（markdown 的链接也是这个写法）。
                    drop(open_url(url.clone()));
                });
        }
        label
    };
    let source = distinct_source(Some(" anthropics/skills "), "claude-helpers");
    let url = browser_url(Some("https://github.com/anthropics/skills.git/"))
        .or_else(|| source.as_deref().and_then(github_page_url));
    view()
        .test_id("gallery-source")
        .flex()
        .flex_col()
        .items_start()
        .gap(px(6.0))
        .child(label(
            source.as_deref().unwrap_or_default(),
            url.as_deref(),
            "gallery-source-linked",
        ))
        .child(label("bundled", None, "gallery-source-plain"))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{repo_avatar::owner_from_git_url, test_support::{self, desktop}};

    /// Kit marketplace `card_state.rs` 钉过的：来源去空、owner 校验、git 地址挑 owner。
    #[test]
    fn distinct_source_and_owner_helpers_follow_the_ts_helpers() {
        assert_eq!(
            distinct_source(Some(" src "), "name").as_deref(),
            Some("src")
        );
        assert_eq!(distinct_source(Some(" name "), "name"), None);
        assert_eq!(distinct_source(None, "name"), None);

        assert_eq!(
            sanitize_github_owner(Some(" @alice ")).as_deref(),
            Some("alice")
        );
        assert_eq!(sanitize_github_owner(Some("bad name")), None);
        assert_eq!(sanitize_github_owner(Some("-bad")), None);
        assert_eq!(
            owner_from_git_url(Some("https://github.com/alice/repo.git")).as_deref(),
            Some("alice")
        );
        assert_eq!(
            owner_from_git_url(Some("https://gitlab.com/alice/repo")),
            None
        );
    }

    /// Kit my_skills `skill_card_logic.rs` 钉过的：browser 地址收尾、页面地址校验。
    #[test]
    fn browser_url_and_github_page_url_strip_and_validate() {
        assert_eq!(
            browser_url(Some("https://github.com/o/r.git/")),
            Some("https://github.com/o/r".into())
        );
        assert_eq!(browser_url(Some("ftp://x")), None);
        assert_eq!(
            github_page_url("o/r"),
            Some("https://github.com/o/r".into())
        );
        assert_eq!(github_page_url("bad owner/r"), None);
        assert_eq!(github_page_url("only"), None);
    }

    /// 演示件：带 URL 的来源标签和不带的各一枚都上屏。
    #[test]
    fn the_gallery_demo_paints_both_source_labels() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(gallery_demo(crate::theme::ThemeMode::Current))
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:gallery-source")?;
        app.wait_for("text:anthropics/skills")?;
        app.wait_for("text:bundled")?;
        Ok(())
    }
}
