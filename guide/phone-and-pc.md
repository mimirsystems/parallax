# Your app, part of the phone and the PC

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** an app is more than its window. People expect it in the share sheet, on the lock screen, in the tray, in
search, and awake when a push arrives. Each of those is one small crate you add; whatever opens your app reaches one
function, and the app can start with no window at all.

## The story

On a phone the app is a guest in the person's day. A notification brings them back, a long press on the icon offers a
shortcut, Siri says a command, a friend shares a link into it. On a PC it sits in the tray, starts at login, answers a
global shortcut. Each system does these in its own way, with its own Swift, Kotlin or Win32.

Parallax gives each its own crate, all on the same shape: a few functions that answer a `Task<Result<_, Error>>`, an
`Error::NotAvailable` where the system has no such thing, and the permission asked by the crate that needs it. Whatever
comes back from outside, a tapped notification, a link, a widget button, a shared photo, is **one event**, `AppOpened`.

## One way in

```rust
parallax::on_app_opened(cx, |opened, cx| match opened.page.as_deref() {
    Some(page) => show_page(page, cx),
    None => show_home(cx), // `opened.by` says what opened it: Link, Notification, Widget, ...
});

// A thing the person can do from outside the window, written once.
let new_note = AppAction::new(NewNote).title("New note").icon("plus");
```

Call `on_app_opened` once, in `launch`: events that came first wait for it. An `AppAction` is a GPUI action with a title
and an icon; icon actions, Siri, notification buttons and widget buttons take the same value and run the same action
([app-opened.md](../docs/app-opened.md)).

## Without a window

A push, a background task or a location change can start the app while nothing is on screen. Keep setup and window apart:

```rust
fn launch(cx: &mut App) { /* globals, listeners, on_app_opened */ }
fn open_window(cx: &mut App) { parallax::open_app_window(cx, "My app", Home::new); }

parallax::android_main!(launch, open_window); // iPhone and desktop: parallax::app does the same
```

`launch` runs once per process, even in the background; `open_window` runs when the person opens the app
([run-without-a-window.md](../docs/run-without-a-window.md)).

## The crates

Add the ones you need (`parallax-notifications = "0.10"`, beside `parallax = "0.10"`); each is a plugin on the facade.
Where a crate does nothing, it answers `NotAvailable`; it never fails the build.

| Crate | What it does | It adds to your app | Works on |
|---|---|---|---|
| `parallax-permissions` | one `PermissionAnswer` for every "may the app", and `open_settings` | nothing itself | iPhone, Android |
| `parallax-notifications` | show, schedule, buttons, reply, badge | `AppOpened` by `Notification` | iPhone, Android, Mac, Windows, Linux (now only) |
| `parallax-push-notifications` | the device token, messages, silent pushes | Firebase or APNs set-up | iPhone, Mac, Android |
| `parallax-push-sender` | send a push from your server to those devices | nothing in the app; on your server | on your server |
| `parallax-background-tasks` | a refresh or overnight job the OS runs | a run with no window | iPhone, Mac, Android |
| `parallax-long-running-tasks` | a job that goes on closed, progress shown by the OS | a service or a task id | iPhone (iOS 26), Android |
| `parallax-location` | where the device is, once or while open | location reasons | iPhone, Mac, Android, Windows, Linux |
| `parallax-background-location` | follow the person when closed | a foreground service, Play's review | iPhone, Android |
| `parallax-app-icon` | long-press actions, badge, progress on the icon | `AppOpened` by `IconAction` | iPhone, Android, Mac, Windows |
| `parallax-receive-shared-content` | your app in the share sheet | a share extension, intent filters | iPhone, Android |
| `parallax-voice-assistant-actions` | Siri and Shortcuts run your `AppAction`s | an App Shortcut | iPhone |
| `parallax-system-search` | your content in Spotlight | `AppOpened` by `SystemSearch` | iPhone, Mac |
| `parallax-web-sign-in` | OAuth in the OS's browser, with PKCE | a link scheme | iPhone, Mac, Android, Windows, Linux |
| `parallax-device-account-sign-in` | Apple's sheet, Google's account picker | the Sign in with Apple entitlement | iPhone, Mac, Android |
| `parallax-in-app-purchases` | products, buy, what is owned | store billing | iPhone, Mac, Android |
| `parallax-store-review` | the store's own rating prompt | nothing | iPhone, Mac, Android |
| `parallax-biometric-unlock` | face, finger or the device's code | a usage text | iPhone, Mac, Android, Windows |
| `parallax-screen-control` | lock rotation, hide from screenshots, keep awake | nothing | Android, iPhone (awake), Windows, Mac |
| `parallax-print` | the OS's print dialog for a PDF | nothing | iPhone, Mac, Android |
| `parallax-app-storage` | settings, folders, secrets in the keychain | nothing | all (secrets not in a browser) |
| `parallax-device-and-network-info` | OS, model, languages, online or not | nothing | all |
| `parallax-live-activities` | lock screen and Dynamic Island, from Rust | a widget extension | iPhone, Android |
| `parallax-home-screen-widgets` | home-screen widgets and controls | `[[widgets]]`, `[[controls]]` | iPhone, Android |
| `parallax-os-surfaces` | the parts the two above share | comes with them | iPhone, Android |
| `parallax-tray-icon` | an icon, a menu, staying open with no window | nothing | Windows, Mac, Linux |
| `parallax-desktop-app-lifecycle` | one copy, start at login, window bounds, link scheme | nothing | desktops |
| `parallax-desktop-app-updater` | check, download, verify, install | signed releases | desktops |
| `parallax-global-keyboard-shortcuts` | shortcuts while another app is in front | nothing | Windows, Mac, Linux |
| `parallax-media-keys` | now playing and the media keys | nothing | iPhone, Mac, Windows, Linux |

The docs say how each works and what it was ported from: [every app](../docs/services-every-app.md),
[reaching people](../docs/services-phone.md), [working while closed](../docs/services-background.md),
[opened from outside](../docs/services-opened.md), [accounts and purchases](../docs/services-accounts.md),
[desktop](../docs/services-desktop.md). What an iPhone extension is: [ios-extensions.md](../docs/ios-extensions.md).
Surfaces drawn by the OS: [Live Activities and widgets](os-surfaces.md).

Next: [Live Activities and widgets](os-surfaces.md). Up: [Platforms](platforms.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
