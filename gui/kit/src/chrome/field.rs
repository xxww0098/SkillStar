//! 文本由页面拥有，焦点、选区、输入法和撤销历史由窗口中的编辑器拥有。
use gpui_kit::TestSupportExt as _;
use gpui_kit::component::{
    Sizable as _,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

type Commit = Box<dyn Fn(&mut App)>;
type Change = Rc<dyn Fn(String, &mut App)>;

#[derive(IntoElement)]
pub(crate) struct Field {
    id: SharedString,
    value: String,
    placeholder: SharedString,
    label: Option<SharedString>,
    change: Change,
    commit: Option<Commit>,
    focus: bool,
    enter_only: bool,
    disabled: bool,
    secret: bool,
    center_placeholder: bool,
    clear: bool,
    code_size: Option<f32>,
    multiline: Option<f32>,
}

pub(crate) fn field<V: 'static>(
    cx: &Context<V>,
    id: impl Into<SharedString>,
    value: &str,
    placeholder: impl Into<SharedString>,
    change: impl Fn(&mut V, String, &mut Context<V>) + 'static,
) -> Field {
    let page = cx.weak_entity();
    Field {
        id: id.into(),
        value: value.to_owned(),
        placeholder: placeholder.into(),
        label: None,
        change: Rc::new(move |text, cx| {
            if let Some(page) = page.upgrade() {
                page.update(cx, |page, cx| {
                    change(page, text, cx);
                    cx.notify();
                });
            }
        }),
        commit: None,
        focus: false,
        enter_only: false,
        disabled: false,
        secret: false,
        center_placeholder: false,
        clear: false,
        code_size: None,
        multiline: None,
    }
}

impl Field {
    /// 有值时把清空按钮放进框内，避免筛选栏因检索内容变化而移位。
    pub(crate) fn toolbar_search(
        self,
        id: &'static str,
        mode: crate::theme::ThemeMode,
        locale: crate::i18n::Locale,
    ) -> Stateful<Div> {
        use crate::theme::Token;
        let active = !self.value.is_empty();
        let change = self.change.clone();
        crate::toolbar::search_frame(id, mode, active)
            .child(self.code_size(crate::toolbar::BAR_FONT))
            .when(active, |frame| {
                let label = crate::i18n::t(locale, "common.clear");
                let name = id.strip_suffix("-input").unwrap_or(id);
                frame.child(
                    div()
                        .id(format!("{name}-clear"))
                        .aria_label(label)
                        .tooltip(super::tip(label))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(18.))
                        .flex_shrink_0()
                        .rounded_full()
                        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                        .child(crate::icons::icon(
                            "x",
                            crate::toolbar::BAR_CLEAR_ICON,
                            Token::FgMuted.color(mode),
                        ))
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            change(String::new(), cx);
                        })
                        .test_support(),
                )
            })
    }

    pub(crate) fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub(crate) fn compact_code(self) -> Self {
        self.code_size(11.)
    }

    pub(crate) fn code_size(mut self, size: f32) -> Self {
        self.code_size = Some(size);
        self
    }

    pub(crate) fn on_commit<V: 'static>(
        mut self,
        cx: &Context<V>,
        save: impl Fn(&mut V, &mut Context<V>) + 'static,
    ) -> Self {
        let owner = cx.weak_entity();
        self.commit = Some(Box::new(move |cx| {
            if let Some(page) = owner.upgrade() {
                page.update(cx, |page, cx| {
                    save(page, cx);
                    cx.notify();
                });
            }
        }));
        self
    }

    pub(crate) fn on_submit<V: 'static>(
        self,
        cx: &Context<V>,
        submit: impl Fn(&mut V, &mut Context<V>) + 'static,
    ) -> Self {
        let mut field = self.on_commit(cx, submit);
        field.enter_only = true;
        field
    }

    pub(crate) fn request_focus(mut self, focus: bool) -> Self {
        self.focus = focus;
        self
    }

    pub(crate) fn is_multiline(&self) -> bool {
        self.multiline.is_some()
    }

    pub(crate) fn multiline(mut self, height: f32) -> Self {
        self.multiline = Some(height);
        self
    }

    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub(crate) fn center_placeholder(mut self) -> Self {
        self.center_placeholder = self.value.is_empty();
        self
    }

    pub(crate) fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    pub(crate) fn clearable(mut self) -> Self {
        self.clear = true;
        self
    }
}

struct Editor<S: 'static> {
    input: Entity<S>,
    committed: String,
    placeholder: SharedString,
    change: Change,
    commit: Option<Commit>,
    enter_only: bool,
    _subscription: Subscription,
}

impl RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Kit 的两种输入模式共享同一编辑协议，模式类型由组件内部定义。
        macro_rules! bind {
            ($state:ty, $build:expr) => {{
        let editor = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let input = cx.new(|cx| ($build)(window, cx)
                .placeholder(self.placeholder.clone())
                .default_value(self.value.clone()));
            let subscription = cx.subscribe(&input, |editor: &mut Editor<$state>, input, event, cx| {
                if matches!(event, InputEvent::Change) {
                    editor.committed = input.read(cx).value().to_string();
                    (editor.change)(editor.committed.clone(), cx);
                } else if (matches!(event,InputEvent::PressEnter{..}) || (!editor.enter_only && matches!(event,InputEvent::Blur))) && let Some(commit)=editor.commit.as_ref() {
                    commit(cx);
                }
            });
            Editor { input, enter_only:false, commit:None, committed: self.value.clone(), change: Rc::new(|_, _| {}), placeholder: self.placeholder.clone(), _subscription: subscription }
        });
        let input = editor.update(cx, |editor, cx| {
            editor.change = self.change;
            editor.commit = self.commit;
            editor.enter_only=self.enter_only;
            if editor.placeholder != self.placeholder {
                editor.placeholder = self.placeholder.clone();
                editor.input.update(cx, |state, cx| state.set_placeholder(self.placeholder.clone(), window, cx));
            }
            // 输入法组字及 Change 尚未送达时，编辑器内容会领先于页面。
            // 只在页面主动改变已提交值时才复位，不能在每次绘制时比较编辑缓冲区。
            if editor.committed != self.value {
                editor.committed = self.value.clone();
                editor.input.update(cx, |state, cx| state.set_value(self.value, window, cx));
            }
            editor.input.clone()
        });
        input
            }};
        }
        let content = if let Some(height) = self.multiline {
            let input = bind!(TextareaState, TextareaState::new);
            Textarea::new(&input)
                .h(px(height))
                .aria_label(self.label.unwrap_or(self.placeholder))
                .small()
                .appearance(false)
                .when_some(self.code_size, |el, size| {
                    el.text_size(px(size)).line_height(px(16.)).px(px(2.))
                })
                .w_full()
                .into_any_element()
        } else {
            let input = bind!(InputState, |window, cx| InputState::new(window, cx)
                .masked(self.secret));
            if self.focus {
                input.update(cx, |state, cx| state.focus(window, cx));
            }
            Input::new(&input)
                .disabled(self.disabled)
                .when(self.center_placeholder, |input| input.text_center())
                .id(self.id)
                .aria_label(self.label.unwrap_or(self.placeholder))
                .small()
                .appearance(false)
                .when_some(self.code_size, |el, size| {
                    el.text_size(px(size)).line_height(px(16.)).px(px(2.))
                })
                .cleanable(self.clear)
                .w_full()
                .into_any_element()
        };
        div()
            .flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .child(content)
    }
}
