//! 添加账号弹窗（Kit 的 `add_dialog_view.rs` + `add_dialog_view/{batch,waiting}.rs`）：
//! 头部（标题 + agent 徽标 + 关闭钮）、分段页签、每步一张「入口面板」，主色动作忙时
//! 在按钮里转圈（`acct-add-busy`）；登录生命周期归 [`super::add_flow`]。
//!
//! 和 Kit 的差别：弹窗壳走 nsh 的 [`modal_fit`] + [`modal_scroll_card`]（Kit 是
//! `w 488 · p 18 · rounded 16` 的自绘图层）；标题的两端省略没有（不需要）。

mod oauth;
pub(super) mod batch;

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::add_flow::{AddBusy, AddStep, supports_api_key_for, supports_oauth_for};
use super::view::{AccountsPage, PageCx};
use crate::chrome::field::field;
use crate::chrome::{modal, modal_fit, modal_scroll_card};
use crate::i18n::{Locale, t, tf};
use crate::theme::Token;

/// 主色按钮的三个状态：可点、灰着、忙（转圈）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonState {
    Ready,
    Disabled,
    Busy,
}

fn stack(gap: f32) -> View {
    view().flex().flex_col().gap(px(gap)).flex_shrink_0()
}
fn row(gap: f32) -> View {
    view().flex().items_center().gap(px(gap)).flex_shrink_0()
}

/// 中英文案对（Kit 的 `pair`：只有 API key 分支的几句不在词表里）。
fn pair(page: &AccountsPage, zh: &'static str, en: &'static str) -> &'static str {
    match page.locale {
        Locale::ZhCn => zh,
        Locale::En => en,
    }
}

fn agent_label(page: &AccountsPage) -> String {
    page.add_agent()
        .map(|row| row.display_name.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| page.add.agent.clone().filter(|s| !s.is_empty()))
        .unwrap_or_default()
}

fn description(_page: &AccountsPage, theme: crate::theme::ThemeMode, copy: String) -> View {
    view()
        .text_size(px(11.0))
        .line_height(px(18.0))
        .text_color(Token::FgMuted.color(theme))
        .child(text(copy))
}

fn field_label(page: &AccountsPage, theme: crate::theme::ThemeMode, label: &str) -> View {
    // 中文标签沿用 11 pt 字框，包含拉丁字母时给升降部留出行距。
    let height = if label.bytes().any(|c| c.is_ascii_alphabetic()) {
        14.0
    } else {
        11.0
    };
    description(page, theme, label.to_owned())
        .line_height(px(height))
        .font_weight(FontWeight::MEDIUM)
}

fn field_hint(page: &AccountsPage, theme: crate::theme::ThemeMode, hint: &str) -> View {
    description(page, theme, hint.to_owned())
        .text_size(px(10.0))
        .line_height(px(13.0))
        .text_color(Token::FgFaint.color(theme))
}

fn panel(page: &AccountsPage, theme: crate::theme::ThemeMode, title: String, hint: String) -> View {
    stack(6.0)
        .p(px(12.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(Token::BorderSoft.color(theme))
        .bg(Token::Well.color(theme))
        .child(
            view()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(15.0))
                .child(text(title)),
        )
        .child(description(page, theme, hint))
}

/// 次级按钮（Kit 的 `secondary`）。
fn secondary(
    theme: crate::theme::ThemeMode,
    id: &str,
    glyph: Option<&str>,
    label: &str,
) -> View {
    let mut button = row(6.0)
        .test_id(id)
        .cursor_pointer()
        .justify_center()
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Panel.color(theme))
        .hover(move |s| {
            s.bg(Token::PanelHover.color(theme))
                .border_color(Token::Edge.color(theme))
        })
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM);
    if let Some(glyph) = glyph {
        button = button.child(crate::icons::icon(glyph, 13.0, Token::FgMuted.color(theme)));
    }
    button.child(text(label.to_owned()))
}

