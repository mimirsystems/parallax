# Text field: scrolling and the keyboard

How a [text field](widgets-text-field.md) keeps its caret in view, inside itself and above the on-screen keyboard
([text_field.rs](../crates/widgets/src/text_field.rs), [element.rs](../crates/widgets/src/text_field/element.rs)).

The text sits in a GPUI scroll view inside the field (horizontal on one line, vertical past `max_rows`), so a
wheel, a touchpad or a finger scrolls overflowing text with the platform's physics and flings, and the caret is kept
in view by asking that view to reveal it. A finger drag over overflowing text scrolls rather than selects, as in
`UITextView`, `EditText` and Flutter (an overflowing line takes horizontal drags, overflowing lines vertical ones;
the field keeps the rest: horizontal caret drags on Android); long press, double tap and handles still select. At
the text's edge the drag goes on to the scroll view around the field (patch 0111's chaining).

A focused field also asks the scroll views around it to show its caret plus Flutter's 20 px `scrollPadding`, grown
by what the on-screen keyboard covers (`window.insets().ime`): when it gains focus, on each edit, and when the
keyboard's inset changes. Fork patch [0111](../patches/0111-scroll-reveals-requested-bounds.patch) makes every
scrolling `Div` honour `Window::request_autoscroll` (the nearest first, from the next frame, then passes it
outwards). Give the scroll view room to scroll the last field above the keyboard (bottom padding of
`insets().ime.bottom`).

Tests: [tests/behaviour.rs](../crates/widgets/src/text_field/tests/behaviour.rs) (long text scrolls, scroll into view
above the keyboard) and [tests/touch_scroll.rs](../crates/widgets/src/text_field/tests/touch_scroll.rs).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
