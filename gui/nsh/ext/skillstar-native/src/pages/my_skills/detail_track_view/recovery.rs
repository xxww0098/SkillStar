//! Action rows below the skill metadata. Recovery is always scoped to the
//! skill and agent that were inspected, even if the drawer is reused.
//! Kit 读页面自持的 `page.mode`；nsh 的主题读全局信号（[`crate::theme::mode`]）。

use nsh_core::prelude::*;

use super::super::MySkillsPage;
use super::super::view::PageCx;
use crate::pages::my_skills::{actions::RecoveryAction, extras_strings::et};
use crate::theme::{ThemeMode, Token};

fn row() -> View {
    view()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .flex_shrink_0()
}
fn entry() -> View {
    view().flex().flex_col().gap(px(6.)).flex_shrink_0()
}
fn section(page: &MySkillsPage, mode: ThemeMode, id: &'static str, title: &str, hint: &str) -> View {
    entry()
        .test_id(id)
        .gap(px(10.))
        .p(px(10.))
        .rounded(px(10.))
        .border_1()
        .border_color(Token::BorderSoft.color(mode))
        .bg(Token::Well.color(mode))
        .child(
            view()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(12.))
                .child(text(et(page.locale, title))),
        )
        .child(
            view()
                .text_size(px(11.))
                .line_height(px(16.))
                .text_color(Token::FgMuted.color(mode))
                .child(text(et(page.locale, hint))),
        )
}
fn chip(page: &MySkillsPage, mode: ThemeMode, id: String, label: &str, accent: bool) -> View {
    row()
        .test_id(&id)
        .px(px(8.))
        .h(px(26.))
        .rounded(px(7.))
        .text_size(px(11.))
        .bg(if accent {
            Token::AccentSoft
        } else {
            Token::Card
        }
        .color(mode))
        .text_color(if accent { Token::AccentFg } else { Token::Fg }.color(mode))
        .border_1()
        .border_color(
            if accent {
                Token::AccentSoftEdge
            } else {
                Token::Border
            }
            .color(mode),
        )
        .cursor_pointer()
        .hover(move |el| el.bg(Token::PanelHover.color(mode)))
        .child(text(et(page.locale, label)))
}
fn display_name<'a>(display: &'a str, id: &'a str) -> &'a str {
    if display.is_empty() { id } else { display }
}

