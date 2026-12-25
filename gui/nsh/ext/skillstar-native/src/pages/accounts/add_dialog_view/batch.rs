//! 「从其它工具导入」页签（Kit 的 `add_dialog_view/batch.rs`）：说明面板 + CLIProxyAPI
//! 与 sub2api 各一块（输入 +「选择…」+ 扫描 / 读取 + 清单勾选）+ 底部主色导入按钮。
//! 动作在 [`super::super::actions::batch_import`]。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::super::add_flow::{BatchImportState, PoolPick};
use super::super::types::{AccountView, CredentialKind, PoolCandidate, PoolScan, PoolSource};
use super::super::view::{AccountsPage, PageCx};
use crate::i18n::{t, tf};
use crate::theme::Token;

use super::{
    ButtonState, accent_button, add_input, description, field_hint, field_label, panel, row,
    secondary, stack,
};

/// 一个池子的清单最多露出的高度：再多在清单里滚，不把导入按钮顶出视野。
const LIST_MAX_HEIGHT: f32 = 168.0;

/// 一个池子在页签上的固定部分：文案、测试 id、「选择…」挑的是目录还是文件。
struct PoolSpec {
    source: PoolSource,
    title: &'static str,
    hint: &'static str,
    input_id: &'static str,
    editor_id: &'static str,
    placeholder: &'static str,
    /// 输入框既收路径也收整份 JSON（sub2api）：给三行高。
    multiline: bool,
    browse_id: &'static str,
    action_id: &'static str,
    action_label: &'static str,
    /// 「选择…」挑的是目录（CLIProxyAPI 的 auth-dir）还是文件（sub2api 的导出）。
    directory: bool,
}

/// 页签主体：说明面板、两个池、刷新提示、导入按钮。
pub(super) fn batch_body(page: &AccountsPage, cx: &PageCx, theme: crate::theme::ThemeMode) -> AnyElement {
    stack(12.0)
        .child(panel(
            page,
            theme,
            t(page.locale, "accountsPage.tabBatch").to_owned(),
            t(page.locale, "accountsPage.batchEntryHint").to_owned(),
        ))
        .child(pool_block(page, cx, PoolSource::CliProxyApi, theme))
        .child(pool_block(page, cx, PoolSource::Sub2Api, theme))
        .child(field_hint(page, theme, t(page.locale, "accountsPage.batchRefreshNote")))
        .child(import_button(page, cx, theme))
        .into_element()
}

fn pool_spec(page: &AccountsPage, source: PoolSource) -> PoolSpec {
    match source {
        PoolSource::CliProxyApi => PoolSpec {
            source,
            title: "CLIProxyAPI",
            hint: t(page.locale, "accountsPage.poolCliProxyApiHint"),
            input_id: "acct-pool-dir-input",
            editor_id: "pool-dir-editor",
            placeholder: BatchImportState::DEFAULT_CLI_PROXY_API_INPUT,
            multiline: false,
            browse_id: "acct-pool-dir-browse",
            action_id: "acct-pool-scan",
            action_label: t(page.locale, "accountsPage.poolScan"),
            directory: true,
        },
        PoolSource::Sub2Api => PoolSpec {
            source,
            title: "sub2api",
            hint: t(page.locale, "accountsPage.poolSub2ApiHint"),
            input_id: "acct-pool-export-input",
            editor_id: "pool-export-editor",
            placeholder: t(page.locale, "accountsPage.poolSub2ApiPlaceholder"),
            multiline: true,
            browse_id: "acct-pool-export-browse",
            action_id: "acct-pool-read",
            action_label: t(page.locale, "accountsPage.poolRead"),
            directory: false,
        },
    }
}

