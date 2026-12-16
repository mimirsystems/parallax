# Accessibility

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** some people use your app with their ears, a keyboard or one switch. Parallax's widgets already speak to
those tools on every platform; for your own widgets, you tell them two things: what it is and what it's called.

## The story

A screen reader can't see your app. It asks the system "what is here?" and reads out the answer. A web page or a
native button answers by itself. A painted app, like any made with GPUI, is only coloured pixels to it: silence.

So next to the picture, Parallax keeps a second version of your app in plain words. *Button, "Delete". Switch,
"Wi-Fi", on.* The screen readers of Android, iOS, the desktops and browsers read that. When someone double-taps the
words, the real button is pressed.

It helps more people than you'd think: anyone with a broken arm, a broken trackpad or a bright window behind them.
Automated tests and AI agents that drive apps read the same words.

## Who reads it

Every element with an id and a role is in that second version, an AccessKit tree.

| Target | Adapter |
|---|---|
| Android | AccessKit's Android adapter, ported (TalkBack, Switch Access) |
| iOS | `accesskit_ios`, ported to objc2 0.6 in `parallax-ios` (VoiceOver) |
| Web | a hidden ARIA DOM over the canvas (`parallax-web`), after Flutter's web semantics |
| macOS, Windows, Linux | AccessKit's adapters |

## In your own widgets

Parallax's widgets set their own roles, states and actions. For your own elements:

```rust
div().id("status").role(Role::Status).aria_live(Live::Polite).aria_label("Saved 3 times").child("Saved 3 times")
```

| Call | Does |
|---|---|
| `.role(Role::…)`, `.aria_label(text)` | name an element |
| `.aria_live(Live::Polite \| Live::Assertive)` | read text that changes in place |
| `window.announce(message, Assertiveness::Polite, cx)` | a one-off message |
| `Widget::accessibility_label(text)` | a widget's name |
| `.tab_index(0)`, `.focus_visible(..)` | reachable by keyboard, and you can see where you are |
| `.on_a11y_action(Action::Click, ..)` | what "double-tap" does, when a click alone isn't it ([example](make-a-widget.md)) |

Scroll containers with an id and a role report their scroll position and take scroll actions from the reader.
Text size follows the OS text scale on Android, iOS and the web. Native views appear in the tree as a placeholder
node or a grafted tree.

Reference: [core](../docs/a11y-core.md), [Android](../docs/android-a11y.md), [iOS](../docs/ios-a11y.md),
[web](../docs/web-a11y.md), [desktop](../docs/desktop-a11y.md).

Next: [API stability](stability.md). Up: [Platforms](platforms.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