pub(super) fn extras(mut drawer: View, page: &MySkillsPage, cx: &PageCx) -> View {
    let data = &page.drawer_extras;
    let m = crate::theme::mode().get();
    let recovery = |page: &MySkillsPage,
                    m: ThemeMode,
                    skill: &str,
                    agent: &str,
                    label: &str,
                    action: RecoveryAction,
                    symlink: bool| {
        let (id, key, primary) = match action {
            RecoveryAction::TakeOver => (
                "takeover-unmanaged",
                if symlink {
                    "mySkills.takeOverForeignLink"
                } else {
                    "mySkills.takeOverUnmanaged"
                },
                true,
            ),
            RecoveryAction::AdoptDirectory => {
                ("adopt-unmanaged", "mySkills.adoptUnmanagedToHub", false)
            }
            RecoveryAction::AdoptCopy => ("adopt-copy", "mySkills.adoptCopyEdits", true),
            RecoveryAction::OverwriteCopy => {
                ("overwrite-copy", "mySkills.overwriteCopyWithBackup", false)
            }
        };
        let (name, agent, display) = (skill.to_owned(), agent.to_owned(), label.to_owned());
        let mut button = chip(page, m, format!("drawer-{id}-{agent}"), key, primary);
        if page.state.busy.is_some() {
            button = button.opacity(0.55).cursor(Cursor::Default);
        }
        button.on_press(cx.listener(move |p, cx, _event: &PressEvent| {
            p.recover_deployment(&name, &agent, &display, action, cx)
        }))
    };
    if !data.unmanaged_entries.is_empty() {
        let mut card = section(
            page,
            m,
            "drawer-unmanaged-entries-card",
            "mySkills.unmanagedEntriesTitle",
            "mySkills.unmanagedEntriesHint",
        );
        for item in &data.unmanaged_entries {
            let agent = &item.agent_id;
            let label = display_name(&item.agent_display_name, agent);
            let path = item.target_dir.clone();
            let mut actions = row().child(recovery(
                page, m, &item.skill_name, agent, label, RecoveryAction::TakeOver, item.is_symlink,
            ));
            if item.can_adopt_to_hub && !item.is_symlink {
                actions = actions.child(recovery(
                    page,
                    m,
                    &item.skill_name,
                    agent,
                    label,
                    RecoveryAction::AdoptDirectory,
                    false,
                ));
            }
            if !path.is_empty() {
                actions = actions.child(
                    chip(
                        page,
                        m,
                        format!("drawer-open-conflict-dir-{agent}"),
                        "mySkills.openConflictFolder",
                        false,
                    )
                    .on_press(move |_event: &PressEvent| {
                        if let Err(error) = ss_core::infra::fs_ops::open_in_file_manager(
                            std::path::Path::new(&path),
                        ) {
                            crate::events::toast(
                                error.to_string(),
                                crate::events::ToastTone::Error,
                            );
                        }
                    }),
                );
            }
            card = card.child(
                entry()
                    .test_id(&format!("drawer-unmanaged-entry-{agent}"))
                    .child(text(label.to_owned()))
                    .child(
                        view()
                            .text_size(px(10.))
                            .text_color(Token::FgMuted.color(m))
                            .child(text(item.target_dir.clone())),
                    )
                    .child(actions),
            );
        }
        drawer = drawer.child(card);
    }
    if !data.modified_copies.is_empty() {
        let mut card = section(
            page,
            m,
            "drawer-modified-copies-card",
            "mySkills.modifiedCopiesTitle",
            "mySkills.modifiedCopiesHint",
        );
        for item in &data.modified_copies {
            let agent = &item.agent_id;
            let label = display_name(&item.agent_display_name, agent);
            card = card.child(
                entry()
                    .test_id(&format!("drawer-modified-copy-{agent}"))
                    .child(text(label.to_owned()))
                    .child(
                        row()
                            .child(recovery(
                                page, m, &item.skill_name, agent, label,
                                RecoveryAction::AdoptCopy, false,
                            ))
                            .child(recovery(
                                page, m, &item.skill_name, agent, label,
                                RecoveryAction::OverwriteCopy, false,
                            )),
                    ),
            );
        }
        drawer = drawer.child(card);
    }
    if !data.beside_skills.is_empty() {
        let mut card = section(
            page,
            m,
            "drawer-beside-skills-card",
            "mySkills.besideSkillsTitle",
            "mySkills.besideSkillsHint",
        );
        for sibling in &data.beside_skills {
            let input = format!(
                "skillstar install {:?} --skill {:?}",
                sibling.source, sibling.name
            );
            let disabled = sibling.source.is_empty() || page.import_modal.is_some();
            let mut install = chip(
                page,
                m,
                format!("drawer-beside-install-{}", sibling.name),
                "mySkills.besideInstall",
                true,
            );
            if disabled {
                install = install.opacity(0.55).cursor(Cursor::Default);
            } else {
                install = install.on_press(cx.listener(move |p, cx, _event: &PressEvent| {
                    p.open_import(Some(&input), true, cx)
                }));
            }
            card = card.child(
                row()
                    .test_id(&format!("drawer-beside-item-{}", sibling.name))
                    .justify_between()
                    .child(
                        view()
                            .min_w(px(0.))
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                view().child(
                                    text(sibling.name.clone())
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD),
                                ),
                            )
                            .child(
                                view().child(
                                    text(sibling.source.clone())
                                        .truncate()
                                        .text_size(px(10.))
                                        .text_color(Token::FgMuted.color(m)),
                                ),
                            ),
                    )
                    .child(install),
            );
        }
        drawer = drawer.child(card);
    }
    drawer
}
