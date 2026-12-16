# One way in, one list of actions

Up: [facade.md](facade.md) · See also: [run-without-a-window.md](run-without-a-window.md),
[android-dialogs.md](android-dialogs.md)

Whatever opens the app (a link, a tapped notification, an icon action, shared content, the tray, Siri, a widget)
reaches it as one event, and a thing the person can do from outside the window is written once.
Both live in [app_opened.rs](../crates/parallax/src/app_opened.rs).

```rust
parallax::on_app_opened(cx, |opened, cx| match opened.page.as_deref() {
    Some(page) => show_page(page, cx),
    None => show_home(cx), // `opened.by` says what opened it
});

let new_note = AppAction::new(NewNote).title("New note").icon("plus");
```

| Item | What |
|---|---|
| `AppOpened { by, page, payload }` | `by`: an `OpenedBy`; `page`: the page to show, in the app's words (a link's is the whole link); `payload`: what came with it, as the delivering crate documents. `#[non_exhaustive]`: crates build it with `AppOpened::new(by).page(..).payload(..)` |
| `OpenedBy` | `Link`, `Notification`, `IconAction`, `SharedContent`, `Tray`, `VoiceAssistant`, `Widget`, `SystemSearch`, `File`; `#[non_exhaustive]` |
| `on_app_opened(cx, handler)` | the app's one handler, set in `launch`; a second call replaces it. Events that came first are held and handed to it then |
| `deliver_app_opened(cx, opened)` | for crates that hear the OS open the app, on the main thread |
| `AppAction { action, title, icon }` | a GPUI action with what the OS shows beside it. Crates give the OS `action.name()` as its id and dispatch `action` when it is picked |

A link that starts with `parallax-notification:`, `parallax-icon-action:` or `parallax-widget:` is not a link: it is
how Android's notifications and icon actions, and a home-screen widget's tap, open the app (an `ACTION_VIEW` intent is
all an Activity hears), and becomes an `AppOpened` with `by: Notification`, `IconAction` or `Widget` and the rest as
`page` (`OPENED_BY_PREFIX`); an icon action's page is the action's name, which runs, a widget's is its kind.

An Android plugin that reads other intents (a share, a tap on a notification Firebase drew, a file opened) names an `IntentReader` in its
`application.xml` as `<meta-data android:name="parallax.intent_reader.<anything>" android:value="the.Class" />`.
[ParallaxActivity](../crates/android/java/io/github/xuckless/parallax/ParallaxActivity.java) asks each one of every intent that is not
an `ACTION_VIEW` link and delivers the first answer: `AppOpenedLink.of(by, page, payload)`, a `parallax-opened:` link that `links_opened`
turns into the `AppOpened` (`by` is `notification`, `icon_action`, `shared_content`, `tray`, `voice_assistant`, `widget`, `system_search` or `file`). A plugin that needs
an intent filter the Activity does not have declares an `<activity-alias>` with `android:targetActivity` in its `application.xml`.

On Apple an extension or a system surface that cannot hand the app its data opens it with `<the app's id>://parallax-opened/<by>`; the facade makes that an
`AppOpened` with the same `by` names, and its `payload` is what the crate's `set_payload_reader` function reads (a share's items, left in an App Group).

The handler and the held events are an app-scoped GPUI `Global`, made by the first event or handler.

A Live Activity's or widget's button ([parallax-os-surfaces](../plugins/os-surfaces/README.md)) arrives as
`by: Widget` with `page` its action's name, and the action is then dispatched, with or without a window.

## Links

Every target's links arrive through GPUI's `Platform::on_open_urls`, and the facade makes each an
`AppOpened` with `by: Link`. [`run`](../crates/parallax/src/lib.rs) holds links that come before GPUI launched
(macOS sends a cold start's link before it finished launching). On Android, `android_main!` passes the facade's hook
to the host, which hears GPUI's callback after `launch`.

Android had no links before. [ParallaxActivity](../crates/android/java/io/github/xuckless/parallax/ParallaxActivity.java)
sends an `ACTION_VIEW` intent's data at `onCreate` and `onNewIntent` (`singleTop`) as `nativeOpenUrl`. It skips a
recreated Activity and one reopened from Recents, which bring the link they were first opened with. The shell
([host.rs](../crates/android/src/host.rs), `Links`) holds links until GPUI listens. The app declares its own
`<intent-filter>` for its scheme or domain; `cargo parallax` does not write one yet.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
