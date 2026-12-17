//! The fixed table heading and each draggable row use the same column widths.
use super::*;

pub(super) fn identity() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .flex_1()
        .flex_grow(2.2)
        .min_w(px(180.))
}
pub(super) fn quota() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .flex_grow(3.)
        .min_w(px(220.))
}
pub(super) const SELECT: f32 = 18.;
pub(super) const EXPIRES: f32 = 116.;
pub(super) const ACTIONS: f32 = 100.;

/// 全选框的读数，只数当前可见账号：一个没选、选了一部分、全选。
pub(super) struct SelectAllFace {
    pub count: usize,
    pub all: bool,
    pub icon: &'static str,
}

pub(super) fn select_all_face(selected: &[String], visible_ids: &[String]) -> SelectAllFace {
    let count = visible_ids
        .iter()
        .filter(|id| selected.contains(id))
        .count();
    let all = count > 0 && count == visible_ids.len();
    let icon = if count == 0 {
        "square"
    } else if all {
        "squareCheck"
    } else {
        "squareMinus"
    };
    SelectAllFace { count, all, icon }
}

impl AccountsPage {
    pub(super) fn table(
        &self,
        body: Stateful<Div>,
        visible_ids: &[String],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = |key| t(self.locale, key).to_owned();
        let m = self.mode;
        let heading = div()
            .id("acct-list-header")
            .flex()
            .flex_shrink_0()
            .items_center()
            .px(px(14.))
            .h(px(36.))
            .gap(px(12.))
            .bg(Token::Well.color(m))
            .border_b_1()
            .border_color(Token::BorderSoft.color(m))
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(Token::FgMuted.color(m))
            .child(self.select_all_box(visible_ids, cx))
            .child(
                identity()
                    .id("acct-list-account")
                    .child(label("accountsPage.colAccount"))
                    .test_support(),
            )
            .child(
                quota()
                    .id("acct-list-quota")
                    .child(label("accountsPage.colQuota"))
                    .test_support(),
            )
            .child(
                div()
                    .id("acct-list-subscription")
                    .w(px(EXPIRES))
                    .flex_shrink_0()
                    .child(label("accountsPage.colSubscription"))
                    .test_support(),
            )
            .child(
                div()
                    .id("acct-list-actions")
                    .w(px(ACTIONS))
                    .flex_shrink_0()
                    .text_right()
                    .child(label("accountsPage.colActions"))
                    .test_support(),
            )
            .test_support();
        div()
            .id("acct-list-view")
            .flex()
            .flex_col()
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .rounded(px(14.))
            .border_1()
            .border_color(Token::BorderSoft.color(m))
            .bg(Token::Card.color(m))
            .overflow_hidden()
            .child(heading)
            .child(body.test_support())
            .test_support()
            .into_any_element()
    }

    /// 表头选择框列的全选框，与下面各行选择框同尺寸、同一条竖线。
    /// 只带字形，用途写在悬停提示和无障碍名称里。
    pub(super) fn select_all_box(
        &self,
        visible_ids: &[String],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let m = self.mode;
        let face = select_all_face(&self.state.selected_ids, visible_ids);
        let toggled = match face.icon {
            "squareCheck" => Toggled::True,
            "squareMinus" => Toggled::Mixed,
            _ => Toggled::False,
        };
        let name = if face.all {
            "common.deselectAll"
        } else {
            "accountsPage.selectAll"
        };
        let ink = if face.count > 0 {
            Token::Accent
        } else {
            Token::FgMuted
        }
        .color(m);
        div()
            .id("acct-select-all")
            .role(Role::CheckBox)
            .aria_toggled(toggled)
            .aria_label(t(self.locale, name))
            .tooltip(crate::chrome::tip(t(self.locale, name)))
            .flex_shrink_0()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .size(px(SELECT))
            .rounded(px(5.0))
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .child(crate::icons::icon(face.icon, 14.0, ink))
            .on_click(cx.listener({
                let ids = visible_ids.to_vec();
                move |this, _, _, cx| {
                    this.state.toggle_select_all(&ids);
                    cx.notify();
                }
            }))
            .test_support()
    }

