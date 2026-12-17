use crate::events::{ToastTone, toast};
use gpui_kit::{Context, PathPromptOptions};

/// 系统选择器只交回路径，业务读取交给页面的域桥。
pub(crate) fn pick<V: 'static>(
    cx: &mut Context<V>,
    directory: bool,
    apply: impl FnOnce(&mut V, String, &mut Context<V>) + 'static,
) {
    pick_with_prompt(cx, directory, None, apply);
}

pub(crate) fn pick_with_prompt<V: 'static>(
    cx: &mut Context<V>,
    directory: bool,
    prompt: Option<gpui_kit::SharedString>,
    apply: impl FnOnce(&mut V, String, &mut Context<V>) + 'static,
) {
    let response = cx.prompt_for_paths(PathPromptOptions {
        files: !directory,
        directories: directory,
        multiple: false,
        prompt,
    });
    cx.spawn(async move |view, cx| {
        let paths = match response.await {
            Ok(Ok(Some(paths))) => paths,
            Ok(Ok(None)) => return,
            Ok(Err(error)) => return toast(error.to_string(), ToastTone::Error),
            Err(error) => return toast(error.to_string(), ToastTone::Error),
        };
        if let Some(path) = paths.first() {
            // 系统选择器可能晚于窗口关闭才返回。
            view.update(cx, |page, cx| {
                apply(page, path.to_string_lossy().into_owned(), cx);
                cx.notify();
            })
            .ok();
        }
    })
    .detach();
}
