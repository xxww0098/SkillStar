//! 技能页的弹窗层：挂在壳根上的页面自己的视图（[`crate::shell::PageHost::layer_view`]）。
//!
//! 阅读器（批次三）、发布与导入弹窗、GitHub 登录（批次四）都已就位；共享频道
//! 工作区的成员弹窗随批次五进来。各弹窗按此刻的状态决定画不画；整窗的用
//! [`crate::chrome::modal`]。GitHub 登录与导入是整窗层、别的页也能开着——壳的
//! `modal()` 按同一组状态报 `Modal::Window`，这里的视图只在状态开着时画内容。

use nsh_core::prelude::*;

use super::{
    MySkillsPage,
    channels_workspace_view,
    github_sign_in_view,
    import_modal_sections,
    publish_modal_view,
    reader_host_view,
    view::PageCx,
};

/// 壳根上挂的那一层：按开着的弹窗画（阅读器最上，其余次之；Kit 壳同一次序，
/// 共享频道弹窗在发布之上——[`MySkillsPage::dismiss_top_dialog`] 也最先收它）。
pub(super) fn layer_mut(page: &mut MySkillsPage, cx: &PageCx) -> AnyElement {
    if page.reader_open.is_some() {
        return reader_host_view::reader_host(page, cx);
    }
    if page.channels.modal.is_some() {
        return channels_workspace_view::channels_modal_host(page, cx);
    }
    if page.publish_open {
        return publish_modal_view::publish_modal_host(page, cx);
    }
    if page.import_modal.is_some() && !page.import_flow.parked {
        return import_modal_sections::import_modal_host(page, cx);
    }
    if page.github_sign_in_open {
        return github_sign_in_view::github_sign_in_host(page, cx);
    }
    view().into_element()
}
