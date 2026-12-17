//! 注册、迁移和移除项目，以及清理副本记录的窗口级确认框。
use super::{
    bridge::ProjectsBridge,
    dialogs::{
        ForgetCopyConfirm, PathDialogKind, PathDialogState, forget_copy_body, forget_copy_title,
    },
    flow,
    state::ProjectsState,
    view::ProjectsPage,
};
use crate::{
    i18n::{Locale, t, tf},
    icons::icon,
    theme::Token,
};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};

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
    pub(crate) fn dialog_open(&self) -> bool {
        self.path_dialog.is_some() || self.remove_dialog.is_some() || self.forget_confirm.is_some()
    }
    pub(crate) fn dismiss_dialog(&mut self, cx: &mut Context<Self>) {
        if self.state().busy {
            return;
        }
        self.picker_epoch = self.picker_epoch.wrapping_add(1);
        self.path_dialog = None;
        self.remove_dialog = None;
        self.forget_confirm = None;
        cx.notify();
    }
    fn pick_folder(&mut self, cx: &mut Context<Self>) {
        if self.state().busy {
            return;
        }
        self.picker_epoch = self.picker_epoch.wrapping_add(1);
        let epoch = self.picker_epoch;
        crate::chrome::picker::pick(cx, true, move |p, path, _| {
            if p.picker_epoch == epoch
                && let Some(dialog) = &mut p.path_dialog
                && !dialog.running
            {
                dialog.input = path;
                dialog.error = None;
            }
        });
    }
    fn commit_dialog(&mut self, cx: &mut Context<Self>) {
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
            crate::domain_task::run(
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
    fn finish_dialog(&mut self, result: Result<(), String>, cx: &mut Context<Self>) {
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
    pub(crate) fn dialog_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (l, m) = (self.locale, self.mode);
        let busy = self.state().busy;
        let (title, label, body, error, id) = if let Some(d) = &self.path_dialog {
            (
                t(l, d.kind.title_key()).to_owned(),
                d.kind.ok_key(),
                None,
                d.error.clone(),
                d.kind.error_test_id(),
            )
        } else if let Some(d) = &self.remove_dialog {
            (
                tf(l, "projects.removeConfirmTitle", &[("name", &d.name)]),
                "projects.removeProject",
                Some(t(l, "projects.unregisterHint").to_owned()),
                d.local.error.clone(),
                "project-remove-error",
            )
        } else if let Some(d) = &self.forget_confirm {
            (
                forget_copy_title(l, &d.skill_name),
                "projects.forgetCopyConfirm",
                Some(forget_copy_body(l, &d.relative_path, &d.skill_name)),
                None,
                "project-forget-error",
            )
        } else {
            return None;
        };
        let muted = || {
            div()
                .text_size(px(11.))
                .line_height(px(17.))
                .text_color(Token::FgMuted.color(m))
        };
        let danger = self.path_dialog.is_none();
        let mut card = div()
            .id("dialog-confirm-card")
            .w(px(420.))
            .max_w(relative(0.95))
            .max_h(relative(0.94))
            .overflow_y_scroll()
            .occlude()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(20.))
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .text_color(Token::Fg.color(m))
            .child(
                div()
                    .id("dialog-confirm-title")
                    .text_size(px(15.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title)
                    .test_support(),
            )
            .when_some(body, |s, body| {
                s.child(muted().id("dialog-confirm-body").child(body).test_support())
            });
        if let Some(d) = &self.path_dialog {
            let hint = t(l, d.kind.prompt_key());
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .text_size(px(11.))
                    .child(hint)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id(d.kind.input_test_id())
                                    .flex()
                                    .items_center()
                                    .h(px(34.))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .px(px(8.))
                                    .bg(Token::Input.color(m))
                                    .border_1()
                                    .border_color(Token::Border.color(m))
                                    .rounded(px(6.))
                                    .child(
                                        crate::chrome::field::field(
                                            cx,
                                            "project-path-editor",
                                            &d.input,
                                            hint,
                                            |p, value, _| {
                                                if let Some(d) = &mut p.path_dialog
                                                    && !d.running
                                                {
                                                    d.input = value;
                                                    d.error = None;
                                                }
                                            },
                                        )
                                        .compact_code()
                                        .on_submit(cx, ProjectsPage::commit_dialog),
                                    )
                                    .test_support(),
                            )
                            .child(
                                div()
                                    .id("projects-pick-folder")
                                    .size(px(34.))
                                    .aria_label(hint.to_owned())
                                    .rounded(px(7.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(Token::Well.color(m))
                                    .border_1()
                                    .border_color(Token::Border.color(m))
                                    .child(icon("folderOpen", 16., Token::FgMuted.color(m)))
                                    .when(!busy, |s| {
                                        s.cursor_pointer()
                                            .hover(move |s| s.bg(Token::CardHover.color(m)))
                                            .on_click(cx.listener(|p, _, _, cx| p.pick_folder(cx)))
                                    })
                                    .test_support(),
                            ),
                    ),
            );
        }
        let button = |id: &'static str| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .px(px(14.))
                .min_w(px(88.))
                .h(px(28.))
                .rounded(px(8.))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(busy, |s| s.opacity(0.5))
                .when(!busy, |s| s.cursor_pointer().hover(|s| s.opacity(0.85)))
        };
        let card = card
            .when(busy, |s| {
                s.child(
                    muted()
                        .id("projects-dialog-running")
                        .child(t(l, "projects.operationRunning"))
                        .test_support(),
                )
            })
            .when_some(error, |s, error| {
                s.child(
                    muted()
                        .id(id)
                        .text_color(Token::DangerFg.color(m))
                        .child(error)
                        .test_support(),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .pt(px(8.))
                    .child(
                        button("dialog-confirm-cancel")
                            .border_1()
                            .border_color(Token::Border.color(m))
                            .child(t(l, "common.cancel"))
                            .on_click(cx.listener(|p, _, _, cx| p.dismiss_dialog(cx)))
                            .test_support(),
                    )
                    .child(
                        button("dialog-confirm-ok")
                            .bg(if danger { Token::Danger } else { Token::Accent }.color(m))
                            .text_color(Token::OnAccent.color(m))
                            .child(t(l, label))
                            .on_click(cx.listener(|p, _, _, cx| p.commit_dialog(cx)))
                            .test_support(),
                    ),
            );
        Some(
            div()
                .id("projects-dialog-layer")
                .absolute()
                .inset_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(m.veil())
                .child(
                    div()
                        .id("projects-dialog-veil")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_click(cx.listener(|p, _, _, cx| p.dismiss_dialog(cx)))
                        .test_support(),
                )
                .child(card.test_support())
                .test_support()
                .into_any_element(),
        )
    }
}
