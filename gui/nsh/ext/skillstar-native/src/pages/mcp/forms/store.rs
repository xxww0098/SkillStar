//! 商店安装表单。头尾固定，长说明、配置项和智能体在中间滚动。

use nsh_core::prelude::*;

use super::super::{
    forms,
    view::{McpPage, PageCx},
};
use crate::theme::{ThemeMode, Token};
use crate::{
    chrome::field::field,
    i18n::t,
    pages::mcp::{
        mcp_strings::{ms, msf},
        state_filters::visible_agents,
        types::McpAgentTarget,
    },
};

fn install_targets(page: &McpPage) -> Vec<McpAgentTarget> {
    visible_agents(
        &page.state.agents,
        &page.state.servers,
        page.state.store_installed_only,
    )
}

fn select_listed_targets(page: &mut McpPage, select: bool) {
    let listed = install_targets(page);
    let selected = &mut page.state.store_request.agents;
    if select {
        for agent in listed {
            if !selected.contains(&agent.id) {
                selected.push(agent.id);
            }
        }
    } else {
        selected.retain(|id| !listed.iter().any(|agent| agent.id == *id));
    }
    page.state.store_error = None;
}

fn install_agents(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    let (m, l) = (mode, page.locale);
    let scope = if page.state.store_installed_only {
        msf(
            l,
            "agentScopeAll",
            &[("n", &page.state.agents.len().to_string())],
        )
    } else {
        ms(l, "agentScopeInstalled")
    };
    let mut row = view()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(super::editor::editor_label(page, "storeAgentsLabel", m).flex_1());
    for (id, label, select) in [
        (
            "mcp-store-agents-select-all",
            t(l, "common.selectAll").to_string(),
            Some(true),
        ),
        (
            "mcp-store-agents-deselect-all",
            t(l, "common.deselectAll").to_string(),
            Some(false),
        ),
        ("mcp-store-agent-scope", scope, None),
    ] {
        row = row.child(
            view()
                .test_id(id)
                .px(px(8.))
                .h(px(24.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Token::FgMuted.color(m))
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(Token::PanelHover.color(m))
                        .text_color(Token::Fg.color(m))
                })
                .child(text(label))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    if let Some(value) = select {
                        select_listed_targets(page, value);
                    } else {
                        page.state.store_installed_only ^= true;
                    }
                    cx.notify();
                })),
        );
    }
    let mut agents = view().flex().flex_wrap().gap(px(6.));
    for agent in install_targets(page) {
        let id = agent.id.clone();
        let name = agent.name.clone();
        let checked = page.state.store_request.agents.contains(&id);
        let mut tile = view()
            .test_id(&format!("mcp-store-agent-{id}"))
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(9.))
            .h(px(28.))
            .border_1()
            .rounded(px(8.))
            .text_size(px(10.))
            .cursor_pointer()
            .border_color(
                if checked {
                    Token::AccentSoftEdge
                } else {
                    Token::Border
                }
                .color(m),
            )
            .bg(if checked { Token::AccentSoft } else { Token::Bg }.color(m))
            .text_color(if checked { Token::AccentFg } else { Token::Fg }.color(m))
            .font_weight(if checked {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .child(crate::agent_icons::agent_icon_image(
                &id,
                m.is_light(),
                14.,
                false,
            ))
            .child(text(name));
        if !checked {
            tile = tile.hover(move |s| {
                s.bg(Token::PanelHover.color(m))
                    .border_color(Token::Edge.color(m))
            });
        }
        agents = agents.child(
            tile.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                let targets = &mut page.state.store_request.agents;
                if targets.contains(&id) {
                    targets.retain(|a| a != &id);
                } else {
                    targets.push(id.clone());
                }
                page.state.store_error = None;
                cx.notify();
            })),
        );
    }
    view()
        .flex()
        .flex_col()
        .gap(px(8.))
        .flex_shrink_0()
        .child(row)
        .child(agents)
}

