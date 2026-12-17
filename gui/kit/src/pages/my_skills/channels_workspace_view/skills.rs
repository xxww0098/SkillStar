//! 频道技能的锁定、回滚、移除和本地冲突处理。
use super::*;
impl Controls<'_, '_> {
    pub(super) fn skills(
        &self,
        entry: &ChannelListEntry,
        readonly: bool,
        revoked: bool,
    ) -> AnyElement {
        let p = self.page;
        let (l, m) = (p.locale, p.mode);
        let id = entry.repository_id;
        let mut list = column()
            .id("channels-skills-section")
            .flex_shrink_0()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(15.))
                    .child(ct(l, "ch.skillsSectionTitle")),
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
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(15.))
                        .child(item.id.clone()),
                )
                .child(caption(m).child(channel_item_state_label(l, &item.state)));
            if let Some(pin) = pin {
                title = title.child(
                    caption(m)
                        .text_color(Token::AccentFg.color(m))
                        .child(ctf(l, "ch.pinnedBadge", &[("tag", &pin.tag_name)]))
                        .id(format!("channels-pin-badge-{sid}"))
                        .test_support(),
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
            let mut skill = column()
                .id(format!("channels-skill-row-{sid}"))
                .rounded(px(10.))
                .bg(Token::Panel.color(m))
                .flex_shrink_0()
                .border_1()
                .border_color(Token::BorderSoft.color(m))
                .p(px(10.))
                .child(line);
            if let Some(err) = item.error {
                skill = skill.child(caption(m).text_color(Token::Danger.color(m)).child(err));
            }
            if item.state == "blocked" && p.channels_connected && !readonly && !revoked {
                let choice = p.channels.get_resolution(id, &item.id);
                let keep = matches!(choice, Some(DivergenceChoice::Preserve { .. }));
                let discard = choice == Some(&DivergenceChoice::Discard);
                let name = item.id.clone();
                skill = skill.child(
                    column()
                        .id(format!("channels-conflict-{sid}"))
                        .p(px(8.))
                        .gap(px(6.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::AmberBorder.color(m))
                        .bg(Token::AmberBg.color(m))
                        .child(
                            caption(m)
                                .line_height(px(13.))
                                .child(ct(l, "ch.conflictNeedsChoice")),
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
                                        )
                                    },
                                ))
                                .child(self.button(
                                    format!("conflict-discard-{sid}"),
                                    "ch.conflictDiscard",
                                    if discard { Primary } else { Danger },
                                    move |p, _| {
                                        p.channels.set_resolution(
                                            id,
                                            &item.id,
                                            DivergenceChoice::Discard,
                                        )
                                    },
                                )),
                        )
                        .test_support(),
                );
            }
            list = list.child(skill.test_support());
        }
        list.test_support().into_any_element()
    }
}
