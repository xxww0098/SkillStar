//! GitHub 仓库头像：owner 的纯解析，和画头像的元素。
//!
//! 头像的字节来自域层（[`ss_marketplace::remote::github_avatar`]：走应用代理、落盘缓存），
//! 界面只把字节编成 `data:` URI 交给 [`image`]——远程 HTTP 一律经域层，界面不自己发请求
//! （AGENTS.md 的红线；让引擎直接吃 `https` 地址会绕开应用代理和用户代理配置）。
//! Kit 用 `window.use_asset` 按可见区域懒取；这里第一次有人要某个 owner 的头像时取一次，
//! 取到的记在按 owner 存的信号里，取到之前什么都不画，底下的占位图标留在原地，取不到
//! （或认不出格式）也退占位——和 Kit 一致。

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

use nsh_core::prelude::*;

/// 技能的元数据，[`github_owner_for_skill`] 从这里挑 owner。
#[derive(Clone, Copy, Debug, Default)]
pub struct GithubOwnerInput<'a> {
    pub skill_type: Option<&'a str>,
    pub source: Option<&'a str>,
    pub author: Option<&'a str>,
    pub git_url: Option<&'a str>,
}

/// 去空白与前置 @，并校验 GitHub owner/org 段。
pub use ss_marketplace::remote::sanitize_github_owner;

/// 从 git 地址里挑出 GitHub owner（ssh、https 都认）。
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

/// 取一个 owner 的头像字节（在 tokio 的阻塞线程上跑）：`None` 是取不到。产品是域层的
/// [`ss_marketplace::remote::github_avatar`]；测试换成假的。
type Fetch = fn(String) -> Option<Vec<u8>>;

thread_local! {
    /// 每个 owner 的头像：取到之后是 `data:` URI，之前是空串。在表里就是「取过了」：
    /// 一个 owner 一次运行里只取一次，取不到也不重试（Kit 同样退占位）。
    static AVATARS: RefCell<HashMap<String, Signal<SharedString>>> = RefCell::new(HashMap::new());
    /// 此刻取字节的那一步。要在引擎线程上换：无头引擎跑在自己的线程上。
    static FETCH: Cell<Fetch> = const { Cell::new(DEFAULT_FETCH) };
}

/// 产品里取头像走域层（应用代理、落盘缓存都在那一头）。
#[cfg(not(test))]
fn domain_fetch(owner: String) -> Option<Vec<u8>> {
    // 这里是 tokio 的阻塞线程：域层那一步是 async 的，用这个线程所在的运行时把它跑完
    // （运行时是多线程的，I/O 和定时器在它的工作线程上转）。
    let runtime = tokio::runtime::Handle::try_current().ok()?;
    runtime
        .block_on(ss_marketplace::remote::github_avatar(&owner))
        .ok()
}

/// 测试里默认不取：测试不碰网络、不写真实的头像缓存。要头像的用例在夹具里（引擎线程上）
/// 装假的取头像函数。
#[cfg(test)]
fn fetch_nothing(owner: String) -> Option<Vec<u8>> {
    let _ = owner;
    None
}

#[cfg(not(test))]
const DEFAULT_FETCH: Fetch = domain_fetch;
#[cfg(test)]
const DEFAULT_FETCH: Fetch = fetch_nothing;

/// 只当「在不在引擎里」的探针：[`try_global`] 在引擎外给 `None`。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct OnEngine;

/// `owner` 的头像到了没有：到了是它的 `data:` URI，没到是 `None`。读它就订阅它——头像
/// 到货时读过的绑定重跑。第一次问到某个 owner 时去取：信号和任务都挂在 detached 的
/// owner 下，所以在渲染函数里问也没关系，不随某一轮重画被清。不在引擎里（纯逻辑
/// 单测）不取、不画。
fn avatar_uri(owner: &str) -> Option<SharedString> {
    try_global::<OnEngine>()?;
    let (signal, first_time) = AVATARS.with(|avatars| {
        let mut avatars = avatars.borrow_mut();
        if let Some(signal) = avatars.get(owner) {
            return (*signal, false);
        }
        let signal = Owner::detached().run(|| signal(SharedString::default()));
        avatars.insert(owner.to_owned(), signal);
        (signal, true)
    });
    if first_time {
        fetch(owner.to_owned(), signal);
    }
    let uri = signal.get();
    (!uri.is_empty()).then_some(uri)
}

/// 取 `owner` 的头像，取到了写进它的信号。
fn fetch(owner: String, signal: Signal<SharedString>) {
    // 取头像丢给 tokio 的阻塞线程，引擎线程上只等它的结果。
    // 在引擎线程上取那一步：阻塞线程有自己的线程局部量，读不到这里换上的。
    let fetch = FETCH.with(Cell::get);
    let job = blocking(move || fetch(owner));
    Owner::detached().run(|| spawn(async move {
        let Ok(Some(bytes)) = job.await else {
            return;
        };
        if let Some(uri) = crate::embedded_image::raster_uri(&bytes) {
            // 并进一轮更新：从任务里写信号和从监听器里写一样走更新轮的收尾。
            batch(|| signal.set(uri));
        }
    }));
}

