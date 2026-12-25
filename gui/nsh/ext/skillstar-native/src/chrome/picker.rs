//! 系统选择器只交回路径，业务读取交给页面的域桥。

use nsh_core::prelude::*;

use crate::{
    events::{ToastTone, toast},
    page::Cx,
};

/// 选一个文件（`directory` 为假）或一个文件夹，把路径交给 `apply`（随后自动 `notify`）。
/// 取消什么都不做；选择器打不开时弹错误提示。
pub(crate) fn pick<P: 'static>(
    cx: &Cx<P>,
    directory: bool,
    apply: impl FnOnce(&mut P, String, &Cx<P>) + 'static,
) {
    pick_with_prompt(cx, directory, None, apply);
}

/// [`pick`]，带选择器标题。
pub(crate) fn pick_with_prompt<P: 'static>(
    cx: &Cx<P>,
    directory: bool,
    prompt: Option<String>,
    apply: impl FnOnce(&mut P, String, &Cx<P>) + 'static,
) {
    let dialog = match prompt {
        Some(prompt) => file_dialog().title(prompt),
        None => file_dialog(),
    };
    cx.spawn_with(|cx| async move {
        let picked = if directory {
            dialog.open_folder().await
        } else {
            dialog.open_file().await
        };
        // 取消。
        let path = match picked {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return toast(error, ToastTone::Error),
        };
        // 系统选择器可能晚于窗口关闭才返回：页面还在就把路径交给它。
        cx.update(|page| apply(page, path.to_string_lossy().into_owned(), &cx));
        cx.notify();
    });
}
