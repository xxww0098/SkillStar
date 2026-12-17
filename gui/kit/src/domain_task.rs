//! Keep blocking domain calls outside GPUI's event loop. Only Send data
//! crosses to Tokio. The completion closure runs on the original entity.
use gpui_kit::Context;

pub(crate) fn run<V: 'static, T: Send + 'static>(
    cx: &mut Context<V>,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
    apply: impl FnOnce(&mut V, Result<T, String>, &mut Context<V>) + 'static,
) {
    let job = tokio::runtime::Handle::try_current().map(|handle| handle.spawn_blocking(work));
    cx.spawn(async move |view, cx| {
        let result = match job {
            Ok(task) => task
                .await
                .map_err(|error| error.to_string())
                .and_then(|outcome| outcome),
            Err(error) => Err(error.to_string()),
        };
        // The original view can be gone by the time the job completes.
        view.update(cx, |view, cx| {
            apply(view, result, cx);
            cx.notify();
        })
        .ok();
    })
    .detach();
    cx.notify();
}
