# Part of the phone and the PC: service crates, surfaces, ship

Up: [SKILL.md](../SKILL.md) · See also: [start](start.md), [guide](../../../guide/phone-and-pc.md), [surfaces](../../../guide/os-surfaces.md), [ready-made parts](../../../guide/ready-made-parts.md), [ship](../../../guide/start-translate-publish.md)

**One crate per thing the OS offers**, each a plugin on the same line as `parallax` (`parallax-notifications = "0.10"`),
each answering `Task<Result<_, Error>>` and `Error::NotAvailable` where the OS has none. Never write Swift or Kotlin
for these. Pick by task:

| The app should | Add |
|---|---|
| notify, schedule, reply, badge; hear a push | `parallax-notifications`, `parallax-push-notifications` (both ask `parallax-permissions`) |
| work or follow the person while closed | `parallax-background-tasks`, `-long-running-tasks`, `-location`, `-background-location` |
| be in the share sheet, Siri, Spotlight, the icon's long press | `-receive-shared-content`, `-voice-assistant-actions`, `-system-search`, `-app-icon` |
| sign in, charge, ask for a rating, check the person | `-web-sign-in`, `-device-account-sign-in`, `-in-app-purchases`, `-store-review`, `-biometric-unlock` |
| show on the lock screen, Dynamic Island or home screen | `-live-activities`, `-home-screen-widgets` (parts: `-os-surfaces`) |
| live in the tray, start at login, update itself, hear a global shortcut | `-tray-icon`, `-desktop-app-lifecycle`, `-desktop-app-updater`, `-global-keyboard-shortcuts`, `-media-keys` |
| keep settings and secrets, know the device | `-app-storage`, `-device-and-network-info`; also `-screen-control`, `-print` |

**One way in.** Whatever opens the app arrives in `parallax::on_app_opened(cx, |opened, cx| ..)`, set once in `launch`:
`opened.by` (`OpenedBy::Link`, `Notification`, `IconAction`, `SharedContent`, `Widget`, ..), `opened.page`, `opened.payload`.
A thing the person does from outside the window is `AppAction::new(MyAction).title("..").icon("..")`; the OS gets its name and
the app runs the action ([app-opened.md](../../../docs/app-opened.md)).

**Keep `launch` and the window apart**: a push or a task starts the app with no window. `launch(cx)` sets up globals and
listeners; `open_window(cx)` opens the window: `android_main!(launch, open_window)`, `parallax::app` does it elsewhere
([run-without-a-window.md](../../../docs/run-without-a-window.md)). Every crate with events has a `listen(cx)` or
`init(cx)`: call it in `launch`, not in a view.

**Surfaces from Rust.** Live Activities and widgets are a `Surface` tree (`column`, `row`, `text`, `symbol`, `timer`,
`progress`, `image`; `.button(AppAction)`), never SwiftUI. `live::start(kind, &ActivityContent, push)`, then `update`
and `end`. A widget is `[[widgets]]` in `parallax.toml`, `widgets::register_widget(cx, id, |family, at, cx| ..)`, and
`widgets::reload(cx, id, &WidgetTimeline::default())`. `[[controls]]` are Control Center and quick-settings buttons.
Example: [services-demo](../../../examples/services-demo/src/lib.rs).

**Ready-made parts**, each its own crate with `init(cx)`: `parallax-data-table`, `-charts`, `-command-palette`, `-dock-panels`,
`-code-editor`, `-rich-text`, `-diff-viewer`; the tree is `parallax::widgets::tree`. Code colours need the `tree-sitter` (plus a
language) or `syntect` feature.

**Ship.** `cargo parallax new <name>` (an app; `new --plugin <name>` a plugin); `cargo parallax doctor` lists missing tools with the fix ([cli-doctor.md](../../../docs/cli-doctor.md)); languages are features
(`language-de`, `all-languages`) and `Language::choose`; `cargo parallax package windows|linux|macos`;
`cargo parallax publish play|app-store|microsoft-store|flathub [--public] [--dry-run]` with keys from the environment
([publishing.md](../../../docs/publishing.md)).
