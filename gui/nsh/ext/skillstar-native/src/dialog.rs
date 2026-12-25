//! 确认卡：压在整窗之上的模态弹窗，给卸载、清空这类收不回来的动作做确认。
//!
//! 一次只开一张。卡片的底色、细边、投影出自 [`Surface::Modal`]，遮罩虚化压暗
//! （[`VEIL_BLUR_PX`]），和页面自己的弹窗（[`crate::chrome::modal`]）同一种材质。

use std::cell::RefCell;

use nsh_core::prelude::*;

use crate::{
    chrome::modal_card,
    i18n::{Locale, t, tf},
    page::Cx,
    theme::Token,
};

/// 遮罩的背景虚化半径。
pub const VEIL_BLUR_PX: f32 = 20.0;

/// `卸载 N 个技能？`
pub fn uninstall_title_count(locale: Locale, count: usize) -> String {
    let key = if count == 1 {
        "uninstallDialog.title_one"
    } else {
        "uninstallDialog.title_other"
    };
    let count_text = count.to_string();
    tf(locale, key, &[("count", count_text.as_str())])
}

/// `卸载「name」？`
pub fn uninstall_title_named(locale: Locale, name: &str) -> String {
    tf(locale, "uninstallDialog.titleNamed", &[("name", name)])
}

/// 一张等着回答的确认卡：标题、说明和「确定」上的字。「确定」是警告形态。
#[derive(Clone)]
pub(crate) struct Confirm {
    pub title: String,
    pub body: String,
    pub ok: String,
}

/// 开着的卡，和按「确定」时要跑的事。
struct Pending {
    card: Confirm,
    commit: Option<Box<dyn FnOnce()>>,
}

thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
}

/// 有没有卡开着：壳的弹窗层（[`layer`]）跟着它出没，壳自己也读它（卡关了，壳把
/// 「正等着回答」的那笔记录清掉）。
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct OpenConfirm(pub bool);

fn open_signal() -> Signal<OpenConfirm> {
    global::<OpenConfirm>()
}

/// 卡开没开的信号：开着时 `true`。壳的同步读它，卡一开一合壳就跟着同步。
pub(crate) fn opened() -> Signal<OpenConfirm> {
    open_signal()
}

impl Confirm {
    pub(crate) const WIDTH: f32 = 420.;

    pub(crate) fn uninstall(locale: Locale, title: String) -> Self {
        Self {
            title,
            body: t(locale, "uninstallDialog.description").into(),
            ok: t(locale, "uninstallDialog.confirmUninstall").into(),
        }
    }

    /// 没有别的卡开着时才开。
    pub(crate) fn open<V: 'static>(
        self,
        cx: &Cx<V>,
        commit: impl FnOnce(&mut V, &Cx<V>) + 'static,
    ) {
        if !is_open() {
            self.show(cx, commit);
        }
    }

    /// 开卡：按「确定」时在 `cx` 的页面上跑 `commit`，随后 `notify`。
    /// 「确定」是壳这一层上的原生按压处理器，不是页面的监听器：`commit` 要放进页面的
    /// 生命周期里跑（[`Cx::in_page`]），里头起的任务、定时器才归页面——否则处理器一
    /// 返回、页面一重画就被清，删除卡组按了「确定」什么都没发生。
    pub(crate) fn show<V: 'static>(
        self,
        cx: &Cx<V>,
        commit: impl FnOnce(&mut V, &Cx<V>) + 'static,
    ) {
        let cx = cx.clone();
        PENDING.with(|pending| {
            // 一次只开一张：先开的那张没被回答，后开的顶掉它（它的 `commit` 一起丢掉）。
            *pending.borrow_mut() = Some(Pending {
                card: self,
                commit: Some(Box::new(move || {
                    cx.in_page(|| cx.update(|page| commit(page, &cx)));
                    cx.notify();
                })),
            });
        });
        open_signal().update(|open| open.0 = true);
    }
}

/// 现在有没有卡开着。
pub(crate) fn is_open() -> bool {
    PENDING.with(|pending| pending.borrow().is_some())
}

/// 把卡收掉，不跑 `commit`。
pub(crate) fn close() {
    PENDING.with(|pending| drop(pending.borrow_mut().take()));
    open_signal().update(|open| open.0 = false);
}

fn cancel() {
    close();
}

fn confirm() {
    let commit = PENDING.with(|pending| {
        pending
            .borrow_mut()
            .take()
            .and_then(|pending| pending.commit)
    });
    open_signal().update(|open| open.0 = false);
    // 先收卡再跑：`commit` 里页面重画时，弹窗层已经不在了。
    if let Some(commit) = commit {
        commit();
    }
}

