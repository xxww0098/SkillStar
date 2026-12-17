//! 弹层只在打开时接收焦点。点到其他控件关闭弹层时不抢回焦点。
use gpui_kit::{base::FocusTrapElement as _, *};

pub(crate) struct Scope {
    pub(crate) container: FocusHandle,
    previous: Option<WeakFocusHandle>,
}

impl Scope {
    pub(crate) fn enter(window: &mut Window, cx: &mut App) -> Self {
        let previous = window.focused(cx).map(|h| h.downgrade());
        let container = cx.focus_handle().tab_stop(false);
        container.focus(window, cx);
        Self {
            container,
            previous,
        }
    }

    pub(crate) fn leave(self, window: &mut Window, cx: &mut App) {
        if !self.container.contains_focused(window, cx) {
            return;
        }
        if let Some(previous) = self.previous.and_then(|h| h.upgrade()) {
            previous.focus(window, cx);
        } else {
            window.blur(cx);
        }
    }
}

/// 下拉面板延后绘制，默认 Tab 顺序会先遍历工具栏的后续按钮。
pub(crate) fn dropdown<V: 'static>(
    id: &'static str,
    trigger: impl IntoElement,
    menu: Option<impl IntoElement>,
    align_right: bool,
    window: &mut Window,
    cx: &mut Context<V>,
    close: fn(&mut V),
) -> Div {
    let state = window.use_keyed_state(id, cx, |_, _| None::<Scope>);
    let panel = state.update(cx, |scope, cx| {
        if let Some(menu) = menu {
            let scope = scope.get_or_insert_with(|| Scope::enter(window, cx));
            Some((scope.container.clone(), menu))
        } else {
            if let Some(scope) = scope.take() {
                scope.leave(window, cx);
            }
            None
        }
    });
    let panel = panel.map(|(handle, menu)| {
        div()
            .id(id)
            .role(Role::Menu)
            .tab_group()
            .on_key_down(cx.listener(move |page, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape"
                    && event.keystroke.modifiers == Modifiers::default()
                {
                    close(page);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(menu)
            .focus_trap(id, &handle)
    });
    super::dropdown(trigger, panel, align_right, cx, close)
}
