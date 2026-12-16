# parallax-voice-assistant-actions

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Siri and Shortcuts: the app's actions offered as App Shortcuts, so a person can say "Run New note in My App" or add one to a shortcut.

```rust
use parallax::AppAction;
use parallax_voice_assistant_actions::{listen, set_actions};

listen(cx)?;                                                                        // once, at launch
set_actions(&[AppAction::new(NewNote).title("New note")], cx).detach_and_log_err(cx);
```

A spoken action runs its GPUI action, with the app started if it was closed, and arrives as `OpenedBy::VoiceAssistant` with the action's name as
the page.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none |
| Libraries | none (AppIntents is the system's) |
| Native code | iPhone: `VoiceAssistantActions.swift`, App Intents whose metadata `cargo parallax` extracts into the bundle (`app_intents = true`) |
| Setup | iOS 17 or later; Siri phrases appear after the app has run once and called `set_actions` |
| Other targets | `Error::NotAvailable`: Android (its assistant takes the shortcuts of `parallax-app-icon`), the Mac, Windows, Linux and the web |

## Compatibility

| parallax-voice-assistant-actions | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