/// 壳的弹窗层，放在根的最后：没有卡开着时什么都不画；有卡时是压住整窗的一层。
/// `locale` 给此刻的语言（卡是开的时候搭的，「取消」上的字跟着开卡那一刻的语言）。
pub(crate) fn layer(locale: impl Fn() -> Locale + Clone + 'static) -> AnyElement {
    let open = open_signal();
    when(
        move || open.get().0,
        move || {
        let card = PENDING.with(|pending| {
            pending.borrow().as_ref().map(|pending| pending.card.clone())
        });
        let Some(card) = card else {
            return view().into_element();
        };
        let mode = crate::theme::mode().get();
        let title = card.title;
        let body = card.body;
        let ok = card.ok;
        let cancel_label = t(locale(), "common.cancel").to_string();
        let cancel_button = view()
            .test_id("confirm-cancel")
            .role(AccessibilityRole::Button)
            .label(cancel_label.clone())
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.0))
            .min_w(px(88.0))
            .px(px(16.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(Token::Border.color(mode))
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(Token::Fg.color(mode))
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .on_press(cancel)
            .child(text(cancel_label));
        let ok_button = view()
            .test_id("confirm-ok")
            .role(AccessibilityRole::Button)
            .label(ok.clone())
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.0))
            .min_w(px(88.0))
            .px(px(16.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(Token::DangerBorder.color(mode))
            .bg(Token::DangerBg.color(mode))
            .text_color(Token::DangerFg.color(mode))
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .hover(move |s| s.bg(Token::DangerHover.color(mode)))
            .on_press(confirm)
            .child(text(ok));
        let sheet = modal_card(mode)
            .test_id("confirm")
            .on_press(|_event: &PressEvent| {})
            .w(px(Confirm::WIDTH))
            .p(px(20.0))
            .child(
                view()
                    .test_id("confirm-title")
                    .label(title.clone())
                    .text_size(px(15.0))
                    .line_height(px(18.0))
                    .text_color(Token::Fg.color(mode))
                    .child(text(title)),
            )
            .child(
                crate::chrome::scroller()
                    .test_id("confirm-body")
                    .max_h(px(200.0))
                    .pt(px(8.0))
                    .child(
                        text(body)
                            .text_size(px(11.0))
                            .line_height(px(18.0))
                            .text_color(Token::FgMuted.color(mode)),
                    ),
            )
            .child(
                view()
                    .flex()
                    .gap(px(8.0))
                    .justify_center()
                    .w_full()
                    .child(cancel_button)
                    .child(ok_button),
            );
        crate::chrome::modal(sheet, cancel)
        },
    )
    .into_element()
}

#[cfg(test)]
mod tests {
    use nsh_core::prelude::*;

    use super::{Confirm, layer};
    use crate::{page::Cx, test_support::{self, desktop}};

    /// 确认卡：开着时压在最上面；「取消」收卡不跑 `commit`，「确定」先收卡再在页面上跑
    /// `commit`。（卡的状态在引擎线程上，测试线程只能看屏上有什么。）
    #[test]
    fn a_confirm_card_cancels_or_commits_once() -> Result<(), String> {
        #[derive(Default)]
        struct Page {
            removed: u32,
        }

        #[component]
        fn Harness() -> impl IntoElement {
            let page = Cx::live(Page::default());
            test_support::window(move || {
                page.view(move |page, cx| {
                    view()
                        .flex()
                        .flex_col()
                        .child(text(format!("removed:{}", page.removed)).test_id("removed"))
                        .child(
                            view()
                                .test_id("ask")
                                .px_2()
                                .py_1()
                                .child(text("ask"))
                                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                                    Confirm::uninstall(crate::i18n::Locale::En, "Remove it?".to_string())
                                        .open(cx, |page, _cx| page.removed += 1);
                                })),
                        )
                        // 弹窗层放在最后：压在页面之上。
                        .child(layer(|| crate::i18n::Locale::En))
                })
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("text:removed:0")?;
        app.press("id:ask")?;
        app.wait_for("text:Remove it?")?;
        app.press("id:confirm-cancel")?;
        app.wait_for("text:removed:0")?;
        assert!(
            app.screen().layout("id:confirm").map_err(|error| error.to_string())?.is_none(),
            "the card is gone once cancelled"
        );
        app.press("id:ask")?;
        app.wait_for("text:Remove it?")?;
        app.press("id:confirm-ok")?;
        app.wait_for("text:removed:1")?;
        Ok(())
    }
}