/// 输入框的容器（Kit 的 `add_input`）。
fn add_input(theme: crate::theme::ThemeMode, id: &'static str) -> View {
    row(0.0)
        .test_id(id)
        .w_full()
        .h(px(34.0))
        .px(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Input.color(theme))
        .text_size(px(11.0))
}

/// 添加弹窗里那一个主色动作。忙时图标换成转圈（`acct-add-busy`）。
/// `theme` 与动作闭包同源；拆开反而丢上下文。
#[allow(clippy::too_many_arguments, reason = "按钮八件套（id、字形、文案、三态、动作、主题）同源；拆开反而丢上下文")]
fn accent_button(
    _page: &AccountsPage,
    cx: &PageCx,
    theme: crate::theme::ThemeMode,
    id: &'static str,
    glyph: &str,
    label: String,
    state: ButtonState,
    on_click: impl Fn(&mut AccountsPage, &PageCx) + 'static,
) -> AnyElement {
    let fg = Token::OnAccent.color(theme);
    let enabled = state != ButtonState::Disabled;
    let mut button = row(8.0)
        .test_id(id)
        .label(label.clone())
        .justify_center()
        .h(px(36.0))
        .px(px(14.0))
        .rounded(px(10.0))
        .bg(Token::Accent.color(theme))
        .text_color(fg)
        .text_size(px(12.0))
        .font_weight(FontWeight::SEMIBOLD);
    if !enabled {
        button = button.opacity(0.55);
    } else {
        button = button
            .cursor_pointer()
            .hover(move |s| s.bg(Token::AccentHover.color(theme)))
            .on_press(cx.listener(move |page, cx, _: &PressEvent| on_click(page, cx)));
    }
    button
        .child(if state == ButtonState::Busy {
            view()
                .test_id("acct-add-busy")
                .child(crate::icons::spin(format!("{id}-spin"), "loader", 14.0, fg))
        } else {
            view().child(crate::icons::icon(glyph, 14.0, fg))
        })
        .child(text(label))
        .into_element()
}

/// 页面自己的主动作（Kit 的 `primary`）：按忙碌相位与支持面给三态。
fn primary(
    page: &AccountsPage,
    cx: &PageCx,
    theme: crate::theme::ThemeMode,
    id: &'static str,
    glyph: &str,
    label: &'static str,
    action: AddBusy,
) -> AnyElement {
    let enabled = page.add.busy.is_none()
        && (action != AddBusy::Start || supports_oauth_for(page.add_agent()));
    let state = if page.add.busy == Some(action) {
        ButtonState::Busy
    } else if enabled {
        ButtonState::Ready
    } else {
        ButtonState::Disabled
    };
    accent_button(page, cx, theme, id, glyph, label.to_owned(), state, move |page, cx| {
        match action {
            AddBusy::Start => page.run_start_login(cx),
            AddBusy::Import => page.run_add_from_local(cx),
            AddBusy::Token => page.run_add_from_token(cx),
            AddBusy::Finish | AddBusy::Callback | AddBusy::Scan | AddBusy::Batch => {}
        }
    })
}

/// 抬头胶囊上的客户端：第四个页签跨客户端，写「全部客户端」。
fn header_label(page: &AccountsPage) -> String {
    if page.add.step == AddStep::Batch {
        t(page.locale, "accountsPage.allAgents").to_owned()
    } else {
        agent_label(page)
    }
}

