//! Keep the native picker and its weak delegate alive only for one quota window.
use std::cell::RefCell;
use std::time::Duration;

use futures::{
    channel::oneshot,
    future::{Either, select},
};
use gpui_kit::{AnyWindowHandle, AsyncApp, Window};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
};
use objc2_app_kit::{
    NSImage, NSSharingService, NSSharingServicePicker, NSSharingServicePickerDelegate, NSView,
};
use objc2_foundation::{
    NSArray, NSData, NSObject, NSObjectProtocol, NSPoint, NSRect, NSRectEdge, NSSize,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

define_class!(
    // SAFETY: The delegate only handles the picker callback on the AppKit main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<Option<oneshot::Sender<()>>>]
    struct QuotaShareDelegate;

    // SAFETY: Inherits NSObject's protocol implementation without overriding it.
    unsafe impl NSObjectProtocol for QuotaShareDelegate {}
    // SAFETY: The selector matches the typed AppKit delegate method, including cancellation.
    unsafe impl NSSharingServicePickerDelegate for QuotaShareDelegate {
        #[unsafe(method(sharingServicePicker:didChooseSharingService:))]
        fn did_choose(
            &self,
            _picker: &NSSharingServicePicker,
            _service: Option<&NSSharingService>,
        ) {
            if let Some(sender) = self.ivars().borrow_mut().take() {
                // Closing the quota window can cancel the waiting GPUI task first.
                sender.send(()).ok();
            }
        }
    }
);

struct Picker {
    picker: Retained<NSSharingServicePicker>,
    delegate: Retained<QuotaShareDelegate>,
}

impl Picker {
    fn new(data: &[u8], sender: oneshot::Sender<()>) -> anyhow::Result<Self> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("Sharing requires AppKit's main thread"))?;
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(data))
            .ok_or_else(|| anyhow::anyhow!("Cannot decode quota screenshot"))?;
        // SAFETY: NSImage is an Objective-C object. Type erasure preserves ownership.
        let item = unsafe { Retained::cast_unchecked::<AnyObject>(image) };
        let items = NSArray::from_retained_slice(&[item]);
        // SAFETY: The only item is an NSImage, which conforms to NSPasteboardWriting.
        let picker = unsafe {
            NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items)
        };
        let this = QuotaShareDelegate::alloc(mtm).set_ivars(RefCell::new(Some(sender)));
        // SAFETY: All Rust ivars are initialized and NSObject's designated initializer takes no arguments.
        let delegate: Retained<QuotaShareDelegate> = unsafe { msg_send![super(this), init] };
        picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Ok(Self { picker, delegate })
    }

    fn anchor(window: &Window) -> anyhow::Result<Retained<NSView>> {
        let handle = HasWindowHandle::window_handle(window)?;
        let RawWindowHandle::AppKit(raw) = handle.as_raw() else {
            anyhow::bail!("Quota window has no AppKit view");
        };
        // SAFETY: GPUI lends a live NSView until the window handle is released.
        // Retain it here so presentation can happen outside the GPUI window update.
        let view = unsafe { raw.ns_view.cast::<NSView>().as_ref() };
        Ok(view.retain())
    }

    fn show(&self, view: &NSView) {
        let bounds = view.bounds();
        let top = 1. + (f64::from(super::super::quota_popover::QUOTA_POPOVER_HEADER_H) - 26.) / 2.;
        let y = if view.isFlipped() {
            top
        } else {
            bounds.size.height - top - 26.
        };
        let rect = NSRect::new(
            NSPoint::new(
                bounds.origin.x + bounds.size.width - 39.,
                bounds.origin.y + y,
            ),
            NSSize::new(26., 26.),
        );
        self.picker
            .showRelativeToRect_ofView_preferredEdge(rect, view, NSRectEdge::MinY);
    }
}

impl Drop for Picker {
    fn drop(&mut self) {
        self.picker.setDelegate(None);
        if self.delegate.ivars().borrow().is_some() {
            self.picker.close();
        }
    }
}

pub(super) async fn present(
    window: AnyWindowHandle,
    png: &[u8],
    cx: &mut AsyncApp,
) -> anyhow::Result<()> {
    let (sender, done) = oneshot::channel();
    let picker = Picker::new(png, sender)?;
    let view = window.update(cx, |_, window, _| Picker::anchor(window))??;
    picker.show(&view);
    let timeout = cx.background_executor().timer(Duration::from_secs(300));
    match select(done, timeout).await {
        Either::Left((result, _)) => Ok(result?),
        Either::Right(_) => anyhow::bail!("Quota share picker timed out"),
    }
}
