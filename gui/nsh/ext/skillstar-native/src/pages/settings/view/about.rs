//! 关于页的版本卡与升级卡，以及整页的骨架；「环境与工具链诊断」在
//! `about_environment.rs`。

use nsh_core::prelude::*;

use crate::pages::settings::about_state::{self, RELEASES_PAGE_URL, ReleaseOutcome, UpdateState};
use crate::pages::settings::parts::StatusTone;
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::storage_state::fmt_bytes;
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::{ThemeMode, Token};

use super::actions;

pub(super) fn row(gap: f32) -> nsh_core::element::View {
    view().flex().items_center().gap(px(gap)).flex_shrink_0()
}
pub(super) fn column(gap: f32) -> nsh_core::element::View {
    view()
        .flex()
        .flex_col()
        .min_w(px(0.0))
        .gap(px(gap))
        .flex_shrink_0()
}
pub(super) fn muted(mode: ThemeMode) -> nsh_core::element::View {
    view()
        .text_size(px(11.0))
        .line_height(px(14.0))
        .text_color(Token::FgMuted.color(mode))
}
/// 落地的回话（must_use）：写没写进去不管，等它落是为了把回话收走。
pub(super) fn drop_answer<A: Future<Output = T> + 'static, T>(answer: A, cx: &PageCx) {
    cx.spawn_with(|_cx| async move {
        answer.await;
    });
}

fn mode() -> ThemeMode {
    crate::theme::mode().get()
}

thread_local! {
    /// 品牌标编好的 `data:` URI：和侧栏同一张 PNG（侧栏也编了一份；这里编
    /// 自己的，同一个文件编两次的成本可以忽略）。
    static BRAND: std::rc::Rc<std::cell::RefCell<Option<SharedString>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));
}

fn brand_image() -> AnyElement {
    BRAND.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(
                crate::embedded_image::raster_uri(include_bytes!(
                    "../../../../../../assets/brand/skillstar.png"
                ))
                .unwrap_or_default(),
            );
        }
        image(slot.clone().unwrap_or_default())
            .size(px(38.0))
            .flex_shrink_0()
            .into_element()
    })
}

fn about_button(
    page: &SettingsPage,
    id: &'static str,
    key: &str,
    accent: bool,
) -> nsh_core::element::View {
    let m = mode();
    let mut button = row(6.0)
        .test_id(id)
        .role(AccessibilityRole::Button)
        .label(st(page.locale, key).to_owned())
        .justify_center()
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(9.0))
        .border_1()
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(11.0))
        .cursor_pointer()
        .hover(move |el| el.bg(Token::PanelHover.color(m)))
        .child(text(st(page.locale, key)));
    if accent {
        button = button
            .border_color(Token::AccentSoftEdge.color(m))
            .text_color(Token::AccentFg.color(m))
            .bg(Token::AccentSoft.color(m));
    } else {
        button = button
            .border_color(Token::Border.color(m))
            .text_color(Token::Fg.color(m))
            .bg(Token::Card.color(m));
    }
    button
}

pub(super) fn external_button(
    page: &SettingsPage,
    cx: &PageCx,
    id: &'static str,
    key: &str,
    url: &str,
    accent: bool,
) -> AnyElement {
    let m = mode();
    let url = if id == "about-view-release" && !url.starts_with("https://") {
        RELEASES_PAGE_URL.to_owned()
    } else {
        url.to_owned()
    };
    let available = url.starts_with("https://");
    let glyph = if id == "about-download" {
        "download"
    } else {
        "externalLink"
    };
    let mut button = about_button(page, id, key, accent)
        .child(crate::icons::icon(
            glyph,
            13.0,
            if accent { Token::AccentFg } else { Token::FgMuted }.color(m),
        ))
        .child(text(st(page.locale, key)));
    if available {
        button = button.on_press(cx.listener(move |_page, cx, _event: &PressEvent| {
            drop_answer(open_url(url.clone()), cx);
        }));
    } else {
        button = button.opacity(0.5);
    }
    button
        .accessibility_state(AccessibilityState {
            disabled: !available,
            ..AccessibilityState::default()
        })
        .into_element()
}

/// 纯图标按钮里图标的大小（pt）。
const ICON_GLYPH: f32 = 14.0;

