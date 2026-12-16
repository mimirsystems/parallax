# Opened from outside: shares, Siri, search and files

The 0.10 crates that let the OS open the app with something: another app's share, a voice command, a search result, a file
the person tapped. Each is a plugin on the facade ([plugins.md](plugins.md)); what they hear arrives through
[`on_app_opened`](app-opened.md) as an `AppOpened` with its `OpenedBy`. A target without the thing never delivers it.
Others: [services-phone.md](services-phone.md), [services-background.md](services-background.md).

## Receive shared content

[parallax-receive-shared-content](../plugins/receive-shared-content/): your app in the share sheet. `shared_items(&opened)` reads the
`AppOpened { by: SharedContent }`: a `Vec<SharedItem>` (`kind`, `value`, `mime_type`, `name`, `size`); a text or link is its `value`, a
picture, video, sound or file is the path of a copy the app owns (kept a day).

- Android: two intent filters on an `<activity-alias>` of `ParallaxActivity` (`SEND`, `SEND_MULTIPLE`, any type). The Activity asks
  the plugin's `ShareIntentReader` ([ShareIntentReader.kt](../plugins/receive-shared-content/android/kotlin/io/github/xuckless/parallax/share/ShareIntentReader.kt),
  ported from expo-sharing's `ResolvingShareIntentDataParser.kt`) of the intent ([app-opened.md](app-opened.md)); it copies each stream
  into the cache and answers JSON. A shared web link is a `url` item; its headers are not fetched.
- iPhone: a share extension, declared as `kind = "share"` ([ios-extensions.md](ios-extensions.md)), ported from expo-sharing's
  `ShareIntoViewController.swift` ([extension](../plugins/receive-shared-content/apple/extension/)). It copies what is shared into an App
  Group (`group.<app id>`, `$(PARALLAX_APP_ID)`), writes the items as JSON, and opens the app at `<app id>://parallax-opened/shared_content`; the
  app's id is also a link scheme of the app. `listen(cx)` at launch gives the facade the reader of that JSON (`set_payload_reader`), so the
  link arrives as `AppOpened { by: SharedContent }` with the payload, like Android's. The extension opens the app through the responder chain
  (`UIApplication.open`), which Apple discourages and apps use; the owner may want it reviewed.
- The Mac, Windows, Linux and the web: nothing arrives. Ledger: [expo](../third_party/expo/PORTED.md).

## Voice assistant actions

[parallax-voice-assistant-actions](../plugins/voice-assistant-actions/): `set_actions(&[AppAction], cx)` offers the app's actions to Siri and
Shortcuts, `listen(cx)` runs the one the person says and delivers `AppOpened { by: VoiceAssistant, page: <action name> }`.

- iPhone: one App Shortcut, `Run <action> in <app>`, over an `AppEntity` per action ([VoiceAssistantActions.swift](../plugins/voice-assistant-actions/apple/VoiceAssistantActions.swift)).
  Phrases in an App Shortcut are fixed when the app is built, so the actions are the entity in the phrase, not one phrase each; the list is kept in
  the app's defaults, where iOS reads it when the app has not run yet. The intent's metadata is extracted into the bundle (`app_intents = true`,
  [plugins-apple.md](plugins-apple.md)).
- Android, the Mac, Windows, Linux and the web answer `NotAvailable`. Android's Assistant reaches the long-press shortcuts of
  [parallax-app-icon](../plugins/app-icon/README.md); App Actions need capabilities fixed in `shortcuts.xml` at build time and are not here.

## System search

[parallax-system-search](../plugins/system-search/): `index(&[SearchItem], cx)`, `remove(&[ids], cx)` and `remove_all(cx)` keep what the app has in Core
Spotlight; `listen(cx)` delivers a tapped result as `AppOpened { by: SystemSearch, page: <item id> }`.

- iPhone and Mac: `CSSearchableIndex` ([SystemSearch.swift](../plugins/system-search/apple/SystemSearch.swift)). The tap is an `NSUserActivity` of type
  `CSSearchableItemActionType`, which GPUI used to ignore; patch [0225](../patches/0225-apple-user-activity-hook.patch) gives it to a registered function
  (the hooks of patch [0224](../patches/0224-apple-app-delegate-hooks.patch)).
- Android answers `NotAvailable`. AppSearch is private to the app unless a launcher is allowed to read it (`setPubliclyVisibleSchema`, Android 15 and
  later, by signature), so indexing into it would find nothing outside the app. The owner decides whether to publish dynamic shortcuts instead.
- Windows, Linux and the web answer `NotAvailable`.

## The app's file types

Not a crate: `[[app.file_types]]` in `parallax.toml`, written for each target by `cargo parallax`, and the facade's `OpenedBy::File`. What is
written, what arrives and dragging files out: [cli-file-types.md](cli-file-types.md).

---
*Last updated: 2026-12-16 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