fn pool_block(
    page: &AccountsPage,
    cx: &PageCx,
    source: PoolSource,
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let spec = pool_spec(page, source);
    // 扫描或导入进行时整页只读：清单换了一半，句柄就对不上。
    let locked = page.add.busy.is_some();
    let scanning = page.add.batch.scanning == Some(source);
    let input = page.add.batch.pool(source).input.clone();
    let mut block = stack(6.0)
        .test_id(format!("acct-pool-block-{}", source.as_str()).as_str())
        .child(field_label(page, theme, spec.title))
        .child(description(page, theme, spec.hint.to_owned()))
        .child(
            row(6.0)
                .child(
                    add_input(theme, spec.input_id)
                        .flex_1()
                        .min_w(px(0.0))
                        .when(spec.multiline, |el| el.h(px(64.0)).py(px(6.0)))
                        .child({
                            let editor = crate::chrome::field::field(
                                cx,
                                spec.editor_id,
                                &input,
                                spec.placeholder,
                                move |page, text, _| {
                                    page.add.batch.set_input(source, text)
                                },
                            );
                            let editor = editor.compact_code().center_placeholder();
                            let editor = if spec.multiline {
                                editor.multiline(52.0)
                            } else {
                                editor
                            };
                            editor.disabled(locked)
                        }),
                )
                .child(
                    secondary(theme, spec.browse_id, Some(if spec.directory { "folderOpen" } else { "fileText" }), t(page.locale, "accountsPage.poolBrowse"))
                        .when(locked, |s| s.opacity(0.55))
                        .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                            page.browse_pool(source, spec.directory, cx)
                        })),
                )
                .child(pool_action_button(page, cx, &spec, scanning, locked, theme)),
        );
    let pool = page.add.batch.pool(source);
    match (&pool.scan, &pool.error) {
        (Some(scan), _) => {
            block = block
                .child(pool_summary(page, source, scan, theme))
                .child(pool_rows(page, cx, source, scan, locked, theme));
        }
        (None, Some(error)) => block = block.child(pool_error(source, error, theme)),
        (None, None) => {}
    }
    block.into_element()
}

/// 扫描 / 读取按钮（Kit 的 `pool_action_button`）：次级钮的形状，忙时转圈。
fn pool_action_button(
    _page: &AccountsPage,
    cx: &PageCx,
    spec: &PoolSpec,
    scanning: bool,
    locked: bool,
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let source = spec.source;
    let mut button = row(6.0)
        .test_id(spec.action_id)
        .justify_center()
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Panel.color(theme))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM);
    if locked {
        button = button.opacity(0.6);
    } else {
        button = button
            .cursor_pointer()
            .hover(move |s| {
                s.bg(Token::PanelHover.color(theme))
                    .border_color(Token::Edge.color(theme))
            })
            .on_press(cx.listener(move |page, cx, _: &PressEvent| page.run_pool_scan(source, cx)));
    }
    button
        .child(if scanning {
            crate::icons::spin(
                format!("{}-spin", spec.action_id),
                "loader",
                13.0,
                Token::FgMuted.color(theme),
            )
        } else {
            crate::icons::icon("scan", 13.0, Token::FgMuted.color(theme))
        })
        .child(text(spec.action_label))
        .into_element()
}

/// 「找到 N 个账号，还有 M 个带不进来」。
fn pool_summary(
    page: &AccountsPage,
    source: PoolSource,
    scan: &PoolScan,
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let count = scan.candidates.len().to_string();
    let mut summary = tf(page.locale, "accountsPage.poolFound", &[("count", &count)]);
    if scan.candidates.is_empty() {
        summary = t(page.locale, "accountsPage.poolEmpty").to_owned();
    }
    if !scan.skipped.is_empty() {
        let skipped = scan.skipped.len().to_string();
        summary.push_str(&tf(
            page.locale,
            "accountsPage.poolSkippedSuffix",
            &[("count", &skipped)],
        ));
    }
    view()
        .test_id(format!("acct-pool-summary-{}", source.as_str()).as_str())
        .label(summary.clone())
        .text_size(px(10.0))
        .line_height(px(13.0))
        .text_color(Token::FgFaint.color(theme))
        .child(text(summary))
        .into_element()
}

fn pool_rows(
    page: &AccountsPage,
    cx: &PageCx,
    source: PoolSource,
    scan: &PoolScan,
    locked: bool,
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let mut list = stack(2.0)
        .test_id(format!("acct-pool-list-{}", source.as_str()).as_str())
        .max_h(px(LIST_MAX_HEIGHT))
        .min_h(px(0.0));
    for (index, candidate) in scan.candidates.iter().enumerate() {
        list = list.child(pool_row(page, cx, source, index, candidate, locked, theme));
    }
    list.into_element()
}

