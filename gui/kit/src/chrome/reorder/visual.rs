use super::*;

// Use only the source row of the last rendered frame. It contains the
// current privacy masks. A clipped row or a headless renderer uses the label.
pub(super) fn preview(
    window: &Window,
    bounds: Bounds<Pixels>,
) -> Option<std::sync::Arc<RenderImage>> {
    let frame = window.render_to_image().ok()?;
    let scale = window.scale_factor();
    let to_px = |v: Pixels| (f32::from(v) * scale).round() as u32;
    let (x, y) = (to_px(bounds.left()), to_px(bounds.top()));
    let (w, h) = (to_px(bounds.size.width), to_px(bounds.size.height));
    if bounds.left() < px(0.)
        || bounds.top() < px(0.)
        || w == 0
        || h == 0
        || x.saturating_add(w) > frame.width()
        || y.saturating_add(h) > frame.height()
    {
        return None;
    }
    let mut row = image::imageops::crop_imm(&frame, x, y, w, h).to_image();
    for pixel in row.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(std::sync::Arc::new(RenderImage::new(vec![
        image::Frame::new(row),
    ])))
}

/// The parent sees exactly the child's original layout. The prepaint offset
/// moves its paint and hit boxes together without moving the measured slot.
pub(super) struct Row {
    pub child: AnyElement,
    pub slot: Rc<Slot>,
    pub title: String,
    pub mode: ThemeMode,
}

impl Element for Row {
    type RequestLayoutState = ();
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        self.slot.area.set(area);
        self.slot.clip.set(window.content_mask().bounds);
        let (offset, hidden) = self.transform(area, window, cx);
        window.with_element_offset(offset, |window| self.child.prepaint(window, cx));
        hidden
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        hidden: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The source still owns the handlers for release and cancellation.
        if *hidden {
            window.with_content_mask(
                Some(ContentMask {
                    bounds: Bounds::default(),
                }),
                |window| self.child.paint(window, cx),
            );
        } else {
            self.child.paint(window, cx);
        }
    }
}

impl Row {
    fn transform(
        &self,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> (Point<Pixels>, bool) {
        let idle = (Point::default(), false);
        let item = &self.slot.item;
        let Some(m) = cx.try_global::<Motion>().filter(|m| m.matches(item)) else {
            return idle;
        };
        let reduced = cx.reduce_motion();
        let dragging = m.phase == Phase::Dragging;
        if !dragging && m.phase != Phase::Landing {
            return idle;
        }
        if !dragging && (reduced || !m.animating()) {
            cx.remove_global::<Motion>();
            return idle;
        }
        let source = m.source.id == item.id;
        let line = if source && dragging {
            m.line(reduced)
        } else {
            None
        };
        let (offset, scale) = m.pose(&item.id, area);
        let floating = source && !reduced && m.floating;
        let image = if floating { m.image.clone() } else { None };
        if source && !reduced && m.animating() {
            window.request_animation_frame();
        }
        if source && dragging && cx.active_drag_cursor_style() != Some(CursorStyle::ClosedHand) {
            cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
        }
        if let Some(line) = line {
            let hint = div()
                .id("drag-hint")
                .w(line.size.width)
                .h(line.size.height)
                .rounded_full()
                .bg(Token::Fg.color(self.mode).opacity(0.15))
                .test_support();
            overlay(hint, line.origin, window, cx);
        }
        if reduced {
            return idle;
        }
        if !floating {
            return (offset, false);
        }
        let rect = Bounds::centered_at(
            area.center() + offset,
            size(area.size.width * scale, area.size.height * scale),
        );
        let mut view = div()
            .id(if dragging {
                "drag-preview"
            } else {
                "drag-landing"
            })
            .rounded(px(9.))
            .shadow_lg()
            .overflow_hidden();
        if let Some(texture) = image {
            view = view.w(rect.size.width).h(rect.size.height).child(
                img(move |_: &mut Window, _: &mut App| Some(Ok(texture.clone()))).size_full(),
            );
        } else {
            view = view
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .py(px(7.))
                .max_w(rect.size.width.min(px(336.)))
                .bg(Token::Card.color(self.mode))
                .border_1()
                .border_color(Token::AccentSoftEdge.color(self.mode))
                .text_color(Token::Fg.color(self.mode))
                .text_size(px(12.))
                .child(dots(self.mode))
                .child(div().truncate().child(self.title.clone()));
        }
        overlay(view.test_support(), rect.origin, window, cx);
        (Point::default(), true)
    }
}

fn overlay(el: impl IntoElement, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let mut child = el.into_any_element();
    child.layout_as_root(AvailableSpace::min_size(), window, cx);
    window.defer_draw(child, origin, 1, None);
}
