//! 工作区：常驻页面的容器、通知带和任务卡那一层浮层、按键路由（视图菜单的快捷键和
//! Esc）。

use nsh_core::{PointerEvents, prelude::*};

use crate::{
    desktop_shell::view_menu_target,
    nav::PageId,
    layout::{SHELL_GAP, TOOLBAR_H},
    page::Cx,
    shell::{Shell, host::Modal, signals},
    theme::Token,
};

/// 主面板（建一次就不动）：各页的栈和浮在页面之上的那一层。
pub(super) fn main_panel(shell: &Shell, cx: &Cx<Shell>) -> AnyElement {
    let mode = crate::theme::mode();
    view()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .m(px(SHELL_GAP))
        .text_color(move || Token::Fg.color(mode.get()))
        .relative()
        .child(page_stack(shell))
        .child(feedback(shell, cx))
        .into_element()
}

/// 全部常驻页面的栈：各页都挂在树上，不在前的那页只是藏起来（状态、输入框、滚动位置
/// 都留着）。哪一页在前读信号，所以切页不重画页面。
fn page_stack(shell: &Shell) -> AnyElement {
    let current = signals::current_page();
    let mut stack = view()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0));
    for page in &shell.pages {
        let id = page.id;
        stack = stack.child(
            view()
                .test_id(&format!("page-container-{}", id.id()))
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .style_when(move || current.get().0 != Some(id), |style| style.hidden())
                .child(page.host.view()),
        );
    }
    stack.into_element()
}

/// 浮在页面之上的一层：通知带贴着顶栏下沿（常驻，藏不藏读信号），任务卡在右上角
/// （顶栏下面 12 pt，宽 320，每次重画现搭）。这一层只摆位置：容器自己和任务卡之间的
/// 空隙不接点击。
fn feedback(shell: &Shell, cx: &Cx<Shell>) -> AnyElement {
    let bar_height = signals::bar_height();
    let band_hidden = signals::band_hidden();
    let mut overlay = view()
        .test_id("workspace-feedback")
        .absolute()
        .top(move || px(bar_height.get().0 - TOOLBAR_H))
        .left(px(0.0))
        .right(px(0.0))
        .pointer_events(PointerEvents::BoxNone);
    if let Some(band) = &shell.band {
        overlay = overlay.child(
            view()
                .style_when(move || band_hidden.get().0, |style| style.hidden())
                .pointer_events(PointerEvents::BoxNone)
                .child(band.view(crate::notice_band_view::band)),
        );
    }
    overlay.child(super::region(cx, cards)).into_element()
}

