# The app's own file types

`[[app.file_types]]` in `parallax.toml` says which files the app opens. A file the person opens with the app (from the Files app, a file
manager, a mail attachment) arrives as `AppOpened { by: File, page: <the file's path> }` ([app-opened.md](app-opened.md)), with the app
started if it was closed. Source: [file_types.rs](../crates/cli/src/file_types.rs).

```toml
[[app.file_types]]
name = "Note"
extensions = ["note"]            # no dot, letters and digits; at least one of extensions and mime_types
mime_types = ["application/x-note"]
editor = false                   # true: the document role "Editor", else "Viewer" (Apple)
```

| Target | What is written | What arrives |
|---|---|---|
| iPhone, Mac | `CFBundleDocumentTypes` and an exported type `<app id>.filetype.<name's letters>` (`UTExportedTypeDeclarations`) in Info.plist, conforming to `public.data`, with the extensions and MIME types as its tags | the file URL, as a link; the facade turns `file://` into the `AppOpened`, its page the decoded path. iOS copies the file into the app's `Inbox` first (`LSSupportsOpeningDocumentsInPlace` is written as `false`) |
| Android | two `VIEW` intent filters on the Activity (`content` and `file` schemes): one by MIME type, one by file name ending with any type, since a file manager often says only `octet-stream` | `ParallaxActivity` copies a `content:` document into the cache, in a directory of its own so it keeps its name, and delivers the path ([OpenedFiles.java](../crates/android/java/io/github/xuckless/parallax/OpenedFiles.java)) |
| Windows, Linux | not written: the registration is the installer's (a registry entry, a `.desktop` file with `MimeType=`), and the installer is not ours yet. A file passed on the command line is the app's own argument | nothing |

A type the system already names (`public.png`) is not for this table: it declares a new type for the app's own kinds; opening system types
needs their identifiers in `LSItemContentTypes`, which is not written yet.

**Dragging files out** is GPUI's: `div().on_drag(..).external_drag_payload(|value, _, _| Some(ExternalDragPayload::Files(..)))` starts an
operating-system drag of real files, on macOS, Windows and Wayland. iOS, Android, X11 and the web have no such drag in GPUI.

---
*Last updated: 2026-12-16 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