/// 技能卡上的 repo 头像：方框里一枚占位图标，有 owner 时把远程头像盖在上面。
/// `local` 技能画硬盘图标（绿框），远程的画分支图标；`selected` 把框换成强调色。
///
/// marketplace 与 my_skills 页都要用（Kit 同为 pub）。
pub fn repo_avatar_element(
    owner: Option<&str>,
    local: bool,
    selected: bool,
    dim: f32,
    radius: f32,
    mode: crate::theme::ThemeMode,
) -> AnyElement {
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
    let (glyph, ink) = if local {
        ("hardDrive", crate::theme::Token::Ok.color(mode))
    } else {
        ("gitBranch", crate::theme::Token::FgMuted.color(mode))
    };
    let mut avatar = view()
        .test_id("avatar-frame")
        .flex()
        .items_center()
        .justify_center()
        .size(px(dim))
        .rounded(px(radius))
        .overflow_hidden()
        .border_1()
        .border_color(border)
        .bg(bg)
        .child(crate::icons::icon(glyph, (dim * 0.48).round(), ink));
    if let Some(owner) = sanitize_github_owner(owner).filter(|_| !local) {
        // 头像压在占位图标上：取到之前不挂这张图（占位留在底下），到货了才挂。
        let waiting = owner.clone();
        let arrived = owner;
        avatar = avatar.relative().child(
            when(
                move || avatar_uri(&waiting).is_some(),
                move || {
                    let arrived = arrived.clone();
                    image(move || avatar_uri(&arrived).unwrap_or_default())
                        .test_id("avatar-image")
                        .size(px(dim))
                        .object_fit(ResizeMode::Cover)
                        .rounded(px(radius))
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                },
            ),
        );
    }
    avatar.into_element()
}