fn add_header(page: &AccountsPage, cx: &PageCx, theme: crate::theme::ThemeMode) -> View {
    let batch = page.add.step == AddStep::Batch;
    let agent = page.add.agent.as_deref().unwrap_or_default();
    row(8.0)
        .child(
            view()
                .test_id("acct-add-title")
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(t(page.locale, "accountsPage.addAccount"))),
        )
        .child(
            row(5.0)
                .test_id("acct-add-agent-chip")
                .label(header_label(page))
                .h(px(22.0))
                .px(px(8.0))
                .rounded(px(999.0))
                .border_1()
                .border_color(Token::Border.color(theme))
                .bg(Token::Well.color(theme))
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::FgMuted.color(theme))
                .child(
                    view()
                        .test_id("acct-add-agent-icon")
                        .child(if batch {
                            // 跨客户端的页签：叠层图标，不挂某一家的品牌。
                            crate::icons::icon("layers", 14.0, Token::AccentFg.color(theme))
                        } else {
                            view()
                                .child(crate::agent_icons::agent_icon_image(
                                    agent, theme.is_light(), 14.0, false,
                                ))
                                .into_element()
                        }),
                )
                .child(text(header_label(page))),
        )
        .child(view().flex_1())
        .child(
            row(0.0)
                .test_id("acct-add-close")
                .label(t(page.locale, "common.close"))
                .justify_center()
                .size(px(28.0))
                .rounded_full()
                .cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(theme)))
                .on_press(cx.listener(|page, cx, _: &PressEvent| page.close_add_dialog(cx)))
                .child(crate::icons::icon("x", 14.0, Token::FgMuted.color(theme))),
        )
}

fn segment_bar(theme: crate::theme::ThemeMode) -> View {
    row(4.0)
        .p(px(3.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme))
}

fn segment(theme: crate::theme::ThemeMode, selected: bool) -> View {
    let mut cell = row(6.0)
        .flex_1()
        .min_w(px(0.0))
        .h(px(30.0))
        .justify_center()
        .rounded(px(8.0))
        .cursor_pointer()
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM);
    if selected {
        cell = cell
            .font_weight(FontWeight::SEMIBOLD)
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Card.color(theme));
    } else {
        cell = cell
            .text_color(Token::FgMuted.color(theme))
            .hover(move |s| s.bg(Token::PanelHover.color(theme)));
    }
    cell
}

fn token_tab_label(page: &AccountsPage) -> &'static str {
    if supports_api_key_for(page.add_agent()) {
        "API key / JSON"
    } else {
        t(page.locale, "accountsPage.tabToken")
    }
}

fn add_tabs(page: &AccountsPage, cx: &PageCx, theme: crate::theme::ThemeMode) -> View {
    let mut bar = segment_bar(theme);
    for (step, id, glyph, label) in [
        (
            AddStep::OAuth,
            "acct-tab-oauth",
            "globe",
            t(page.locale, "accountsPage.tabOauth").to_owned(),
        ),
        (
            AddStep::Token,
            "acct-add-token",
            "fileText",
            token_tab_label(page).to_owned(),
        ),
        (
            AddStep::Local,
            "acct-tab-local",
            "laptop",
            t(page.locale, "accountsPage.tabLocal").to_owned(),
        ),
        (
            AddStep::Batch,
            "acct-tab-batch",
            "layers",
            t(page.locale, "accountsPage.tabBatch").to_owned(),
        ),
    ] {
        let active = page.add.step == step;
        bar = bar.child(
            segment(theme, active)
                .test_id(id)
                .child(crate::icons::icon(
                    glyph,
                    13.0,
                    if active {
                        Token::Accent
                    } else {
                        Token::FgMuted
                    }
                    .color(theme),
                ))
                .child(text(label))
                .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                    page.select_add_step(step, cx)
                })),
        );
    }
    bar
}

