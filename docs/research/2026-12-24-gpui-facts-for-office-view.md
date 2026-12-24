# GPUI facts for the office view (gpui 0.3.0 behind gpui-kit 1.1.0)

Read from the vendored sources and the app code on branch `milestone-2` (commit 48a64ee) on 2026-12-24. Nothing was compiled for this note. `G` = `~/.cargo/registry/src/index.crates.io-*/gpui-0.3.0/src`. App code uses `gpui_kit::*` and `gpui_kit::component::*`.

## Painting
- `canvas(prepaint, paint)` (`G/elements/canvas.rs:10`). It is `Styled` only: no id and no click. Bounds are window coordinates. It does not clip by itself and it has no cache: it repaints when its view renders.
- Quads: `window.paint_quad(quad(bounds, corner_radii, background, border_widths, border_color, BorderStyle::Solid))`, `fill(bounds, bg)`, `outline(...)` (`G/window.rs:5493`, `:8848`). A circle is a quad with a radius of half its side.
- Paths: `PathBuilder::stroke(px(w))` or `::fill()`, then `move_to`, `line_to`, `curve_to`, `arc_to(radii, x_rotation, large_arc, sweep, to)`, `close`, `build()`; `window.paint_path(path, color)` (`G/path_builder.rs`, `G/window.rs:5605`). The app already has `paint_arc` in `crates/sdp-app/src/views/parts/mod.rs:36` (used by the run ring); reuse it.
- Clip: `window.with_content_mask(Some(ContentMask { bounds }), |window| …)`. Rectangles only.
- There is NO scale or translate for painted content. Turn map points into window points yourself: `origin + (p - cam) * zoom`.
- `paint_layer` draws by kind, not by paint order. Do not use it for shapes that overlap.
- Outside a layer, overlapping primitives keep paint order.

## Text
- `window.text_system().shape_line(text, font_size, &[TextRun], None) -> ShapedLine`; `line.paint(origin_top_left, line_height, TextAlign::Left, None, window, cx)`; `line.width()` (`G/text_system.rs:784`, `G/text_system/line.rs:107`).
- `window.text_style().to_run(len_in_utf8_bytes)` gives a `TextRun`; then set `font` or `color`.
- Colour emoji draw on macOS. An emoji ignores the text colour.
- Each new font size makes new glyph images, and nothing removes them. Snap the zoomed font size to a few steps (for example 9, 11, 13, 16, 20 px).

## Frames and motion
- `window.request_animation_frame()` asks for one more frame of the current view. Call it in render or paint only while something moves. No call = no frames.
- `cx.reduce_motion()` reads the macOS "Reduce motion" setting (`G/app.rs:1518`). `with_animation` obeys it. `request_animation_frame` does not: check it yourself.
- `cx.notify()` marks the view and its ancestors dirty, and views that are not cached render again. Make the office its own `Entity`. Measure with 60 moving people inside the workspace before the design is fixed.
- Timers: `cx.spawn(async move |this, cx| { cx.background_executor().timer(d).await; … })`.

## Input
- Simplest: a `div()` around the canvas with `.on_mouse_down`, `.on_mouse_up`, `.on_mouse_move`, `.on_scroll` (`ScrollEvent`; `ScrollDelta::Pixels | Lines`, `.pixel_delta(line_height)`), `.on_pinch` (`PinchEvent { position, delta, phase }`, delta 0.1 = +10%), `.on_key_down`. Do the hit test yourself in map coordinates.
- `div.on_mouse_move` fires only while the pointer is over it. For a drag that leaves the bounds, use `window.on_mouse_event` in paint plus `window.capture_pointer(hitbox.id)`.
- `Hitbox::is_hovered` is false right after a key press.
- Keys: `KeyBinding::new("w", MoveUp, Some("Office"))`, `.key_context("Office")`, `.on_action(...)`. Arrow names: `up`, `down`, `left`, `right`. Bind letters only in the "Office" context, and keep that context off every ancestor of a text input, or the letters stop working in the composer.
- Focus: `cx.focus_handle()`, `.track_focus(&handle)`, `window.focus(&handle, cx)`.
- Cursor: `.cursor_grab()`, `.cursor_grabbing()`.

## Floating card
- `deferred(anchored().position(window_point).snap_to_window_with_margin(px(8.)).child(card)).with_priority(1)`.
- `Popover` and `HoverCard` of gpui-component need a trigger element, so they do not fit a painted character.

## Accessibility
- Elements with an id take `.role(Role::…)`, `.aria_label(...)`, `.aria_description(...)`.
- Painted shapes are not seen by a screen reader. Use real elements (the list view), or `.a11y_synthetic_children(|b| …)` on the wrapper.

## Tests
- `#[gpui_kit::test] fn name(cx: &mut TestAppContext)`, `cx.update(gpui_kit::init)`, `cx.add_window_view(...)` gives `(Entity, &mut VisualTestContext)`.
- `simulate_click(point, Modifiers)`, `simulate_mouse_move`, `simulate_keystrokes("tab enter")`, `simulate_event(ScrollEvent | PinchEvent)`, `debug_bounds`.
- Motion in tests: `cx.executor().advance_clock(d)` and `window.simulate_next_frame(cx)`; a test has no frame loop.
- Example: `crates/sdp-app/src/views/workspace.rs`, test `cmd_enter_in_the_box_sends_once`.

## Other
- `main.rs` does not call `with_assets`. Icons by asset path (also gpui-component icons) draw blank. `svg().data(include_bytes!(…))` works without it.
