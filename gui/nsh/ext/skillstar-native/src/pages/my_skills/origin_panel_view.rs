//! 来源筛选与仓库动作共用的一张锚定菜单（Kit 的 `origin_panel_view.rs`）。

use nsh_core::prelude::*;

use super::{MySkillsPage, view::PageCx};
use crate::{
    i18n::{t, tf},
    pages::my_skills::{
        filters::{SOURCE_FILTERS, SourceFilter, order_repos},
        origin_menu::{ORIGIN_REPOS_VIEW_H, reinstall_locked, show_repos},
    },
    theme::{Token, mode},
};

/// 来源菜单：`source-filter` 三段 + 仓库行（收藏 / 重装 / 移除，整行点是过滤）。
pub(super) fn origin_panel(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let theme = mode().get();
    let locale = page.locale;
    let repos = page.state.current_repos();
    let show = show_repos(
        page.state.source_filter,
        repos.len(),
        page.state.repo_filter.as_deref(),
    );
    let mut segment = view()
        .test_id("source-filter")
        .flex()
        .items_center()
        .gap(px(2.))
        .h(px(32.))
        .p(px(2.))
        .rounded(px(10.))
        .border_1()
        .border_color(Token::BorderSoft.color(theme))
        .bg(Token::Well.color(theme));
    for filter in SOURCE_FILTERS {
        let active = page.state.source_filter == filter;
        let key = match filter {
            SourceFilter::All => "toolbar.all",
            SourceFilter::Hub => "toolbar.hub",
            SourceFilter::Local => "toolbar.local",
        };
        let mut slot = view()
            .test_id(&format!("source-filter-{}", filter.as_str()))
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .h(px(26.))
            .rounded(px(8.))
            .cursor_pointer()
            .child(text(t(locale, key).to_string()));
        slot = if active {
            slot.bg(Token::SegmentSelected.color(theme))
                .font_weight(FontWeight::SEMIBOLD)
        } else {
            slot.text_color(Token::FgMuted.color(theme))
                .hover(move |s| s.bg(Token::PanelHover.color(theme)))
        };
        segment = segment.child(slot.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.state.source_filter = filter;
            if filter == SourceFilter::Local {
                page.state.repo_filter = None;
            }
            page.origin_menu_open = false;
            cx.notify();
        })));
    }
    let mut panel = view()
        .test_id("my-skills-origin-panel")
        .flex()
        .flex_col()
        .gap(px(8.))
        .w(px(if show { 340. } else { 220. }))
        .p(px(8.))
        .rounded(px(12.))
        .map(|el| crate::material::Surface::Floating.style(el, theme))
        .text_color(Token::Fg.color(theme))
        .text_size(px(11.))
        .child(segment);
    if !show {
        return panel.into_element();
    }
    panel = panel.child(
        view()
            .flex()
            .items_center()
            .justify_between()
            .px(px(8.))
            .pt(px(6.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(theme))
            .text_color(Token::FgMuted.color(theme))
            .child(text(t(locale, "toolbar.repo").to_string()))
            .child(text(repos.len().to_string())),
    );
    let mut list = view()
        .test_id("origin-repo-scroll-list")
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            repo_line(theme, "origin-repo-all", page.state.repo_filter.is_none())
                .child(text(t(locale, "toolbar.allRepos").to_string()))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.repo_filter = None;
                    page.origin_menu_open = false;
                    cx.notify();
                })),
        );
    for repo in order_repos(&repos, &page.state.favorite_repos) {
        let selected = page.state.repo_filter.as_ref() == Some(&repo);
        let favorite = page.state.favorite_repos.contains(&repo);
        let running = page.state.reinstalling_repo.as_deref();
        let locked = reinstall_locked(running, &repo);
        let tip = if page.state.favorites_locked {
            "toolbar.favoriteSourceLocked"
        } else if favorite {
            "toolbar.unfavoriteSource"
        } else {
            "toolbar.favoriteSource"
        };
        let favorite_repo = repo.clone();
        let reinstall_repo = repo.clone();
        let remove_repo = repo.clone();
        let row_repo = repo.clone();
        let mut line = repo_line(theme, &format!("origin-repo-row-{repo}"), selected)
            .child(
                view()
                    .test_id(&format!("origin-repo-name-{repo}"))
                    .flex_1()
                    .min_w(px(0.))
                    .tooltip(crate::chrome::tip(repo.clone()))
                    .child(text(repo.clone()).truncate()),
            )
            .child(
                repo_button(theme, &format!("origin-repo-favorite-{repo}"), t(locale, tip).to_string(), Token::AmberBg)
                    .child(crate::icons::icon(
                        "star",
                        13.,
                        if favorite {
                            Token::AmberFg
                        } else {
                            Token::FgFaint
                        }
                        .color(theme),
                    ))
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        page.run_origin_repo_favorite(&favorite_repo, cx);
                    })),
            )
            .child({
                let mut reinstall = repo_button(
                    theme,
                    &format!("origin-repo-reinstall-{repo}"),
                    t(locale, "toolbar.reinstallSource").to_string(),
                    Token::PanelHover,
                );
                if locked {
                    reinstall = reinstall.opacity(0.5);
                }
                reinstall
                    .child(if running == Some(repo.as_str()) {
                        crate::icons::spin(
                            format!("repo-spin-{repo}"),
                            "refresh",
                            13.,
                            Token::AccentFg.color(theme),
                        )
                    } else {
                        crate::icons::icon("refresh", 13., Token::FgMuted.color(theme))
                    })
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        page.run_origin_repo_reinstall(&reinstall_repo, cx);
                    }))
            })
            .child(
                repo_button(theme, &format!("origin-repo-remove-{repo}"), t(locale, "toolbar.removeSource").to_string(), Token::DangerBg)
                    .child(crate::icons::icon("trash", 13., Token::FgMuted.color(theme)))
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        let repo = remove_repo.clone();
                        let names: Vec<String> = page
                            .state
                            .skills
                            .iter()
                            .filter(|s| s.source.as_deref() == Some(repo.as_str()))
                            .map(|s| s.name.clone())
                            .collect();
                        crate::dialog::Confirm::uninstall(
                            page.locale,
                            crate::dialog::uninstall_title_count(page.locale, names.len()),
                        )
                        .open(cx, move |page, cx| {
                            if page
                                .state
                                .skills
                                .iter()
                                .filter(|s| s.source.as_deref() == Some(repo.as_str()))
                                .map(|s| &s.name)
                                .eq(names.iter())
                            {
                                page.run_origin_repo_remove(&repo, cx);
                            }
                        });
                    })),
            );
        line = line.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.state.repo_filter = if selected { None } else { Some(row_repo.clone()) };
            page.origin_menu_open = false;
            cx.notify();
        }));
        list = list.child(line);
    }
    panel.child(
        crate::chrome::scroller()
            .test_id("origin-repo-scroll")
            .max_h(px(ORIGIN_REPOS_VIEW_H))
            .child(list),
    )
    .into_element()
}