/// 安装弹窗的卡片：说明、名字、配置项、目标智能体，底部「安装」。
pub(in crate::pages::mcp) fn store_form(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let (l, m) = (page.locale, mode);
    let request = &page.state.store_request;
    let item = &request.item;
    let mut col = view().flex().flex_col().gap(px(12.));
    if !item.description.is_empty() {
        col = col.child(
            view()
                .flex_shrink_0()
                .p(px(10.))
                .bg(Token::Well.color(m))
                .rounded(px(10.))
                .border_1()
                .border_color(Token::BorderSoft.color(m))
                .text_size(px(11.))
                .line_height(px(18.))
                .text_color(Token::FgMuted.color(m))
                .child(text(item.description.clone())),
        );
    }
    col = col.child(super::editor::editor_input(
        page,
        "mcp-store-install-name",
        "storeNameLabel",
        field(
            cx,
            "install-name",
            request.name.as_deref().unwrap_or_default(),
            item.name.clone(),
            |page, v, _| {
                page.state.store_request.name = Some(v);
                page.state.store_error = None;
            },
        ),
        m,
    ));
    for spec in &item.inputs {
        let key = spec.key.clone();
        let label = if spec.label.is_empty() {
            spec.key.clone()
        } else {
            spec.label.clone()
        };
        let input = field(
            cx,
            format!("store-{key}"),
            request
                .values
                .get(&key)
                .map(String::as_str)
                .unwrap_or_default(),
            spec.placeholder.clone(),
            move |page, v, _| {
                page.state.store_request.values.insert(key.clone(), v);
                page.state.store_error = None;
            },
        )
        .compact_code();
        col = col.child(
            view()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(5.))
                .text_size(px(10.))
                .line_height(px(13.))
                .text_color(Token::FgMuted.color(m))
                .child(
                    view()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(label))
                        .children(spec.required.then(|| {
                            view()
                                .test_id(&format!("mcp-store-required-{}", spec.key))
                                .rounded(px(5.))
                                .bg(Token::AccentSoft.color(m))
                                .text_color(Token::AccentFg.color(m))
                                .px(px(6.))
                                .py(px(1.))
                                .child(text(ms(l, "storeInstallRequiredTag")))
                                .into_element()
                        })),
                )
                .children((!spec.description.is_empty()).then(|| {
                    view()
                        .child(text(spec.description.clone()))
                        .into_element()
                }))
                .child(forms::form_row(
                    format!("mcp-store-input-{}", spec.key),
                    if spec.secret {
                        input.secret()
                    } else {
                        input
                    },
                    false,
                    m,
                )),
        );
    }
    col = col.child(install_agents(page, cx, m));
    let mut card = view()
        .test_id("mcp-store-install")
        .flex()
        .flex_col()
        .min_h(px(0.))
        .flex_shrink(1.0)
        .child(forms::modal_header(
            page,
            cx,
            m,
            format!("{}: {}", ms(l, "storeInstallModalTitle"), item.title),
            "mcp-store-install-close",
        ))
        .child(
            crate::chrome::scroller()
                .test_id("mcp-store-install-scroll")
                .min_h(px(0.))
                .max_h(px(440.))
                .flex_shrink(1.0)
                .p(px(18.))
                .child(col.into_element()),
        );
    if let Some(error) = page.state.store_error.clone() {
        card = card.child(
            view()
                .test_id("mcp-store-install-error")
                .role(AccessibilityRole::Alert)
                .label(error.clone())
                .mx(px(18.))
                .mb(px(10.))
                .flex_shrink_0()
                .bg(Token::DangerBg.color(m))
                .rounded(px(8.))
                .p(px(8.))
                .text_size(px(11.))
                .text_color(Token::Danger.color(m))
                .child(text(error)),
        );
    }
    card.child(forms::form_footer(
        page,
        cx,
        m,
        "mcp-store-install-cancel",
        "mcp-store-install-confirm",
        "storeInstall",
        |page, cx| page.confirm_install(cx),
    ))
    .into_element()
}
