//! 注册、迁移和移除项目，以及清理副本记录的窗口级确认框。
use nsh_core::prelude::*;

use super::{
    ProjectsPage,
    view::PageCx,
    bridge::ProjectsBridge,
    dialogs::{
        ForgetCopyConfirm, PathDialogKind, PathDialogState, forget_copy_body, forget_copy_title,
    },
    flow,
    state::ProjectsState,
};
use crate::{
    chrome,
    domain_task,
    i18n::{Locale, t, tf},
    icons,
    theme::{Token, mode},
};

enum Edit {
    Path(PathDialogState),
    Remove(String),
    Forget(ForgetCopyConfirm),
}
impl Edit {
    fn apply(
        self,
        state: &mut ProjectsState,
        bridge: &dyn ProjectsBridge,
        l: Locale,
    ) -> Result<(), String> {
        match self {
            Self::Path(dialog) => match dialog.kind {
                PathDialogKind::Register => {
                    flow::commit_register(state, bridge, l, dialog.input.trim()).map(|_| ())
                }
                PathDialogKind::Change => flow::commit_update_path(
                    state,
                    bridge,
                    l,
                    dialog.target_name.as_deref().unwrap_or_default(),
                    dialog.input.trim(),
                ),
            },
            Self::Remove(name) => flow::commit_remove(state, bridge, l, &name),
            Self::Forget(data) => {
                flow::forget_copy(
                    state,
                    bridge,
                    l,
                    &data.project_name,
                    &data.relative_path,
                    &data.skill_name,
                );
                Ok(())
            }
        }
    }
}
impl ProjectsPage {
    pub(in crate::pages::projects) fn dialog_open(&self) -> bool {
        self.path_dialog.is_some() || self.remove_dialog.is_some() || self.forget_confirm.is_some()
    }
    pub(in crate::pages::projects) fn dismiss_dialog(&mut self, cx: &PageCx) {
        if self.state().busy {
            return;
        }
        self.picker_epoch = self.picker_epoch.wrapping_add(1);
        self.path_dialog = None;
        self.remove_dialog = None;
        self.forget_confirm = None;
        cx.notify();
    }
    fn pick_folder(&mut self, cx: &PageCx) {
        if self.state().busy {
            return;
        }
        self.picker_epoch = self.picker_epoch.wrapping_add(1);
        let epoch = self.picker_epoch;
        chrome::picker::pick(cx, true, move |p, path, _cx| {
            if p.picker_epoch == epoch
                && let Some(dialog) = &mut p.path_dialog
                && !dialog.running
            {
                dialog.input = path;
                dialog.error = None;
            }
        });
    }
    fn commit_dialog(&mut self, cx: &PageCx) {
        if self.state().mutation_blocked() {
            return;
        }
        let l = self.locale;
        let edit = if let Some(dialog) = &mut self.path_dialog {
            if let Some(error) = dialog.submit_error(l) {
                dialog.error = Some(error);
                cx.notify();
                return;
            }
            Edit::Path(dialog.clone())
        } else if let Some(dialog) = &self.remove_dialog {
            Edit::Remove(dialog.name.clone())
        } else if let Some(confirm) = &self.forget_confirm {
            if self.state().copy_loading {
                return;
            }
            Edit::Forget(confirm.clone())
        } else {
            return;
        };
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.picker_epoch = self.picker_epoch.wrapping_add(1);
        if let Some(worker) = bridge.worker() {
            let mut state = self.state().clone();
            self.state_mut().begin_mutation();
            if let Some(dialog) = &mut self.path_dialog {
                dialog.error = None;
                dialog.running = true;
            }
            if let Some(dialog) = &mut self.remove_dialog {
                dialog.local.error = None;
                dialog.local.running = true;
            }
            domain_task::run(
                cx,
                move || {
                    let result = edit.apply(&mut state, worker.as_ref(), l);
                    Ok((state, result))
                },
                |page, result, cx| {
                    let outcome = match result {
                        Ok((mut state, outcome)) => {
                            state.hub_skills = std::mem::take(&mut page.state_mut().hub_skills);
                            state.profiles = std::mem::take(&mut page.state_mut().profiles);
                            *page.state_mut() = state;
                            outcome
                        }
                        Err(error) => {
                            page.state_mut().busy = false;
                            Err(error)
                        }
                    };
                    page.finish_dialog(outcome, cx);
                },
            );
        } else {
            let outcome = edit.apply(self.state_mut(), bridge.as_ref(), l);
            self.finish_dialog(outcome, cx);
        }
    }
    fn finish_dialog(&mut self, result: Result<(), String>, cx: &PageCx) {
        match result {
            Ok(()) => self.dismiss_dialog(cx),
            Err(error) => {
                if let Some(dialog) = &mut self.path_dialog {
                    dialog.error = Some(error);
                    dialog.running = false;
                } else if let Some(dialog) = &mut self.remove_dialog {
                    dialog.local.error = Some(error);
                    dialog.local.running = false;
                } else {
                    crate::events::toast(error, crate::events::ToastTone::Error);
                    self.dismiss_dialog(cx);
                }
                cx.notify();
            }
        }
    }
}

