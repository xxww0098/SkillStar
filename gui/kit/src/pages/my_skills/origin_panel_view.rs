//! The local source switch and repository actions share one anchored menu.
use super::{
    filters::{SOURCE_FILTERS, SourceFilter, order_repos},
    origin_menu::{ORIGIN_REPOS_VIEW_H, reinstall_locked, show_repos},
    update_icon,
    view::MySkillsPage,
};
use crate::{i18n::t, icons::icon, theme::Token};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};

pub fn origin_panel(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> impl IntoElement {
    let (mode, l) = (page.mode, page.locale);
    let repos = page.state.current_repos();
    let show = show_repos(
        page.state.source_filter,
        repos.len(),
        page.state.repo_filter.as_deref(),
    );
    let mut segment = div()
        .id("source-filter")
        .flex()
        .items_center()
        .gap(px(2.))
        .h(px(32.))
        .p(px(2.))
        .rounded(px(10.))
        .border_1()
        .border_color(Token::BorderSoft.color(mode))
        .bg(Token::Well.color(mode));
    for filter in SOURCE_FILTERS {
        let active = page.state.source_filter == filter;
        let key = match filter {
            SourceFilter::All => "toolbar.all",
            SourceFilter::Hub => "toolbar.hub",
            SourceFilter::Local => "toolbar.local",
        };
        segment = segment.child(
            div()
                .id(format!("source-filter-{}", filter.as_str()))
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .h(px(26.))
                .rounded(px(8.))
                .cursor_pointer()
                .when(active, |el| {
                    el.bg(Token::SegmentSelected.color(mode))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!active, |el| {
                    el.text_color(Token::FgMuted.color(mode))
                        .hover(move |el| el.bg(Token::PanelHover.color(mode)))
                })
                .child(t(l, key).to_owned())
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.state.source_filter = filter;
                    if filter == SourceFilter::Local {
                        p.state.repo_filter = None;
                    }
                    p.origin_menu_open = false;
                    cx.notify();
                }))
                .test_support(),
        );
    }
    let mut panel = div()
        .id("my-skills-origin-panel")
        .flex()
        .flex_col()
        .gap(px(8.))
        .w(px(if show { 340. } else { 220. }))
        .p(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .text_color(Token::Fg.color(mode))
        .text_size(px(11.))
        .child(segment.test_support());
    if !show {
        return panel.test_support();
    }
    let line = |id: String, active: bool| {
        div()
            .id(id)
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(32.))
            .gap(px(6.))
            .px(px(8.))
            .rounded(px(7.))
            .cursor_pointer()
            .when(active, |el| el.bg(Token::AccentSoft.color(mode)))
            .hover(move |el| el.bg(Token::PanelHover.color(mode)))
            .child(icon(
                if active { "check" } else { "gitBranch" },
                13.,
                if active {
                    Token::Accent
                } else {
                    Token::FgMuted
                }
                .color(mode),
            ))
    };
    panel = panel.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(8.))
            .pt(px(6.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(mode))
            .text_color(Token::FgMuted.color(mode))
            .child(t(l, "toolbar.repo").to_owned())
            .child(repos.len().to_string()),
    );
    let mut list = div()
        .id("origin-repo-scroll-list")
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            line("origin-repo-all".into(), page.state.repo_filter.is_none())
                .child(t(l, "toolbar.allRepos").to_owned())
                .on_click(cx.listener(|p, _, _, cx| {
                    p.state.repo_filter = None;
                    p.origin_menu_open = false;
                    cx.notify();
                }))
                .test_support(),
        );
    for repo in order_repos(&repos, &page.state.favorite_repos) {
        let repo_name = repo.clone();
        let favorite_repo = repo.clone();
        let reinstall_repo = repo.clone();
        let remove_repo = repo.clone();
        let selected = page.state.repo_filter.as_ref() == Some(&repo);
        let favorite = page.state.favorite_repos.contains(&repo);
        let running = page.state.reinstalling_repo.as_deref();
        let locked = reinstall_locked(running, &repo);
        let button = |id: &str, tip: &str, bg: Token| {
            let text = t(l, tip).to_owned();
            div()
                .id(format!("origin-repo-{id}-{repo}"))
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |el| el.bg(bg.color(mode)))
                .aria_label(text.clone())
                .tooltip(move |window, cx| {
                    component::tooltip::Tooltip::new(text.clone()).build(window, cx)
                })
        };
        let tip = if page.state.favorites_locked {
            "toolbar.favoriteSourceLocked"
        } else if favorite {
            "toolbar.unfavoriteSource"
        } else {
            "toolbar.favoriteSource"
        };
        let tooltip = repo.clone();
        list = list.child(
            line(format!("origin-repo-row-{repo}"), selected)
                .child(
                    div()
                        .id(format!("origin-repo-name-{repo}"))
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .child(repo.clone())
                        .tooltip(move |window, cx| {
                            component::tooltip::Tooltip::new(tooltip.clone()).build(window, cx)
                        })
                        .test_support(),
                )
                .child(
                    button("favorite", tip, Token::AmberBg)
                        .child(icon(
                            "star",
                            13.,
                            if favorite {
                                Token::AmberFg
                            } else {
                                Token::FgFaint
                            }
                            .color(mode),
                        ))
                        .on_click(cx.listener(move |p, _, _, cx| {
                            p.run_origin_repo_favorite(&favorite_repo, cx);
                            cx.stop_propagation();
                        }))
                        .test_support(),
                )
                .child(
                    button("reinstall", "toolbar.reinstallSource", Token::PanelHover)
                        .when(locked, |el| el.opacity(0.5))
                        .child(if running == Some(repo.as_str()) {
                            update_icon::spin(
                                format!("repo-spin-{repo}"),
                                "refresh",
                                13.,
                                Token::AccentFg.color(mode),
                                cx,
                            )
                        } else {
                            icon("refresh", 13., Token::FgMuted.color(mode))
                        })
                        .on_click(cx.listener(move |p, _, _, cx| {
                            p.run_origin_repo_reinstall(&reinstall_repo, cx);
                            cx.stop_propagation();
                        }))
                        .test_support(),
                )
                .child(
                    button("remove", "toolbar.removeSource", Token::DangerBg)
                        .child(icon("trash", 13., Token::FgMuted.color(mode)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let repo = remove_repo.clone();
                            let names = this
                                .state
                                .skills
                                .iter()
                                .filter(|s| s.source.as_deref() == Some(&repo))
                                .map(|s| s.name.clone())
                                .collect::<Vec<_>>();
                            crate::dialog::Confirm::uninstall(
                                this.locale,
                                crate::dialog::uninstall_title_count(this.locale, names.len()),
                            )
                            .open(
                                this.locale,
                                this.mode,
                                window,
                                cx,
                                move |page, cx| {
                                    if page
                                        .state
                                        .skills
                                        .iter()
                                        .filter(|s| s.source.as_deref() == Some(&repo))
                                        .map(|s| &s.name)
                                        .eq(names.iter())
                                    {
                                        page.run_origin_repo_remove(&repo, cx);
                                    }
                                },
                            );
                            cx.stop_propagation();
                        }))
                        .test_support(),
                )
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.state.repo_filter = (!selected).then(|| repo_name.clone());
                    p.origin_menu_open = false;
                    cx.notify();
                }))
                .test_support(),
        );
    }
    panel
        .child(
            div()
                .id("origin-repo-scroll")
                .max_h(px(ORIGIN_REPOS_VIEW_H))
                .overflow_y_scroll()
                .child(list.test_support())
                .test_support(),
        )
        .test_support()
}

pub(crate) fn reinstall_job(page: &MySkillsPage, cx: &App) -> AnyElement {
    let Some(source) = page.state.reinstalling_repo.as_deref() else {
        return div().into_any_element();
    };
    let mode = page.mode;
    div()
        .id("reinstall-job")
        .w(px(320.))
        .p(px(12.))
        .rounded(px(16.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .text_color(Token::Fg.color(mode))
        .text_size(px(12.))
        .shadow_lg()
        .occlude()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(update_icon::spin(
            "repo-reinstalling".into(),
            "refresh",
            16.,
            Token::AccentFg.color(mode),
            cx,
        ))
        .child(div().flex_1().truncate().child(crate::i18n::tf(
            page.locale,
            "wait.reinstalling",
            &[("source", source)],
        )))
        .test_support()
        .into_any_element()
}