    pub(super) fn subscription_column(&self, account: &AccountView) -> AnyElement {
        div()
            .id(format!("acct-expiry-{}", account.id))
            .w(px(EXPIRES))
            .flex_shrink_0()
            .children(self.subscription_meta(account, self.mode))
            .test_support()
            .into_any_element()
    }

    pub(super) fn subscription_meta(
        &self,
        account: &AccountView,
        mode: ThemeMode,
    ) -> Option<AnyElement> {
        use crate::pages::accounts::window_pace::{subscription_expires_at, subscription_text};
        let at = subscription_expires_at(account)?;
        let now = chrono::Utc::now().timestamp();
        let ink = if at <= now {
            Token::Danger
        } else {
            Token::FgFaint
        }
        .color(mode);
        Some(
            div()
                .id(format!("acct-subscription-{}", account.id))
                .flex()
                .items_center()
                .min_w(px(0.))
                .gap(px(4.))
                .text_size(px(10.))
                .text_color(ink)
                .child(crate::icons::icon("badgeCheck", 12., ink))
                .child(div().min_w(px(0.)).truncate().child(subscription_text(
                    self.locale,
                    at,
                    now,
                )))
                .test_support()
                .into_any_element(),
        )
    }
}

/// 一次「把账号滚进视口」的落位。发出时记下当轮的列数与行高：首帧先测宽再量行，
/// 网格行还会在画完后向最高行看齐，这两样变过就得重落，都没变才算落定。
#[derive(Clone, PartialEq)]
struct Landing {
    id: String,
    columns: usize,
    height: Pixels,
}

/// GPUI 维护每行的实际高度及滚动锚点。卡片行额外记录同组已测到的最高值。
#[derive(Default)]
pub struct AccountRows {
    width: crate::card_shell::BoardWidth,
    state: Option<ListState>,
    scope: Option<(Option<String>, String, AccountFilter, AccountViewMode)>,
    columns: usize,
    landing: Option<Landing>,
    shape: u64,
    tallest: Rc<std::cell::Cell<Pixels>>,
}

impl AccountRows {
    pub(super) fn narrow(&self) -> bool {
        self.width.available(false) < 820.
    }
}

fn layout_signature(rows: &[AccountView], masked: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut signature = std::hash::DefaultHasher::new();
    for row in rows {
        (&row.id, row.requires_reauth, row.supports_check_in).hash(&mut signature);
        if let Some(u) = &row.usage {
            (
                u.credits.is_some(),
                u.reset_credits.is_some(),
                u.action.is_some(),
                u.money_readings.as_ref().map(Vec::len),
            )
                .hash(&mut signature);
            if !super::super::display::has_quota(Some(u)) {
                masked.hash(&mut signature);
                u.error.hash(&mut signature);
            }
            for w in &u.windows {
                (&w.label, w.disabled).hash(&mut signature);
            }
        }
    }
    signature.finish()
}

