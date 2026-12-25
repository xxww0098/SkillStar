//! 文本由页面拥有，焦点、选区、输入法和撤销历史由 nsh 的输入框拥有。
//!
//! 输入框是受控的：每次重画都带上页面里的值。nsh 的原生输入控件只认「比自己新的」值，
//! 打字途中页面回传的旧值被丢掉，输入法组字途中的值等到组字结束才落地，所以整页重画
//! 不会打断输入（`nsh-platform-macos` 的 `text_input.rs`）。
//!
//! 系统的自动更正、首字母大写、智能引号和破折号替换、拼写检查一律关着（[`Field::editor`]）：
//! 这里的输入框收的是名字、路径、令牌、检索词，Kit 的输入框从不改用户打的字；nsh 默认
//! 全开，真机上打 `line two` 会被改成 `Line two` 还带拼写下划线。
//!
//! **焦点**：挂上就要焦点的输入框走 nsh 的 `auto_focus`。事后才要的（⌘F、设置弹窗里的 `/`、
//! 导入弹窗的「重试」）那会儿输入框早在屏上，`auto_focus` 帮不上忙：焦点句柄归输入框自己
//! （[`focus_handle`]，按输入框的 id 记），[`Field::request_focus`] 那一轮经它发命令。页面只
//! 置标记、重画一轮，不持有句柄——Kit 里焦点句柄也归输入框。

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use nsh_base::input;
use nsh_core::prelude::*;

use crate::{i18n::Locale, icons, page::Cx, theme::Token};

type Change<P> = Rc<dyn Fn(&mut P, String, &Cx<P>)>;
type Commit<P> = Rc<dyn Fn(&mut P, &Cx<P>)>;

thread_local! {
    static FOCUS_HANDLES: RefCell<HashMap<String, ElementRef>> = RefCell::new(HashMap::new());
}

/// 这个 id 的输入框自己的焦点句柄。
///
/// 句柄只找得到它**此刻挂着的那一个节点**，而 [`Field`] 每轮重画现建、上一轮的 owner
/// 下一轮就清，所以句柄不能跟着某一轮建、也不该由页面替它建：第一次见到这个 id 时在
/// `Owner::detached` 下建（不归任何一轮、任何页面），之后每轮重画都挂到输入框上，事后要
/// 焦点时节点早挂上了。登记的只有调过 [`Field::request_focus`] 的输入框，id 都是写死的，
/// 数量有数。同一个 id 同时画两份的话，后画的那份拿着句柄。
fn focus_handle(id: &str) -> ElementRef {
    FOCUS_HANDLES.with(|slots| {
        let mut slots = slots.borrow_mut();
        if let Some(handle) = slots.get(id).copied() {
            return handle;
        }
        let handle = Owner::detached().run(element_ref);
        slots.insert(id.to_owned(), handle);
        handle
    })
}

pub(crate) struct Field<P: 'static> {
    cx: Cx<P>,
    id: String,
    value: String,
    placeholder: String,
    label: Option<String>,
    change: Change<P>,
    submit: Option<Commit<P>>,
    /// 这一轮重画把焦点交给它（[`Field::request_focus`]）。
    focus: bool,
    /// 这个输入框有人事后要焦点：[`Field::request_focus`] 调过。每轮重画都把自己的句柄
    /// （[`focus_handle`]）挂上，命令才找得到已经在屏上的那一个节点。
    refocusable: bool,
    disabled: bool,
    secret: bool,
    center_placeholder: bool,
    clear: bool,
    code_size: Option<f32>,
    multiline: Option<f32>,
}

/// 页面里的一个输入框：`change` 在每次文字变化时拿到页面和新文字（随后自动 `notify`）。
pub(crate) fn field<P: 'static>(
    cx: &Cx<P>,
    id: impl Into<String>,
    value: &str,
    placeholder: impl Into<String>,
    change: impl Fn(&mut P, String, &Cx<P>) + 'static,
) -> Field<P> {
    Field {
        cx: cx.clone(),
        id: id.into(),
        value: value.to_owned(),
        placeholder: placeholder.into(),
        label: None,
        change: Rc::new(change),
        submit: None,
        focus: false,
        refocusable: false,
        disabled: false,
        secret: false,
        center_placeholder: false,
        clear: false,
        code_size: None,
        multiline: None,
    }
}

