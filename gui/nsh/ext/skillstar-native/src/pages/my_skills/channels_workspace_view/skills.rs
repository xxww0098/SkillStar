//! 频道技能的锁定、回滚、移除和本地冲突处理
//! （Kit 的 `channels_workspace_view/skills.rs`）。

use nsh_core::prelude::*;

use super::{
    caption,
    column,
    row,
    Controls,
    ChannelStyle::{Danger, Normal, Primary},
};
use crate::{
    pages::my_skills::channels_modals::sanitize_skill_id,
    pages::my_skills::channels_strings::{ct, ctf},
    pages::my_skills::channels_types::{ActiveModal, ChannelListEntry, DivergenceChoice},
    pages::my_skills::channels_view::{channel_item_state_label, channel_skill_items},
    theme::Token,
};

impl Controls<'_> {
    pub(super) fn skills(
        &self,
        entry: &ChannelListEntry,
        readonly: bool,
        revoked: bool,
    ) -> View {
        let p = self.page;
        let (l, m) = (p.locale, crate::theme::mode().get());
        let id = entry.repository_id;
        let mut list = column()
            .test_id("channels-skills-section")
            .flex_shrink_0()
            .child(
                view()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(15.))
                    .child(text(ct(l, "ch.skillsSectionTitle"))),
            );
        for item in channel_skill_items(entry) {
            let sid = sanitize_skill_id(&item.id);
            let pin = item.pinned_target.as_ref().or_else(|| {
                entry
                    .subscription
                    .as_ref()?
                    .pins
                    .iter()
                    .find(|pin| pin.skill_id.eq_ignore_ascii_case(&item.id))
                    .map(|pin| &pin.target)
            });
            let removed = revoked || item.state == "removed_from_channel";
            let local = item
                .suggested_local_name
                .clone()
                .unwrap_or_else(|| format!("{}.local", item.id));
            let mut title = row()
                .gap(px(8.))
                .child(
                    view()
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(15.))
                        .child(text(item.id.clone())),
                )
                .child(caption(m).child(text(channel_item_state_label(l, &item.state))));
            if let Some(pin) = pin {
                let badge_id = format!("channels-pin-badge-{sid}");
                title = title.child(
                    caption(m)
                        .test_id(&badge_id)
                        .text_color(Token::AccentFg.color(m))
                        .child(text(ctf(l, "ch.pinnedBadge", &[("tag", &pin.tag_name)]))),
                );
            }
            let mut line = row().justify_between().child(title);
            if p.channels_connected && !readonly {
                let mut actions = row().gap(px(6.));
                if item.state == "notification" && !revoked {
                    let skill = item.id.clone();
                    actions = actions.child(self.button_with_icon(
                        format!("install-{sid}"),
                        "ch.installSkillBtn",
                        Primary,
                        Some("plus"),
                        move |p, cx| p.run_channels_install_skill(id, &skill, cx),
                    ));
                }
                if pin.is_some() && !revoked {
                    let skill = item.id.clone();
                    actions = actions.child(self.button_with_icon(
                        format!("unpin-{sid}"),
                        "ch.unpinBtn",
                        Normal,
                        Some("check"),
                        move |p, cx| p.run_channels_resume_following_skill(id, &skill, cx),
                    ));
                }
                if item.selected && !removed {
                    let skill = item.id.clone();
                    actions = actions.child(self.button_with_icon(
                        format!("rollback-{sid}"),
                        "ch.rollbackBtn",
                        Normal,
                        Some("rotateCcw"),
                        move |p, cx| p.run_channels_open_rollback_modal(id, &skill, cx),
                    ));
                }
                if removed {
                    let skill = item.id.clone();
                    let name = local.clone();
                    actions = actions.child(self.button_with_icon(
                        format!("removed-to-local-{sid}"),
                        "ch.removedToLocalBtn",
                        Normal,
                        Some("copy"),
                        move |p, _| {
                            p.channels.convert_local_name = name.clone();
                            p.channels.modal = Some(ActiveModal::ConvertLocal {
                                repository_id: id,
                                skill_id: skill.clone(),
                                revoked,
                            });
                        },
                    ));
                    let skill = item.id.clone();
                    actions = actions.child(self.button_with_icon(
                        format!("removed-uninstall-{sid}"),
                        "ch.removedUninstallBtn",
                        Danger,
                        Some("trash"),
                        move |p, cx| {
                            p.run_channels_uninstall_removed_skill(id, &skill, revoked, cx)
                        },
                    ));
                }
                line = line.child(actions);
            }
            let row_id = format!("channels-skill-row-{sid}");
            let mut skill = column()
                .test_id(&row_id)
                .rounded(px(10.))
                .bg(Token::Panel.color(m))
                .flex_shrink_0()
                .border_1()
                .border_color(Token::BorderSoft.color(m))
                .p(px(10.))
                .child(line);
            if let Some(err) = item.error {
                skill = skill.child(caption(m).text_color(Token::Danger.color(m)).child(text(err)));
            }
            if item.state == "blocked" && p.channels_connected && !readonly && !revoked {
                let choice = p.channels.get_resolution(id, &item.id);
                let keep = matches!(choice, Some(DivergenceChoice::Preserve { .. }));
                let discard = choice == Some(&DivergenceChoice::Discard);
                let name = item.id.clone();
                let conflict_id = format!("channels-conflict-{sid}");
                skill = skill.child(
                    column()
                        .test_id(&conflict_id)
                        .p(px(8.))
                        .gap(px(6.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::AmberBorder.color(m))
                        .bg(Token::AmberBg.color(m))
                        .child(
                            caption(m)
                                .line_height(px(13.))
                                .child(text(ct(l, "ch.conflictNeedsChoice"))),
                        )
                        .child(
                            row()
                                .gap(px(6.))
                                .child(self.button(
                                    format!("conflict-preserve-{sid}"),
                                    ctf(l, "ch.conflictPreserve", &[("name", &local)]),
                                    if keep { Primary } else { Normal },
                                    move |p, _| {
                                        p.channels.set_resolution(
                                            id,
                                            &name,
                                            DivergenceChoice::Preserve {
                                                local_name: local.clone(),
                                            },
                                        );
                                    },
                                ))
                                .child(self.button(
                                    format!("conflict-discard-{sid}"),
                                    "ch.conflictDiscard",
                                    if discard { Primary } else { Danger },
                                    move |p, _| {
                                        p.channels
                                            .set_resolution(id, &item.id, DivergenceChoice::Discard);
                                    },
                                )),
                        ),
                );
            }
            list = list.child(skill);
        }
        list
    }
}