impl AccountsPage {
    pub(super) fn account_rows(
        &mut self,
        visible: Vec<AccountView>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let mode = self.state.view_mode;
        let table = mode == AccountViewMode::List;
        let scroll = &mut self.account_scroll;
        let columns = if table {
            1
        } else {
            scroll.width.columns(false)
        };
        let count = visible.len().div_ceil(columns);
        let scope = (
            self.state.selected.clone(),
            self.state.search_query.clone(),
            self.state.filter,
            mode,
        );
        let shape = layout_signature(&visible, self.state.privacy_mode);
        let state = scroll
            .state
            .get_or_insert_with(|| ListState::new(0, ListAlignment::Top, px(220.)))
            .clone();
        let changed = scroll.scope.as_ref() != Some(&scope);
        if changed
            || scroll.columns != columns
            || state.item_count() != count
            || scroll.shape != shape
        {
            let old = state.logical_scroll_top().item_ix * scroll.columns;
            let estimate = match mode {
                AccountViewMode::List => 72.,
                AccountViewMode::Grid => 208.,
                AccountViewMode::Compact => 136.,
            };
            state.reset_with_uniform_height(count, px(estimate));
            if !changed {
                state.scroll_to(ListOffset {
                    item_ix: (old / columns).min(count.saturating_sub(1)),
                    offset_in_item: px(0.),
                });
            }
            scroll.scope = Some(scope);
            scroll.columns = columns;
            scroll.shape = shape;
            scroll.tallest = Rc::default();
        }
        // 落位。托盘定位带新目标时发出；换了一组账号就作废。否则看上一轮：列数或行高
        // 变了就按新条件重落一次，都没变说明已经落定，清掉（免得以后某行长高又跳回去）。
        let measured = scroll.tallest.get();
        let mut landing = match self.state.reveal_account_id.take() {
            Some(id) => Some(Landing {
                id,
                columns,
                height: measured,
            }),
            None if changed => None,
            None => scroll
                .landing
                .take()
                .filter(|last| last.columns != columns || last.height != measured)
                .map(|last| Landing {
                    columns,
                    height: measured,
                    ..last
                }),
        };
        if let Some(last) = landing.as_ref()
            && visible.iter().position(|row| row.id == last.id).is_none()
        {
            landing = None;
        }
        scroll.landing = landing.clone();
        if let Some(last) = landing.as_ref()
            && let Some(index) = visible.iter().position(|row| row.id == last.id)
        {
            state.scroll_to(ListOffset {
                item_ix: index / columns,
                offset_in_item: px(0.),
            });
            // 行高要等这一轮画完才见分晓，下一轮才能判断是重落还是落定。
            let view = cx.weak_entity();
            cx.defer(move |cx| {
                if let Some(view) = view.upgrade() {
                    cx.notify(view.entity_id());
                }
            });
        }
        let tallest = scroll.tallest.clone();
        let height = tallest.get();
        let rows = gpui_kit::list(
            state,
            cx.processor(move |page, row: usize, _, cx| {
                let start = row * columns;
                if table {
                    return visible
                        .get(start)
                        .map(|account| {
                            page.card(account, (visible.len() > 1).then_some(columns), cx)
                                .into_any_element()
                        })
                        .unwrap_or_else(|| div().into_any_element());
                }
                let mut line = div()
                    .flex()
                    .w_full()
                    .gap(px(crate::layout::CARD_GAP))
                    .pb(px(crate::layout::CARD_GAP));
                for (index, account) in visible.iter().enumerate().skip(start).take(columns) {
                    let id = if mode == AccountViewMode::Grid {
                        "acct-grid-row"
                    } else {
                        "acct-compact-row"
                    };
                    line = line.child(
                        div()
                            .id(format!("{id}-{index}"))
                            .flex()
                            .min_h(height)
                            .w(px(crate::layout::QUOTA_CARD_W))
                            .child(page.card(account, (visible.len() > 1).then_some(columns), cx))
                            .test_support(),
                    );
                }
                let view = cx.weak_entity();
                let measured = tallest.clone();
                line.on_children_prepainted(move |bounds, _, cx| {
                    if let Some(h) = bounds.first().map(|r| r.size.height)
                        && h > measured.get()
                    {
                        measured.set(h);
                        let view = view.clone();
                        cx.defer(move |cx| {
                            if let Some(view) = view.upgrade() {
                                cx.notify(view.entity_id());
                            }
                        });
                    }
                })
                .into_any_element()
            }),
        );
        let id = match mode {
            AccountViewMode::Compact => "acct-compact-view",
            AccountViewMode::List => "acct-scroll",
            AccountViewMode::Grid => "acct-grid-view",
        };
        div()
            .id(id)
            .relative()
            .flex()
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .overflow_hidden()
            .child(scroll.width.measure(false, 0., cx))
            .child(rows.size_full())
    }
}