impl<P: 'static> Field<P> {
    /// 工具栏里的搜索框：外框是 [`crate::toolbar::search_frame`]，有值时框内带清空按钮
    /// （筛选栏不因检索内容变化而移位）。
    pub(crate) fn toolbar_search(self, id: &str, mode: crate::theme::ThemeMode, locale: Locale) -> View {
        let active = !self.value.is_empty();
        let change = self.change.clone();
        let clear_id = format!("{}-clear", id.strip_suffix("-input").unwrap_or(id));
        let label = crate::i18n::t(locale, "common.clear").to_string();
        // 输入框占剩下的宽度（能收缩）：清空按钮才留在框里。撑满的话按钮被挤出框外，
        // 落到顶栏后面一个控件底下，点不到。
        let mut frame = crate::toolbar::search_frame(id, mode, active)
            .child(view().flex_1().min_w(px(0.)).child(self.editor()));
        if active {
            let cx = self.cx.clone();
            frame = frame.child(
                view()
                    .test_id(&clear_id)
                    .label(label.clone())
                    .tooltip(super::tip(label))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(18.))
                    .flex_shrink_0()
                    .rounded_full()
                    .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                    .child(icons::icon(
                        "x",
                        crate::toolbar::BAR_CLEAR_ICON,
                        Token::FgMuted.color(mode),
                    ))
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        change(page, String::new(), cx);
                        cx.notify();
                    })),
            );
        }
        frame
    }

    pub(crate) fn label(mut self, label: impl Into<String>) -> Self {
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

    /// 按回车时把文字落定（`submit` 随后自动 `notify`）。
    pub(crate) fn on_submit(mut self, submit: impl Fn(&mut P, &Cx<P>) + 'static) -> Self {
        self.submit = Some(Rc::new(move |page, cx| {
            submit(page, cx);
            cx.notify();
        }));
        self
    }

    /// 把焦点交给它：`focus` 为真的那一轮重画交（⌘F、`/`、弹窗里的「重试」）。输入框是
    /// 这一轮才挂上的，`auto_focus` 管；已经在屏上的，经输入框自己的句柄发命令
    /// （[`focus_handle`]）。页面照 Kit 的写法：置一个只管一轮的标记、`notify`。
    pub(crate) fn request_focus(mut self, focus: bool) -> Self {
        self.refocusable = true;
        self.focus = focus;
        self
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

    /// 有值时框内右侧带清空按钮。
    pub(crate) fn clearable(mut self) -> Self {
        self.clear = true;
        self
    }

    /// nsh 的输入框本身：文字、占位、各路监听都在它上面。
    fn editor(&self) -> Input {
        let cx = self.cx.clone();
        let change = self.change.clone();
        let mut editor = input()
            .test_id(&self.id)
            .value(self.value.clone())
            .placeholder(self.placeholder.clone())
            .label(self.label.clone().unwrap_or_else(|| self.placeholder.clone()))
            .on_change(cx.listener(move |page, cx, text: &str| {
                change(page, text.to_owned(), cx);
                cx.notify();
            }))
            // 用户打什么就是什么：不做拼写更正、不替换引号和破折号、不自动大写。
            .auto_correct(false)
            .auto_capitalize(AutoCapitalize::None);
        if let Some(submit) = self.submit.clone() {
            editor = editor.on_submit(cx.listener(move |page, cx, _text: &str| submit(page, cx)));
        }
        if self.disabled {
            editor = editor.disabled(true);
        }
        if self.secret {
            editor = editor.masked(true);
        }
        if self.center_placeholder {
            editor = editor.text_center();
        }
        if let Some(size) = self.code_size {
            editor = editor.text_size(px(size)).line_height(px(16.)).px(px(2.));
        }
        if let Some(height) = self.multiline {
            editor = editor.multiline(true).h(px(height));
        } else if self.focus {
            editor = editor.auto_focus(true);
        }
        if self.refocusable {
            let handle = focus_handle(&self.id);
            editor = editor.element_ref(&handle);
            editor = editor.element_ref(&handle);
            if self.focus {
                handle.focus();
            }
        }
        editor.w_full()
    }

    /// 清空按钮，盖在输入框右侧。
    fn clear_button(&self, mode: crate::theme::ThemeMode) -> Option<View> {
        if !self.clear || self.value.is_empty() {
            return None;
        }
        let cx = self.cx.clone();
        let change = self.change.clone();
        Some(
            view()
                .test_id(format!("{}-clear", self.id).as_str())
                .label("Clear")
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .size(px(18.))
                .rounded_full()
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .child(icons::icon(
                    "x",
                    crate::toolbar::BAR_CLEAR_ICON,
                    Token::FgMuted.color(mode),
                ))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    change(page, String::new(), cx);
                    cx.notify();
                })),
        )
    }
}

impl<P: 'static> IntoElement for Field<P> {
    fn into_element(self) -> AnyElement {
        let mode = crate::theme::mode().get();
        let mut frame = view()
            .flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .child(self.editor());
        if let Some(clear) = self.clear_button(mode) {
            // 右侧留出按钮的位置，文字不钻到按钮底下。
            frame = frame.relative().pr(px(24.)).child(clear.absolute().right(px(6.)));
        }
        frame.into_element()
    }
}