/// 清单的一行：复选框 → 客户端品牌图标 → 邮箱/账号名 → 档位徽标 → 「已导入」。整行可点。
fn pool_row(
    page: &AccountsPage,
    cx: &PageCx,
    source: PoolSource,
    index: usize,
    candidate: &PoolCandidate,
    locked: bool,
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let pick = PoolPick {
        source,
        key: candidate.key.clone(),
    };
    let checked = page.add.batch.is_checked(&pick);
    let name = pool_row_name(page, candidate);
    let badge_of = AccountView {
        agent: candidate.agent.clone(),
        plan: candidate.plan.clone(),
        ..Default::default()
    };
    let mut row = row(8.0)
        .test_id(format!("acct-pool-row-{}-{index}", source.as_str()).as_str())
        .h(px(30.0))
        .px(px(8.0))
        .rounded(px(8.0))
        .when(locked, |s| s.opacity(0.6));
    if !locked {
        row = row
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(theme)))
            .on_press(cx.listener(move |page, _cx, _: &PressEvent| {
                page.add.batch.toggle(pick.clone(), !checked);
            }));
    }
    row = row
        .child(crate::icons::icon(
            if checked { "squareCheck" } else { "square" },
            14.0,
            if checked {
                Token::Accent.color(theme)
            } else {
                Token::FgFaint.color(theme)
            },
        ))
        .child(
            view()
                .flex_shrink_0()
                .child(crate::agent_icons::agent_icon_image(
                    &candidate.agent,
                    theme.is_light(),
                    14.0,
                    false,
                )),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(11.0))
                .line_height(px(15.0))
                .child(text(name.clone()).truncate()),
        )
        .children(super::super::plan_badge::badge(
            &badge_of,
            theme,
            true,
            false,
            format!("acct-pool-plan-{}-{index}", source.as_str()),
        ));
    row = row
        // API key 那一行没有邮箱可显示：写明种类，免得和登录混了。
        .when(candidate.credential_kind == CredentialKind::ApiKey, |s| {
            s.child(pool_tag(
                format!("acct-pool-kind-{}-{index}", source.as_str()),
                t(page.locale, "accountsPage.poolApiKey"),
                theme,
            ))
        })
        .when(candidate.already_imported, |s| {
            s.child(pool_tag(
                format!("acct-pool-imported-{}-{index}", source.as_str()),
                t(page.locale, "accountsPage.poolAlreadyImported"),
                theme,
            ))
        });
    row.label(name).into_element()
}

/// 行尾的小圆标：「已导入」「API key」。
fn pool_tag(id: String, label: &'static str, theme: crate::theme::ThemeMode) -> AnyElement {
    view()
        .test_id(id.as_str())
        .label(label)
        .flex_shrink_0()
        .flex()
        .items_center()
        .h(px(17.0))
        .px(px(5.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme))
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::FgMuted.color(theme))
        .child(text(label))
        .into_element()
}

/// 行上的名字：邮箱/账号名，没有就客户端的显示名，再没有就它的 id。
fn pool_row_name(page: &AccountsPage, candidate: &PoolCandidate) -> String {
    let typed = candidate.label.trim();
    if !typed.is_empty() {
        return typed.to_string();
    }
    page.state
        .agents
        .iter()
        .find(|row| row.id == candidate.agent)
        .map(|row| row.display_name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| candidate.agent.clone())
}

fn pool_error(
    source: PoolSource,
    error: &str,
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    row(8.0)
        .test_id(format!("acct-pool-error-{}", source.as_str()).as_str())
        .label(error.to_owned())
        .px(px(10.0))
        .py(px(8.0))
        .line_height(px(14.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::DangerBorder.color(theme))
        .bg(Token::DangerBg.color(theme))
        .text_size(px(11.0))
        .text_color(Token::DangerFg.color(theme))
        .child(crate::icons::icon("alertTriangle", 14.0, Token::Danger.color(theme)))
        .child(view().flex_1().min_w(px(0.0)).child(text(error.to_owned())))
        .into_element()
}

/// 导入按钮：「导入选中的账号 / 导入选中的 N 个 / 导入中 d/t」（Kit 的
/// `batch_import_button`，走主色动作的三态）。
fn import_button(page: &AccountsPage, cx: &PageCx, theme: crate::theme::ThemeMode) -> AnyElement {
    let busy = page.add.busy;
    let batch = &page.add.batch;
    let importing = busy == Some(super::super::add_flow::AddBusy::Batch);
    let total = batch.done + batch.remaining();
    let selected = batch.selected_count();
    let label = if importing {
        tf(
            page.locale,
            "accountsPage.poolImporting",
            &[
                ("done", &batch.done.to_string()),
                ("total", &total.to_string()),
            ],
        )
    } else if selected == 0 {
        t(page.locale, "accountsPage.poolImportNone").to_owned()
    } else {
        tf(
            page.locale,
            "accountsPage.poolImportSelected",
            &[("count", &selected.to_string())],
        )
    };
    let state = if importing {
        ButtonState::Busy
    } else if busy.is_none() && selected > 0 {
        ButtonState::Ready
    } else {
        ButtonState::Disabled
    };
    accent_button(page, cx, theme, "acct-pool-import", "download", label, state, |page, cx| {
        page.run_batch_import(cx)
    })
}
