//! Repo avatar 的 GitHub owner 纯解析。

use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub struct GithubOwnerInput<'a> {
    pub skill_type: Option<&'a str>,
    pub source: Option<&'a str>,
    pub author: Option<&'a str>,
    pub git_url: Option<&'a str>,
}

/// 去空白与前置 @，并校验 GitHub owner/org 段。
pub use ss_marketplace::remote::sanitize_github_owner;

pub fn owner_from_git_url(git_url: Option<&str>) -> Option<String> {
    let git_url = git_url?;
    let lower = git_url.to_ascii_lowercase();
    let idx = lower.find("github.com")?;
    let after = git_url[idx + "github.com".len()..].trim_start_matches(['/', ':']);
    let owner = after.split('/').next().unwrap_or("");
    let owner = if owner.to_ascii_lowercase().ends_with(".git") {
        &owner[..owner.len() - 4]
    } else {
        owner
    };
    sanitize_github_owner(Some(owner))
}

/// 技能左上角 repo 图标的 owner：source → gitUrl → author；local 技能直接 None。
pub fn github_owner_for_skill(skill: &GithubOwnerInput<'_>) -> Option<String> {
    if skill.skill_type == Some("local") {
        return None;
    }
    if let Some(source) = skill.source.map(str::trim)
        && !source.is_empty()
        && source != "local"
        && source != "remote"
        && source.contains('/')
        && let Some(owner) = sanitize_github_owner(source.split('/').next())
    {
        return Some(owner);
    }
    if let Some(owner) = owner_from_git_url(skill.git_url) {
        return Some(owner);
    }
    sanitize_github_owner(skill.author)
}

struct Avatar;

impl gpui_kit::Asset for Avatar {
    type Source = String;
    type Output = Option<Arc<gpui_kit::RenderImage>>;

    fn load(
        owner: String,
        _: &mut gpui_kit::App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let request = tokio::runtime::Handle::try_current().map(|runtime| {
            runtime.spawn(async move { ss_marketplace::remote::github_avatar(&owner).await })
        });
        async move {
            // The branch icon remains in place for unavailable or invalid images.
            let bytes = request.ok()?.await.ok()?.ok()?;
            let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .ok()?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(2048);
            limits.max_image_height = Some(2048);
            limits.max_alloc = Some(32 * 1024 * 1024);
            reader.limits(limits);
            let mut rgba = reader.decode().ok()?.to_rgba8();
            for pixel in rgba.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            Some(Arc::new(gpui_kit::RenderImage::new(vec![
                image::Frame::new(rgba),
            ])))
        }
    }
}

pub fn repo_avatar_element(
    owner: Option<&str>,
    local: bool,
    selected: bool,
    dim: f32,
    radius: f32,
    mode: crate::theme::ThemeMode,
) -> gpui_kit::AnyElement {
    use gpui_kit::*;
    let border = if selected {
        crate::theme::Token::Accent.color(mode)
    } else if local {
        crate::theme::Token::OkBorder.color(mode)
    } else {
        crate::theme::Token::Border.color(mode)
    };
    let bg = if local {
        crate::theme::Token::OkBg.color(mode)
    } else {
        crate::theme::Token::Well.color(mode)
    };
    let mut avatar = div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(dim))
        .rounded(px(radius))
        .overflow_hidden()
        .border_1()
        .border_color(border)
        .bg(bg);
    if local {
        avatar = avatar.child(crate::icons::icon(
            "hardDrive",
            (dim * 0.48).round(),
            crate::theme::Token::Ok.color(mode),
        ));
    } else {
        avatar = avatar.child(crate::icons::icon(
            "gitBranch",
            (dim * 0.48).round(),
            crate::theme::Token::FgMuted.color(mode),
        ));
    }
    if let Some(owner) = sanitize_github_owner(owner).filter(|_| !local) {
        avatar = avatar.relative().child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    if cx
                        .try_global::<crate::single_instance::MainWindow>()
                        .is_none()
                        || !bounds.intersects(&window.content_mask().bounds)
                    {
                        return;
                    }
                    if let Some(Some(image)) = window.use_asset::<Avatar>(&owner, cx)
                        && let Err(error) = window.paint_image(
                            bounds,
                            bounds,
                            Corners::all(px(radius)),
                            image,
                            0,
                            false,
                        )
                    {
                        eprintln!("Cannot draw repository avatar: {error}");
                    }
                },
            )
            .absolute()
            .inset_0(),
        );
    }
    avatar.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_trims_at_and_rejects_invalid_handles() {
        assert_eq!(
            sanitize_github_owner(Some("@octocat")).as_deref(),
            Some("octocat")
        );
        assert_eq!(
            sanitize_github_owner(Some("  vercel-labs  ")).as_deref(),
            Some("vercel-labs")
        );
        assert_eq!(
            sanitize_github_owner(Some("team_01")).as_deref(),
            Some("team_01")
        );
        assert_eq!(sanitize_github_owner(Some("")), None);
        assert_eq!(sanitize_github_owner(Some("-invalid")), None);
        assert_eq!(sanitize_github_owner(Some("../passwd")), None);
        assert_eq!(sanitize_github_owner(Some("owner/repo")), None);
        assert_eq!(sanitize_github_owner(Some(&"a".repeat(40))), None);
    }

    #[test]
    fn owner_for_skill_prefers_source_then_git_url_then_author() {
        let source_wins = GithubOwnerInput {
            skill_type: Some("hub"),
            source: Some("mattpocock/skills"),
            author: Some("nobody"),
            git_url: Some("https://github.com/other/repo.git"),
        };
        assert_eq!(
            github_owner_for_skill(&source_wins).as_deref(),
            Some("mattpocock")
        );
        let url_wins = GithubOwnerInput {
            skill_type: Some("hub"),
            source: Some("orchestration"),
            git_url: Some("https://github.com/ephemeral-ai-lab/orca.git"),
            ..Default::default()
        };
        assert_eq!(
            github_owner_for_skill(&url_wins).as_deref(),
            Some("ephemeral-ai-lab")
        );
        let ssh_url = GithubOwnerInput {
            skill_type: Some("hub"),
            source: Some(""),
            git_url: Some("git@github.com:vercel-labs/skills.git"),
            ..Default::default()
        };
        assert_eq!(
            github_owner_for_skill(&ssh_url).as_deref(),
            Some("vercel-labs")
        );
        let author_only = GithubOwnerInput {
            skill_type: Some("hub"),
            source: Some("remote"),
            author: Some("@octocat"),
            git_url: Some(""),
        };
        assert_eq!(
            github_owner_for_skill(&author_only).as_deref(),
            Some("octocat")
        );
        let local = GithubOwnerInput {
            skill_type: Some("local"),
            source: Some("mattpocock/skills"),
            author: Some("mattpocock"),
            git_url: Some("https://github.com/mattpocock/skills"),
        };
        assert_eq!(github_owner_for_skill(&local), None);
    }
}
