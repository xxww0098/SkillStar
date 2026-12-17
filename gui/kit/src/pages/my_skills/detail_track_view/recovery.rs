//! Action rows below the skill metadata. Recovery is always scoped to the
//! skill and agent that were inspected, even if the drawer is reused.
use super::*;
use crate::pages::my_skills::{actions::RecoveryAction, extras_strings::et};

fn row() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .flex_shrink_0()
}
fn entry() -> Div {
    div().flex().flex_col().gap(px(6.)).flex_shrink_0()
}
fn section(page: &MySkillsPage, id: &'static str, title: &str, hint: &str) -> Stateful<Div> {
    entry()
        .id(id)
        .gap(px(10.))
        .p(px(10.))
        .rounded(px(10.))
        .border_1()
        .border_color(Token::BorderSoft.color(page.mode))
        .bg(Token::Well.color(page.mode))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(12.))
                .child(et(page.locale, title)),
        )
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(16.))
                .text_color(Token::FgMuted.color(page.mode))
                .child(et(page.locale, hint)),
        )
}
fn chip(page: &MySkillsPage, id: String, label: &str, accent: bool) -> Stateful<Div> {
    let m = page.mode;
    row()
        .id(id)
        .px(px(8.))
        .h(px(26.))
        .rounded(px(7.))
        .text_size(px(11.))
        .bg(if accent {
            Token::AccentSoft
        } else {
            Token::Card
        }
        .color(m))
        .text_color(if accent { Token::AccentFg } else { Token::Fg }.color(m))
        .border_1()
        .border_color(
            if accent {
                Token::AccentSoftEdge
            } else {
                Token::Border
            }
            .color(m),
        )
        .cursor_pointer()
        .hover(move |el| el.bg(Token::PanelHover.color(m)))
        .child(et(page.locale, label))
}
fn display_name<'a>(display: &'a str, id: &'a str) -> &'a str {
    if display.is_empty() { id } else { display }
}

pub(super) fn extras(mut drawer: Div, page: &MySkillsPage, cx: &Context<MySkillsPage>) -> Div {
    let data = &page.drawer_extras;
    let m = page.mode;
    let recovery =
        |skill: &str, agent: &str, label: &str, action: RecoveryAction, symlink: bool| {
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
            chip(page, format!("drawer-{id}-{agent}"), key, primary)
                .when(page.state.busy.is_some(), |el| {
                    el.opacity(0.55).cursor_default()
                })
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.recover_deployment(&name, &agent, &display, action, cx)
                }))
                .test_support()
        };
    if !data.unmanaged_entries.is_empty() {
        let mut card = section(
            page,
            "drawer-unmanaged-entries-card",
            "mySkills.unmanagedEntriesTitle",
            "mySkills.unmanagedEntriesHint",
        );
        for item in &data.unmanaged_entries {
            let agent = &item.agent_id;
            let label = display_name(&item.agent_display_name, agent);
            let path = item.target_dir.clone();
            let mut actions = row().child(recovery(
                &item.skill_name,
                agent,
                label,
                RecoveryAction::TakeOver,
                item.is_symlink,
            ));
            if item.can_adopt_to_hub && !item.is_symlink {
                actions = actions.child(recovery(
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
                        format!("drawer-open-conflict-dir-{agent}"),
                        "mySkills.openConflictFolder",
                        false,
                    )
                    .on_click(cx.listener(move |_, _, _, _| {
                        if let Err(error) = ss_core::infra::fs_ops::open_in_file_manager(
                            std::path::Path::new(&path),
                        ) {
                            crate::events::toast(
                                error.to_string(),
                                crate::events::ToastTone::Error,
                            );
                        }
                    }))
                    .test_support(),
                );
            }
            card = card.child(
                entry()
                    .id(format!("drawer-unmanaged-entry-{agent}"))
                    .child(label.to_owned())
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(Token::FgMuted.color(m))
                            .child(item.target_dir.clone()),
                    )
                    .child(actions)
                    .test_support(),
            );
        }
        drawer = drawer.child(card.test_support());
    }
    if !data.modified_copies.is_empty() {
        let mut card = section(
            page,
            "drawer-modified-copies-card",
            "mySkills.modifiedCopiesTitle",
            "mySkills.modifiedCopiesHint",
        );
        for item in &data.modified_copies {
            let agent = &item.agent_id;
            let label = display_name(&item.agent_display_name, agent);
            card = card.child(
                entry()
                    .id(format!("drawer-modified-copy-{agent}"))
                    .child(label.to_owned())
                    .child(
                        row()
                            .child(recovery(
                                &item.skill_name,
                                agent,
                                label,
                                RecoveryAction::AdoptCopy,
                                false,
                            ))
                            .child(recovery(
                                &item.skill_name,
                                agent,
                                label,
                                RecoveryAction::OverwriteCopy,
                                false,
                            )),
                    )
                    .test_support(),
            );
        }
        drawer = drawer.child(card.test_support());
    }
    if !data.beside_skills.is_empty() {
        let mut card = section(
            page,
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
            card =
                card.child(
                    row()
                        .id(format!("drawer-beside-item-{}", sibling.name))
                        .justify_between()
                        .child(
                            div()
                                .min_w(px(0.))
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(sibling.name.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(10.))
                                        .text_color(Token::FgMuted.color(m))
                                        .child(sibling.source.clone()),
                                ),
                        )
                        .child(
                            chip(
                                page,
                                format!("drawer-beside-install-{}", sibling.name),
                                "mySkills.besideInstall",
                                true,
                            )
                            .when(disabled, |el| el.opacity(0.55).cursor_default())
                            .when(!disabled, |el| {
                                el.on_click(cx.listener(move |p, _, _, cx| {
                                    p.open_import(Some(&input), true, cx)
                                }))
                            })
                            .test_support(),
                        )
                        .test_support(),
                );
        }
        drawer = drawer.child(card.test_support());
    }
    drawer
}
