//! 阻塞的域调用不进界面线程：只有 `Send` 的数据过到阻塞线程池，结果回到原来的页面。

use nsh_core::prelude::*;

use crate::page::Cx;

/// 在阻塞线程上跑 `work`，把结果交给 `apply`（在 `cx` 的页面上，随后自动 `notify`）。
/// 开跑时先 `notify` 一次：页面好画出等待的样子。
pub(crate) fn run<P: 'static, T: Send + 'static>(
    cx: &Cx<P>,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
    apply: impl FnOnce(&mut P, Result<T, String>, &Cx<P>) + 'static,
) {
    let job = blocking(work);
    cx.spawn_with(|cx| async move {
        let result = match job.await {
            Ok(outcome) => outcome,
            // 任务没跑完就被取消（运行时收了）：当作失败报给页面。
            Err(error) => Err(error.to_string()),
        };
        cx.update(|page| apply(page, result, &cx));
        cx.notify();
    });
    cx.notify();
}