/// 一行仓库（或「全部仓库」）：active 时铺 AccentSoft，悬停铺 PanelHover。
fn repo_line(
    theme: crate::theme::ThemeMode,
    id: &str,
    active: bool,
) -> nsh_core::element::View {
    let mut line = view()
        .test_id(id)
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(32.))
        .gap(px(6.))
        .px(px(8.))
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::PanelHover.color(theme)))
        .child(crate::icons::icon(
            if active { "check" } else { "gitBranch" },
            13.,
            if active {
                Token::Accent
            } else {
                Token::FgMuted
            }
            .color(theme),
        ));
    if active {
        line = line.bg(Token::AccentSoft.color(theme));
    }
    line
}

/// 行尾的一颗小方钮：24 见方，悬停铺给定的底色。`tip` 是已翻好的提示文案。
fn repo_button(
    theme: crate::theme::ThemeMode,
    id: &str,
    tip: String,
    hover_bg: Token,
) -> nsh_core::element::View {
    view()
        .test_id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg.color(theme)))
        .label(tip.clone())
        .tooltip(crate::chrome::tip(tip))
}

/// 工作区角落的「正在按来源重装」任务卡（壳的 `corner_cards` 挂）。
pub(crate) fn reinstall_job(page: &MySkillsPage) -> AnyElement {
    let Some(source) = page.state.reinstalling_repo.as_deref() else {
        return view().into_element();
    };
    let theme = mode().get();
    view()
        .test_id("reinstall-job")
        .w(px(320.))
        .p(px(12.))
        .rounded(px(16.))
        .map(|el| crate::material::Surface::Floating.style(el, theme))
        .text_color(Token::Fg.color(theme))
        .text_size(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .child(crate::icons::spin(
            "repo-reinstalling".into(),
            "refresh",
            16.,
            Token::AccentFg.color(theme),
        ))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .child(text(tf(
                    page.locale,
                    "wait.reinstalling",
                    &[("source", source)],
                ))
                .truncate()),
        )
        .into_element()
}