/// 关于页的纯图标按钮（看发布页、打开数据目录）。裸 `view()` 竖着排子元素，
/// `justify_center()` 管的只是上下：定尺寸的按钮要写齐 `.flex().items_center()`，
/// 图标才落在正中。
pub(super) fn about_icon_button(
    id: &'static str,
    name: &str,
    label: String,
) -> nsh_core::element::View {
    let m = mode();
    crate::toolbar::keyboard_target(view().test_id(id), m)
        .role(AccessibilityRole::Button)
        .label(label.clone())
        .size(px(30.0))
        .rounded(px(9.0))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Well.color(m))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::PanelHover.color(m)))
        .tooltip(crate::chrome::tip(label))
        .child(
            // 图标自己的框，测试按它量居不居中。尺寸写死：按钮要是竖向列，auto 宽的层
            // 会被拉满、跟着居中，里面的图标却还在左边。
            view()
                .test_id(&format!("{id}-glyph"))
                .size(px(ICON_GLYPH))
                .child(crate::icons::icon(name, ICON_GLYPH, Token::FgMuted.color(m))),
        )
}

fn brand(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let mark = row(0.0)
        .size(px(48.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .justify_center()
        .bg(Token::Well.color(m))
        .child(brand_image());
    let version = page.state.about.version.clone();
    let tag = if version.is_empty() {
        super::super::bridge::product_version()
    } else {
        version
    };
    let raw = tag.clone();
    let badge = crate::toolbar::focus_ring(
        row(0.0)
            .test_id("copy-version")
            .role(AccessibilityRole::Button)
            .label(format!("v{tag}"))
            .rounded(px(7.0))
            .tooltip(crate::chrome::tip(st(page.locale, "common.copy"))),
        m,
    )
        .on_press(cx.listener(move |_page, cx, _event: &PressEvent| {
            drop_answer(set_clipboard_text(raw.clone()), cx);
        }))
        .child(
            controls::status_pill(m, StatusTone::Accent, format!("v{tag}"), None, true)
                .test_id("about-env")
                .label(format!("v{tag}"))
                .text_color(Token::AccentFg.color(m)),
        );
    row(14.0)
        .child(mark)
        .child(
            column(3.0)
                .child(
                    row(8.0)
                        .child(
                            view()
                                .text_size(px(17.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(text("SkillStar")),
                        )
                        .child(badge),
                )
                .child(
                    muted(m)
                        .line_height(px(18.0))
                        .child(text(st(page.locale, "sidebar.tagline"))),
                ),
        )
        .into_element()
}

fn release_controls(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let (l, m) = (page.locale, mode());
    let outcome = page.state.about.release_check.as_ref().map(|r| &r.outcome);
    let chip = match outcome {
        Some(ReleaseOutcome::UpToDate) => {
            Some((StatusTone::Ok, "settings.upToDate", Some("check")))
        }
        Some(ReleaseOutcome::NoPublishedRelease) => {
            Some((StatusTone::Neutral, "settings.noPublishedRelease", None))
        }
        Some(ReleaseOutcome::Failed { .. }) => {
            Some((StatusTone::Danger, "settings.updateCheckFailed", None))
        }
        // 额度用完是等一会儿的事，到点会自己再查：不当失败报。
        Some(ReleaseOutcome::RateLimited { .. }) => {
            Some((StatusTone::Neutral, "settings.updateRateLimited", None))
        }
        _ => None,
    };
    let busy = page.state.about_checking;
    let mut controls_row = row(8.0).flex_wrap().justify_end();
    if let Some((tone, key, glyph)) = chip {
        controls_row = controls_row.child(
            controls::status_pill(m, tone, st(l, key), glyph, false)
                .test_id("about-checks")
                .label(st(l, key)),
        );
    }
    controls_row = controls_row.child(
        about_icon_button(
            "about-releases",
            "externalLink",
            st(l, "settings.updateViewRelease").to_string(),
        )
        .on_press(cx.listener(|_page, cx, _event: &PressEvent| {
            drop_answer(open_url(RELEASES_PAGE_URL), cx);
        })),
    );
    let mut check = about_button(page, "about-check-update", "settings.checkUpdate", false)
        .child(if busy {
            crate::icons::spin("about-check-spin".into(), "refresh", 13.0, Token::FgMuted.color(m))
        } else {
            crate::icons::icon("refresh", 13.0, Token::FgMuted.color(m))
        });
    if busy {
        check = check.opacity(0.6);
    } else {
        check = check.on_press(cx.listener(|page, cx, _event: &PressEvent| {
            actions::check_update(page, cx);
            cx.notify();
        }));
    }
    controls_row
        .child(
            check.accessibility_state(AccessibilityState {
                disabled: busy,
                ..AccessibilityState::default()
            }),
        )
        .into_element()
}

fn update_panel(page: &SettingsPage, outcome: &ReleaseOutcome, cx: &PageCx) -> Option<AnyElement> {
    let (l, m) = (page.locale, mode());
    let ReleaseOutcome::Available {
        tag,
        url,
        name,
        notes,
        published_at,
        asset_name,
        asset_url,
        ..
    } = outcome
    else {
        return None;
    };
    let mut metadata = Vec::new();
    if let Some(day) = published_at
        .trim()
        .get(..10)
        .filter(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok())
    {
        metadata.push(stf(l, "settings.updatePublished", &[("date", day)]));
    }
    if !asset_name.is_empty() {
        metadata.push(stf(l, "settings.updateAsset", &[("name", asset_name)]));
    }
    let has_asset = asset_url.starts_with("https://");
    // 能自己更新的那份 SkillStar：安装包在后台悄悄下载，卡片跟进度、
    // 下载完给「安装并重启」。不能的（裸可执行文件、Linux）照旧给链接。
    let in_app = has_asset && page.state.about.update_supported;
    let update = &page.state.about.update;
    let info = metadata.join(" · ");
    let mut panel = column(8.0)
        .test_id("about-upgrade")
        .px(px(18.0))
        .pt(px(4.0))
        .pb(px(16.0))
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .child(
            view()
                .text_size(px(13.0))
                .line_height(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(stf(l, "settings.updateAvailableTitle", &[("version", tag)]))),
        );
    if !name.is_empty() && name != tag {
        panel = panel.child(
            muted(m)
                .test_id("about-release-name")
                .label(name.clone())
                .text_size(px(12.0))
                .line_height(px(15.0))
                .child(text(name.clone())),
        );
    }
    if !notes.is_empty() {
        panel = panel.child(
            view()
                .test_id("about-release-notes")
                .text_size(px(12.0))
                .line_height(px(18.0))
                .number_of_lines(4)
                .overflow_hidden()
                .child(text(notes.clone())),
        );
    }
    if !info.is_empty() {
        panel = panel.child(
            muted(m)
                .test_id("about-published")
                .label(info.clone())
                .child(text(info)),
        );
    }
    if in_app
        && let Some(progress) = update_progress(page, update)
    {
        panel = panel.child(progress);
    }
    let mut actions_row = row(8.0).flex_wrap();
    if in_app
        && let Some(button) = update_actions(page, update, cx)
    {
        actions_row = actions_row.child(button);
    }
    if has_asset && !in_app {
        actions_row = actions_row.child(external_button(
            page,
            cx,
            "about-download",
            "settings.updateDownload",
            asset_url,
            true,
        ));
    }
    actions_row = actions_row.child(external_button(
        page,
        cx,
        "about-view-release",
        "settings.updateViewRelease",
        url,
        !has_asset,
    ));
    panel = panel.child(actions_row);
    if !has_asset {
        panel = panel.child(
            muted(m)
                .test_id("about-no-asset")
                .line_height(px(16.0))
                .child(text(st(l, "settings.updateNoAsset"))),
        );
    }
    Some(panel.into_element())
}

/// 升级卡上跟随后台下载的那一行：进度条，或者已就绪 / 失败的说明。
fn update_progress(page: &SettingsPage, update: &UpdateState) -> Option<AnyElement> {
    let (l, m) = (page.locale, mode());
    match update {
        UpdateState::Idle => None,
        UpdateState::Downloading { received, total, .. } => {
            let (received, total) = (*received, *total);
            let fraction = total
                .filter(|total| *total > 0)
                .map(|total| (received as f32 / total as f32).clamp(0.0, 1.0));
            let percent = fraction.map(|fraction| (fraction * 100.0).floor() as u32);
            let caption = match percent {
                Some(percent) => stf(
                    l,
                    "settings.updateDownloading",
                    &[("percent", &percent.to_string())],
                ),
                None => st(l, "settings.updateDownloadingUnknown"),
            };
            let size = match total {
                Some(total) => stf(
                    l,
                    "settings.updateSize",
                    &[
                        ("received", &fmt_bytes(received as f64)),
                        ("total", &fmt_bytes(total as f64)),
                    ],
                ),
                None => fmt_bytes(received as f64),
            };
            let mut progress = column(6.0).test_id("about-update-progress").w_full();
            if let Some(fraction) = fraction {
                progress = progress.child(
                    view()
                        .w_full()
                        .h(px(4.0))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(Token::Well.color(m))
                        .child(
                            view()
                                .test_id("about-update-bar")
                                .h_full()
                                .w(relative(fraction))
                                .rounded_full()
                                .bg(Token::Accent.color(m)),
                        ),
                );
            }
            Some(progress
                .child(
                    row(6.0)
                        .justify_between()
                        .text_size(px(11.0))
                        .line_height(px(14.0))
                        .child(
                            muted(m)
                                .test_id("about-update-status")
                                .label(caption.clone())
                                .child(text(caption)),
                        )
                        .child(
                            muted(m)
                                .test_id("about-update-size")
                                .label(size.clone())
                                .child(text(size)),
                        ),
                )
                .into_element())
        }
        UpdateState::Ready { .. } => {
            let line = st(l, "settings.updateReady");
            Some(
                muted(m)
                    .test_id("about-update-ready")
                    .label(line.clone())
                    .child(text(line))
                    .into_element(),
            )
        }
        UpdateState::Failed { reason, .. } => {
            let line = stf(l, "settings.updateFailed", &[("reason", reason)]);
            Some(
                view()
                    .test_id("about-update-failed")
                    .label(line.clone())
                    .text_size(px(11.0))
                    .line_height(px(14.0))
                    .text_color(Token::Danger.color(m))
                    .number_of_lines(2)
                    .overflow_hidden()
                    .tooltip(crate::chrome::tip(reason.clone()))
                    .child(text(line))
                    .into_element(),
            )
        }
    }
}

/// 升级卡的主按钮，随下载状态：还没开始是「后台下载」，下完了是
/// 「安装并重启」，失败是「重试下载」；下载中不给按钮。
fn update_actions(page: &SettingsPage, update: &UpdateState, cx: &PageCx) -> Option<AnyElement> {
    if matches!(update, UpdateState::Downloading { .. }) {
        return None;
    }
    let (id, key, restart) = match update {
        UpdateState::Ready { .. } => ("about-update-install", "settings.updateInstall", true),
        UpdateState::Failed { .. } => ("about-update-retry", "settings.updateRetry", false),
        _ => ("about-update-download", "settings.updateDownloadNow", false),
    };
    let m = mode();
    Some(
        about_button(page, id, key, true)
            .child(crate::icons::icon(
                if restart { "refresh" } else { "download" },
                13.0,
                Token::AccentFg.color(m),
            ))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                if restart {
                    actions::install_update(page, cx);
                } else {
                    actions::start_update_download(page);
                }
                cx.notify();
            }))
            .into_element(),
    )
}

pub(super) fn about_body(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let outcome = page.state.about.release_check.as_ref().map(|r| &r.outcome);
    let rate_limited = match outcome {
        Some(ReleaseOutcome::RateLimited { resets_at_unix }) => Some(*resets_at_unix),
        _ => None,
    };
    let error = page.state.about_error.as_deref().or(match outcome {
        Some(ReleaseOutcome::Failed { reason }) if !reason.is_empty() => Some(reason.as_str()),
        _ => None,
    });
    let anchor = page.anchor_for("settings.checkUpdate");
    let mut product = column(0.0)
        .children(anchor.into_iter().collect::<Vec<_>>())
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .child(
            row(14.0)
                .test_id("about-product-controls")
                .px(px(18.0))
                .py(px(18.0))
                .justify_between()
                .flex_wrap()
                .child(brand(page, cx))
                .child(release_controls(page, cx)),
        );
    if let Some(o) = outcome
        && let Some(panel) = update_panel(page, o, cx)
    {
        product = product.child(panel);
    }
    if let Some(resets_at_unix) = rate_limited {
        // 说清什么时候恢复、到点会自动再查；不是一条失败原因。
        let hint = stf(
            page.locale,
            "settings.updateRateLimitedHint",
            &[(
                "time",
                &about_state::resets_at_label(resets_at_unix, chrono::Local::now().timestamp())
                    .to_string(),
            )],
        );
        product = product.child(
            muted(m)
                .test_id("about-update-rate-limited")
                .label(hint.clone())
                .px(px(18.0))
                .pb(px(14.0))
                .line_height(px(16.0))
                .tooltip(crate::chrome::tip(hint.clone()))
                .child(text(hint)),
        );
    }
    if let Some(e) = error {
        product = product.child(
            muted(m)
                .test_id("about-update-failed")
                .label(e.to_owned())
                .px(px(18.0))
                .pb(px(14.0))
                .line_height(px(16.0))
                .number_of_lines(2)
                .overflow_hidden()
                .tooltip(crate::chrome::tip(e.to_owned()))
                .child(text(e.to_owned())),
        );
    }
    view()
        .test_id("settings-about-section")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(product)
        .child(super::about_environment::environment(page, cx))
        .into_element()
}