/// 页面的弹窗层：开着哪一个就画哪一个（没开时页面不挂这一层，见 [`super::host`]）。
/// 压住整窗：Esc 和点遮罩收掉弹窗，卡片自己接住按压。
pub(super) fn layer(page: &ProjectsPage, cx: &PageCx) -> AnyElement {
    let theme = mode().get();
    let locale = page.locale;
    let busy = page.state().busy;
    let (title, label, body, error, id) = if let Some(d) = &page.path_dialog {
        (
            t(locale, d.kind.title_key()).to_owned(),
            d.kind.ok_key(),
            None,
            d.error.clone(),
            d.kind.error_test_id(),
        )
    } else if let Some(d) = &page.remove_dialog {
        (
            tf(locale, "projects.removeConfirmTitle", &[("name", &d.name)]),
            "projects.removeProject",
            Some(t(locale, "projects.unregisterHint").to_owned()),
            d.local.error.clone(),
            "project-remove-error",
        )
    } else if let Some(d) = &page.forget_confirm {
        (
            forget_copy_title(locale, &d.skill_name),
            "projects.forgetCopyConfirm",
            Some(forget_copy_body(locale, &d.relative_path, &d.skill_name)),
            None,
            "project-forget-error",
        )
    } else {
        return view().into_element();
    };
    let muted = || {
        view()
            .text_size(px(11.0))
            .line_height(px(17.0))
            .text_color(Token::FgMuted.color(theme))
    };
    let danger = page.path_dialog.is_none();
    let mut content = view().flex().flex_col().gap(px(12.0)).p(px(20.0)).child(
        view()
            .test_id("dialog-confirm-title")
            .text_size(px(15.0))
            .line_height(px(20.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text(title)),
    );
    if let Some(body) = body {
        content = content.child(muted().test_id("dialog-confirm-body").child(text(body)));
    }
    if let Some(d) = &page.path_dialog {
        let hint = t(locale, d.kind.prompt_key()).to_string();
        let editor = chrome::field::field(
            cx,
            "project-path-editor",
            &d.input,
            hint.clone(),
            |p, value, _cx| {
                if let Some(d) = &mut p.path_dialog
                    && !d.running
                {
                    d.input = value;
                    d.error = None;
                }
            },
        )
        .compact_code()
        .on_submit(ProjectsPage::commit_dialog);
        let mut pick = view()
            .test_id("projects-pick-folder")
            .label(hint.clone())
            .size(px(34.0))
            .rounded(px(7.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(Token::Well.color(theme))
            .border_1()
            .border_color(Token::Border.color(theme))
            .child(icons::icon("folderOpen", 16.0, Token::FgMuted.color(theme)));
        if !busy {
            pick = pick
                .cursor_pointer()
                .hover(move |style| style.bg(Token::CardHover.color(theme)))
                .on_press(cx.listener(|p, cx, _event: &PressEvent| p.pick_folder(cx)));
        }
        content = content.child(
            view()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .text_size(px(11.0))
                .child(text(hint))
                .child(
                    view()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            view()
                                .test_id(d.kind.input_test_id())
                                .flex()
                                .items_center()
                                .h(px(34.0))
                                .flex_1()
                                .min_w(px(0.0))
                                .px(px(8.0))
                                .bg(Token::Input.color(theme))
                                .border_1()
                                .border_color(Token::Border.color(theme))
                                .rounded(px(6.0))
                                .child(editor),
                        )
                        .child(pick),
                ),
        );
    }
    let button = |id: &'static str| {
        let mut button = view()
            .test_id(id)
            .flex()
            .items_center()
            .justify_center()
            .px(px(14.0))
            .min_w(px(88.0))
            .h(px(28.0))
            .rounded(px(8.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD);
        if busy {
            button = button.opacity(0.5);
        } else {
            button = button.cursor_pointer().hover(|style| style.opacity(0.85));
        }
        button
    };
    if busy {
        content = content.child(
            muted()
                .test_id("projects-dialog-running")
                .child(text(t(locale, "projects.operationRunning").to_string())),
        );
    }
    if let Some(error) = error {
        content = content.child(
            muted()
                .test_id(id)
                .text_color(Token::DangerFg.color(theme))
                .child(text(error)),
        );
    }
    content = content.child(
        view()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .pt(px(8.0))
            .child(
                button("dialog-confirm-cancel")
                    .border_1()
                    .border_color(Token::Border.color(theme))
                    .child(text(t(locale, "common.cancel").to_string()))
                    .on_press(cx.listener(|p, cx, _event: &PressEvent| p.dismiss_dialog(cx))),
            )
            .child(
                button("dialog-confirm-ok")
                    .bg(if danger { Token::Danger } else { Token::Accent }.color(theme))
                    .text_color(Token::OnAccent.color(theme))
                    .child(text(t(locale, label).to_string()))
                    .on_press(cx.listener(|p, cx, _event: &PressEvent| p.commit_dialog(cx))),
            ),
    );
    // Kit 的卡自己滚（`overflow_y_scroll`），收在窗口的 95% × 94% 里；两样都走 chrome 的写法。
    let card = chrome::modal_fit(chrome::modal_scroll_card(theme))
        .test_id("dialog-confirm-card")
        .w(px(420.0))
        .child(
            view()
                .flex()
                .flex_col()
                .text_color(Token::Fg.color(theme))
                .child(content),
        );
    chrome::modal(card, cx.callback(|page, cx| page.dismiss_dialog(cx)))
}