fn token_body(page: &AccountsPage, cx: &PageCx, theme: crate::theme::ThemeMode) -> AnyElement {
    let locale = page.locale;
    let (heading, entry_hint, label, placeholder, hint) = if supports_api_key_for(page.add_agent())
    {
        (
            pair(page, "导入 API key", "Import an API key").to_owned(),
            pair(
                page,
                "粘贴在 OpenCode Console（opencode.ai/console）创建的 API key，或官方客户端凭据的 JSON",
                "Paste an API key from the OpenCode Console (opencode.ai/console) or the official client's credential JSON.",
            )
            .to_owned(),
            "API key".to_owned(),
            pair(page, "API key / 凭据 JSON", "API key / JSON").to_owned(),
            pair(
                page,
                "密钥核验后保存在本机账号库。",
                "After verification, the key is stored in the local account vault.",
            )
            .to_owned(),
        )
    } else {
        (
            t(locale, "accountsPage.tokenEntry").to_owned(),
            t(locale, "accountsPage.tokenEntryHint").to_owned(),
            t(locale, "accountsPage.tokenLabel").to_owned(),
            t(locale, "accountsPage.tokenPlaceholder").to_owned(),
            t(locale, "accountsPage.tokenHint").to_owned(),
        )
    };
    stack(12.0)
        .child(panel(page, theme, heading, entry_hint).gap(px(4.0)))
        .child(
            stack(6.0)
                .child(field_label(page, theme, &label))
                .child(
                    add_input(theme, "acct-add-token-input")
                        .h(px(36.0))
                        .child(
                            field(
                                cx,
                                "token-editor",
                                &page.add.token,
                                placeholder.as_str(),
                                |page, text, _| page.add.token = text,
                            )
                            .compact_code()
                            .center_placeholder()
                            .secret()
                            .on_submit(AccountsPage::run_add_from_token),
                        ),
                )
                .child(field_hint(page, theme, &hint)),
        )
        .child(primary(
            page,
            cx,
            theme,
            "acct-add-token-submit",
            "fileText",
            t(locale, "common.import"),
            AddBusy::Token,
        ))
        .into_element()
}

fn local_body(page: &AccountsPage, cx: &PageCx, theme: crate::theme::ThemeMode) -> AnyElement {
    let source = page
        .add_agent()
        .and_then(|row| row.local_source.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let title = t(page.locale, "accountsPage.localEntry");
    let mut entry = panel(
        page,
        theme,
        title.to_owned(),
        t(page.locale, "accountsPage.localEntryHint").to_owned(),
    );
    if let Some(source) = source {
        entry = entry.child(
            description(
                page,
                theme,
                tf(page.locale, "accountsPage.localSourcePath", &[("source", source)]),
            )
            .text_size(px(10.0))
            .line_height(px(16.0))
            .text_color(Token::FgFaint.color(theme))
            .test_id("acct-local-source"),
        );
    }
    stack(12.0)
        .child(entry)
        .child(primary(page, cx, theme, "acct-add-local", "laptop", title, AddBusy::Import))
        .into_element()
}

fn oauth_body(page: &AccountsPage, cx: &PageCx, theme: crate::theme::ThemeMode) -> AnyElement {
    if let Some(login) = page.add.login.as_ref() {
        return oauth::waiting_body(page, cx, theme, login);
    }
    let locale = page.locale;
    let mut content = stack(12.0).child(panel(
        page,
        theme,
        t(locale, "accountsPage.oauthEntry").to_owned(),
        t(locale, "accountsPage.oauthEntryHint").to_owned(),
    ));
    if !supports_oauth_for(page.add_agent()) {
        content = content.child(
            stack(8.0)
                .test_id("acct-no-oauth")
                .p(px(10.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::WarnBorder.color(theme))
                .bg(Token::WarnBg.color(theme))
                .text_size(px(11.0))
                .line_height(px(17.0))
                .child(text(tf(
                    locale,
                    "accountsPage.noOauthHint",
                    &[("agent", agent_label(page).as_str())],
                )))
                .child(
                    row(8.0)
                        .child(
                            secondary(theme, "acct-use-local", None, t(locale, "accountsPage.tabLocal"))
                                .on_press(cx.listener(|page, cx, _: &PressEvent| {
                                    page.select_add_step(AddStep::Local, cx)
                                })),
                        )
                        .child(
                            secondary(theme, "acct-use-token", None, t(locale, "accountsPage.tabToken"))
                                .on_press(cx.listener(|page, cx, _: &PressEvent| {
                                    page.select_add_step(AddStep::Token, cx)
                                })),
                        ),
                ),
        );
    } else if let Some(modes) = page.add_agent().and_then(|row| row.oauth_modes.as_deref())
        && let Some(active) = modes
            .iter()
            .find(|mode| mode.id == page.add.oauth_mode)
            .or_else(|| modes.first())
    {
        let editable = page.add.busy.is_none();
        let mut controls = stack(10.0);
        let mut bar = segment_bar(theme).test_id("acct-oauth-modes");
        for option in modes {
            let id = option.id.clone();
            bar = bar.child(
                segment(theme, active.id == id)
                    .h(px(28.0))
                    .rounded(px(7.0))
                    .when(active.id == id, |el| {
                        el.bg(Token::Panel.color(theme))
                            .border_color(Token::Edge.color(theme))
                    })
                    .when(!editable, |el| el.opacity(0.65))
                    .test_id(format!("acct-oauth-mode-{id}").as_str())
                    .child(text(option.label.clone()))
                    .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                        if page.add.busy.is_none() {
                            page.add.oauth_mode = id.clone();
                            page.add.error = None;
                            cx.notify();
                        }
                    })),
            );
        }
        controls = controls.child(
            stack(6.0)
                .child(field_label(page, theme, pair(page, "登录方式", "Login Method")))
                .child(bar),
        );
        let has = |name: &str| {
            active
                .fields
                .as_deref()
                .is_some_and(|fields| fields.iter().any(|f| f == name))
        };
        if has("idcRegion") {
            controls = controls.child(
                stack(5.0)
                    .child(field_label(page, theme, "AWS Region"))
                    .child(
                        add_input(theme, "acct-idc-region").child(
                            field(
                                cx,
                                "idc_region-editor",
                                &page.add.idc_region,
                                "us-east-1",
                                |page, text, _| page.add.idc_region = text,
                            )
                            .compact_code()
                            .center_placeholder(),
                        ),
                    ),
            );
        }
        if has("idcStartUrl") {
            controls = controls.child(
                stack(5.0)
                    .child(field_label(
                        page,
                        theme,
                        pair(page, "Start URL（可选）", "Start URL (Optional)"),
                    ))
                    .child(
                        add_input(theme, "acct-idc-start-url").child(
                            field(
                                cx,
                                "idc_start_url-editor",
                                &page.add.idc_start_url,
                                pair(
                                    page,
                                    "留空使用 AWS Builder ID 默认地址",
                                    "Leave blank for AWS Builder ID default",
                                ),
                                |page, text, _| page.add.idc_start_url = text,
                            )
                            .compact_code()
                            .center_placeholder(),
                        ),
                    )
                    .child(field_hint(
                        page,
                        theme,
                        pair(
                            page,
                            "企业 IAM Identity Center 填写 https://*.awsapps.com/start",
                            "For enterprise IAM Identity Center, enter https://*.awsapps.com/start",
                        ),
                    )),
            );
        }
        content = content.child(controls);
    }
    content
        .child(primary(
            page,
            cx,
            theme,
            "acct-add-oauth",
            "globe",
            t(locale, "accountsPage.startOauthBtn"),
            AddBusy::Start,
        ))
        .into_element()
}