/// 任务卡栏：每一页交来的卡片从上往下排。设置弹窗开着、或有弹窗压着工作区时不出。
fn cards(shell: &Shell, _cx: &Cx<Shell>) -> AnyElement {
    if shell.state.settings_open || shell.inline_dialog() {
        return view().into_element();
    }
    let cards: Vec<AnyElement> = shell
        .pages
        .iter()
        .flat_map(|page| page.host.corner_cards())
        .collect();
    if cards.is_empty() {
        return view().into_element();
    }
    view()
        .test_id("job-band")
        .absolute()
        .right(px(12.0))
        .top(px(TOOLBAR_H + 12.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .w(px(320.0))
        .pointer_events(PointerEvents::BoxNone)
        .children(cards)
        .into_element()
}

/// 只盖工作区面板的弹窗层的壳：裁到面板那块地方（侧栏留在外面，照常能拖、能点）。位置
/// 跟着侧栏收起 / 展开走（样式绑定），所以它可以在常驻的树里建一次。
pub(crate) fn pane_layer(layer: AnyElement) -> View {
    let rail = signals::rail_width();
    view()
        .absolute()
        .left(move || px(2.0 * SHELL_GAP + rail.get().0))
        .top(px(SHELL_GAP))
        .right(px(SHELL_GAP))
        .bottom(px(SHELL_GAP))
        .overflow_hidden()
        .child(layer)
}

impl Shell {
    /// 有页内弹窗压住工作区（阅读器、发布弹窗、MCP 的弹窗、添加账号）：通知带那一层
    /// 整个让位，窗口拖动区也不铺。
    fn inline_dialog(&self) -> bool {
        self.pages
            .iter()
            .any(|page| page.host.modal() == Modal::Window)
    }

    /// 视图菜单的快捷键和 Esc（应用菜单项、按键绑定都落到这里）。返回壳有没有吃掉这个键。
    ///
    /// 到得了这里的键：Esc，和平台上带「命令」修饰键的 `1`–`6`、`,`、`b`、`l`、`u`、`f`。
    /// 顺序和 Kit 壳一致：确认卡压着 → 开着弹窗的页面 → 当前页 → 其余页面 → 设置页 →
    /// 壳自己的键（换页、设置、侧栏、主题）。
    pub(crate) fn menu_key(&mut self, key: &str, shift: bool, cx: &Cx<Self>) -> bool {
        // 中断确认卡压在最上面：Esc 是那张卡的事（卡自己的 Esc 绑定比壳的新，先轮到它），
        // 别的键也不在卡背后动页面。
        if self.confirming.is_some() {
            return swallowed_by_modal(key);
        }
        // 拖动跟手时按 Esc：取消这一次拖动（行回原位、不提交），这一下不再去收菜单、收窗
        // （Kit 的 `cancel_drag` 截在按键的最前面）。
        if key == "escape" && crate::chrome::reorder::cancel_drag() {
            cx.notify();
            return true;
        }
        // 托盘的额度速览窗开着：键盘在它那儿，Esc 却先到应用层这里（见 `quota`）——收窗。
        if self.quota.open && key == "escape" {
            self.close_quota_window(cx);
            return true;
        }
        // 弹窗压着的时候导航键也不放行：不在弹窗背后换页。Esc 交给开着弹窗的页面收。
        let mut modal_open = false;
        for page in &self.pages {
            if page.host.modal() != Modal::None {
                modal_open = true;
                if key == "escape" {
                    page.host.key(key, shift);
                }
            }
        }
        if modal_open {
            return swallowed_by_modal(key);
        }
        // ⌘⇧U：设置弹窗先收，再交给页面（账号页切额度窗）。
        if (key, shift) == ("u", true) {
            self.state.settings_open = false;
        }
        // 各页自己的键：当前页先。页面返回 `false` 只表示「壳接着处理」，它可以已经顺手
        // 做了自己的事（换页前收起额度窗）。
        let current = self.state.current_page;
        if let Some(page) = self.pages.iter().find(|page| page.id == current)
            && page.host.key(key, shift)
        {
            return true;
        }
        for page in &self.pages {
            if page.id != current && page.host.key(key, shift) {
                return true;
            }
        }
        if self.state.settings_open
            && let Some(settings) = &self.settings
            && settings.key(key, shift)
        {
            return true;
        }
        match (key, shift) {
            ("escape", false) if self.state.settings_open => self.state.settings_open = false,
            ("escape", false) => return false,
            (",", false) => self.open_settings(),
            ("b", false) => self.state.collapsed = !self.state.collapsed,
            ("l", true) => {
                let next = self.mode().toggled();
                self.switch_theme(next, cx);
            }
            // 「额度速览」：托盘那扇窗，或页内的浮层。
            ("u", true) => self.toggle_quota(cx),
            // ⌘F：市场页的搜索框（Kit 的壳只认这一页，别的页按了不动；设置弹窗、额度速览
            // 窗开着的时候也不动）。
            ("f", false) if self.state.current_page == PageId::Marketplace => {
                if !self.state.settings_open
                    && !self.quota.open
                    && let Some(page) = self.pages.iter().find(|page| page.id == PageId::Marketplace)
                {
                    page.host.focus_search();
                }
            }
            (_, false) => {
                let Some(target) = view_menu_target(&format!("mod+{key}")) else {
                    return false;
                };
                self.state.set_current_page(target);
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}

/// 弹窗压着时壳吃掉哪些键：Esc 和不带上档的导航键（换页、设置、侧栏、搜索），主题和
/// 额度速览那两个带上档的也一样不在弹窗背后动。
fn swallowed_by_modal(key: &str) -> bool {
    matches!(key, "escape" | "1" | "2" | "3" | "4" | "5" | "6" | "," | "b" | "l" | "u" | "f")
}