/// 画廊演示件：一枚 local 头像（硬盘、绿框）、一枚远程 owner 头像、一枚没有
/// 合法 owner 的占位框，无状态，调用方直接 `.child(repo_avatar::gallery_demo(mode))`。
pub(crate) fn gallery_demo(mode: crate::theme::ThemeMode) -> AnyElement {
    view()
        .test_id("gallery-avatars")
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(repo_avatar_element(None, true, false, 34.0, 9.0, mode))
        .child(repo_avatar_element(Some("octocat"), false, false, 34.0, 9.0, mode))
        .child(repo_avatar_element(None, false, true, 34.0, 9.0, mode))
        .into_element()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::test_support::{self, desktop};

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

    /// 假的取头像：`octocat` 给一份 PNG 开头的字节，别的 owner 给不出。
    fn fetch_png(owner: String) -> Option<Vec<u8>> {
        (owner == "octocat").then(|| b"\x89PNG\r\n\x1a\n not a real png".to_vec())
    }

    /// 假的取头像：取回一段不是图的东西（域层不放这种字节出来，这里只验界面这一侧）。
    fn fetch_garbage(owner: String) -> Option<Vec<u8>> {
        let _ = owner;
        Some(b"<html>rate limited</html>".to_vec())
    }

    /// 头像元素的框：local 画硬盘、没有合法 owner 时不铺远程图，有 owner 时等头像
    /// 到货再铺一张按框尺寸排布的图。
    #[test]
    fn the_avatar_frame_layers_the_remote_image_over_the_placeholder() -> Result<(), String> {
        use crate::theme::ThemeMode;
        #[component]
        fn Harness() -> impl IntoElement {
            FETCH.with(|fetch| fetch.set(fetch_png));
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .child(repo_avatar_element(Some("octocat"), false, false, 34., 9., ThemeMode::Current))
                    .child(repo_avatar_element(Some("octocat"), true, false, 34., 9., ThemeMode::Current))
                    .child(repo_avatar_element(Some("-bad"), false, true, 24., 6., ThemeMode::Current))
                    .child(repo_avatar_element(None, false, false, 24., 6., ThemeMode::Current))
                    .into_element()
            })
        }

        let root = nsh_engine::Root::of::<Harness>();
        let mut app = desktop(root);
        // 四个头像（同名的框按位置取）都上屏了。
        app.wait_for("id:avatar-frame >> nth=3")?;
        assert_eq!(
            app.screen().count("id:avatar-image").map_err(|error| error.to_string())?,
            0,
            "nothing is layered on before the avatar arrives"
        );
        // 有合法 owner 的远程头像到了：图按框的尺寸排布。
        app.wait_for("id:avatar-image")?;
        let frame = app
            .screen()
            .layout("id:avatar-frame >> nth=0")?
            .expect("the avatar frame is on screen");
        assert_eq!(frame.bounds.size.width.0, 34.0);
        let image = app
            .screen()
            .layout("id:avatar-image")?
            .expect("the remote avatar is layered on");
        assert_eq!(image.bounds.size.width.0, 34.0);
        assert_eq!(image.bounds.size.height.0, 34.0);
        // local 技能和非法（或没有）owner：只有框，不铺远程图。
        assert_eq!(
            app.screen().count("id:avatar-image").map_err(|error| error.to_string())?,
            1,
            "only the valid remote owner layers an image"
        );
        Ok(())
    }

    /// 「只取一次」那个用例自己的计数：别的用例并行跑，共用一个计数会串。
    static ONCE_CALLS: AtomicUsize = AtomicUsize::new(0);

    fn fetch_png_counted(owner: String) -> Option<Vec<u8>> {
        ONCE_CALLS.fetch_add(1, Ordering::Relaxed);
        (owner == "octocat").then(|| b"\x89PNG\r\n\x1a\n not a real png".to_vec())
    }

    /// 同一个 owner 出现在几张卡上就只取一次，几张卡一起换上头像。
    #[test]
    fn an_owner_is_fetched_once_however_many_cards_show_it() -> Result<(), String> {
        use crate::theme::ThemeMode;
        ONCE_CALLS.store(0, Ordering::Relaxed);
        #[component]
        fn Harness() -> impl IntoElement {
            FETCH.with(|fetch| fetch.set(fetch_png_counted));
            test_support::window(|| {
                view()
                    .flex()
                    .flex_row()
                    .children((0..3).map(|_| {
                        repo_avatar_element(Some("octocat"), false, false, 24., 6., ThemeMode::Current)
                    }))
                    .into_element()
            })
        }

        let root = nsh_engine::Root::of::<Harness>();
        let mut app = desktop(root);
        app.wait_for("id:avatar-image >> nth=2")?;
        assert_eq!(ONCE_CALLS.load(Ordering::Relaxed), 1);
        Ok(())
    }

    /// 取不到、或取回的不是图：不铺图，占位图标留在框里。
    #[test]
    fn a_failed_or_unrecognized_avatar_leaves_the_placeholder() -> Result<(), String> {
        #[component]
        fn Unreachable() -> impl IntoElement {
            FETCH.with(|current| current.set(fetch_nothing));
            avatar_only()
        }
        #[component]
        fn Garbage() -> impl IntoElement {
            FETCH.with(|current| current.set(fetch_garbage));
            avatar_only()
        }
        for root in [nsh_engine::Root::of::<Unreachable>(), nsh_engine::Root::of::<Garbage>()] {
            let mut app = desktop(root);
            app.wait_for("id:avatar-frame")?;
            app.wait(std::time::Duration::from_millis(300))?;
            assert_eq!(
                app.screen().count("id:avatar-image").map_err(|error| error.to_string())?,
                0,
                "an avatar that did not arrive as an image is not layered on"
            );
            assert_eq!(
                app.screen().count("id:avatar-frame").map_err(|error| error.to_string())?,
                1
            );
        }
        Ok(())
    }

    /// 只有一个远程头像的窗口。
    fn avatar_only() -> nsh_core::element::desktop::Window {
        use crate::theme::ThemeMode;
        test_support::window(|| {
            view()
                .flex()
                .child(repo_avatar_element(Some("nobody"), false, false, 24., 6., ThemeMode::Current))
                .into_element()
        })
    }

    /// 这条用例自己的计数：和「只取一次」那条各数各的，并行跑也不串。
    static OUTSIDE_CALLS: AtomicUsize = AtomicUsize::new(0);

    fn fetch_png_counted_here(owner: String) -> Option<Vec<u8>> {
        OUTSIDE_CALLS.fetch_add(1, Ordering::Relaxed);
        (owner == "octocat").then(|| b"\x89PNG\r\n\x1a\n not a real png".to_vec())
    }

    /// 不在引擎里（纯逻辑单测那种调用）：不取、不画。
    #[test]
    fn outside_an_engine_nothing_is_fetched() {
        OUTSIDE_CALLS.store(0, Ordering::Relaxed);
        FETCH.with(|current| current.set(fetch_png_counted_here));
        assert_eq!(avatar_uri("octocat"), None);
        assert!(AVATARS.with(|avatars| avatars.borrow().is_empty()));
        assert_eq!(OUTSIDE_CALLS.load(Ordering::Relaxed), 0);
    }

    /// 演示件：三枚头像框排成一行；有 owner 的那枚铺了远程图（网络不通时
    /// 只是不画，框照在）。
    #[test]
    fn the_gallery_demo_lays_out_avatar_frames() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            use crate::theme::ThemeMode;
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(gallery_demo(ThemeMode::Current))
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:gallery-avatars")?;
        // 三枚框都在。
        let frames = app
            .screen()
            .count("id:avatar-frame")
            .map_err(|error| error.to_string())?;
        assert_eq!(frames, 3);
        let first = app
            .screen()
            .layout("id:avatar-frame >> nth=0")
            .map_err(|error| error.to_string())?
            .expect("the first frame is on screen");
        assert_eq!(first.bounds.size.width.0, 34.0);
        Ok(())
    }
}