pub(super) fn add_dialog(page: &AccountsPage, cx: &PageCx) -> AnyElement {
    let theme = crate::theme::mode().get();
    // 错误提示会来去（提交时清掉、回包失败再出现）：占自己的区域，不参与这一列里无键兄弟
    // 的对位（[`Cx::transient`]）。直接做兄弟的话它一出现，下面的步骤面板连同里面的输入框
    // 就被顶到别的节点上整块重来，正在输入的框丢了焦点和输入法合成。
    let mut body = stack(14.0)
        .child(add_header(page, cx, theme))
        .child(add_tabs(page, cx, theme))
        .child(cx.transient(move |page, _cx| oauth::error_body(page, page.locale, theme)))
        .child(match page.add.step {
            AddStep::OAuth => oauth_body(page, cx, theme),
            AddStep::Token => token_body(page, cx, theme),
            AddStep::Local => local_body(page, cx, theme),
            AddStep::Batch => batch::batch_body(page, cx, theme),
        });
    body = body.text_color(Token::Fg.color(theme));
    let sheet = modal_fit(modal_scroll_card(theme).test_id("acct-add-card"))
        .w(px(488.0))
        .p(px(18.0))
        .child(body);
    let close = cx.clone();
    modal(sheet, move || {
        close.with(|page, cx| page.close_add_dialog(cx));
    })
}