#[cfg(test)]
mod tests {
    use nsh_core::prelude::*;

    use super::field;
    use crate::{
        page::Cx,
        test_support::{self, desktop},
        theme::ThemeMode,
    };

    /// 受控输入框：打字走到页面（`change` → `notify` → 带着新值重画），回车落定一次，
    /// 清空按钮把文字清掉。
    #[test]
    fn a_field_is_controlled_by_its_page() -> Result<(), String> {
        #[derive(Default)]
        struct Page {
            query: String,
            commits: u32,
        }

        #[component]
        fn Harness() -> impl IntoElement {
            let page = Cx::live(Page::default());
            test_support::window(move || {
                page.view(|page, cx| {
                    // 输入框每次重画现搭：带着页面里当前的值。
                    let search = field(
                        cx,
                        "search-editor",
                        &page.query,
                        "Search",
                        |page, text, _cx| page.query = text,
                    )
                    .on_submit(|page, _cx| page.commits += 1)
                    .toolbar_search("search", ThemeMode::Current, crate::i18n::Locale::En);
                    view()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(search)
                        .child(text(format!("query:{}", page.query)).test_id("query"))
                        .child(text(format!("commits:{}", page.commits)).test_id("commits"))
                        .child(
                            view()
                                .test_id("outside")
                                .px_2()
                                .py_1()
                                .child(text("outside"))
                                .on_press(cx.listener(|_page, cx, _event: &PressEvent| cx.notify())),
                        )
                })
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("text:query:")?;
        // 一个字一步：头一个字就触发整页重画，夹具连着送的第二个字会赶在重画前头。
        app.type_text("id:search-editor", "a")?;
        app.wait_for("text:query:a")?;
        app.type_text("id:search-editor", "b")?;
        app.wait_for("text:query:ab")?;
        // 有值之后框内才出清空按钮。
        app.wait_for("id:search-clear")?;
        app.press_keys(&["Enter"])?;
        app.wait_for("text:commits:1")?;
        app.wait_for("text:query:ab")?;
        app.press("id:search-clear")?;
        app.wait_for("text:query:")?;
        assert!(app.screen().layout("id:search-clear")?.is_none(), "the clear button leaves with the text");
        Ok(())
    }

    /// 事后才要的焦点（⌘F、`/`、弹窗里的「重试」）：输入框早在屏上、键盘焦点在另一个输入框
    /// 里，页面置标记重画一轮，接下来的字落回搜索框；再要一次照常。`auto_focus` 只管第一次
    /// 挂载，这一步走输入框自己的句柄（[`super::focus_handle`]）。
    #[test]
    fn a_later_focus_request_reaches_the_mounted_editor() -> Result<(), String> {
        #[derive(Default)]
        struct Page {
            query: String,
            notes: String,
            focus: bool,
            asks: u32,
        }

        #[component]
        fn Harness() -> impl IntoElement {
            let page = Cx::live(Page::default());
            test_support::window(move || {
                page.view(|page, cx| {
                    let search = field(
                        cx,
                        "search-editor",
                        &page.query,
                        "Search",
                        |page, text, _cx| page.query = text,
                    )
                    .request_focus(page.focus)
                    .toolbar_search("search", ThemeMode::Current, crate::i18n::Locale::En);
                    let notes = field(
                        cx,
                        "notes-editor",
                        &page.notes,
                        "Notes",
                        |page, text, _cx| page.notes = text,
                    );
                    view()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(search)
                        .child(notes)
                        .child(text(format!("query:{}", page.query)).test_id("query"))
                        .child(text(format!("notes:{}", page.notes)).test_id("notes"))
                        .child(text(format!("asks:{}", page.asks)).test_id("asks"))
                        .child(
                            view()
                                .test_id("ask")
                                .px_2()
                                .py_1()
                                .child(text("ask"))
                                // 事后的焦点请求：页面只置标记、重画一轮。
                                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                                    page.focus = true;
                                    page.asks += 1;
                                    cx.notify();
                                })),
                        )
                })
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("text:asks:0")?;
        // 焦点在另一个输入框里：字落在那儿。
        app.type_text("id:notes-editor", "n")?;
        app.wait_for("text:notes:n")?;
        app.press("id:ask")?;
        app.wait_for("text:asks:1")?;
        app.press_key("x")?;
        app.wait_for("text:query:x")?;
        // 再要一次：焦点又回到搜索框，字接在后面。
        app.type_text("id:notes-editor", "m")?;
        app.wait_for("text:notes:nm")?;
        app.press("id:ask")?;
        app.wait_for("text:asks:2")?;
        app.press_key("y")?;
        app.wait_for("text:query:xy")?;
        assert_eq!(app.screen().input_text("id:notes-editor")?, Some("nm"));
        Ok(())
    }
}
