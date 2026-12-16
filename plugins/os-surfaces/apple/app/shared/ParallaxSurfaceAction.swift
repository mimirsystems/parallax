// Ported from 0xtlt/prismsdk crates/prism-apple-build/apple/Shared/PrismWidgetAction.swift @ d8dad48.
// Copyright (c) 2026 Prism contributors. MIT OR Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger:
// third_party/prism/PORTED.md. Parallax changes: names; dropped the App Group queue of actions the extension could not
// run (a LiveActivityIntent's `perform()` runs in the app's process, which iOS launches in the background when it is
// not running, so the extension never runs one); added: presses held until the app's Rust side is ready.
//
// A surface button's App Intent (an `AppAction`): a Live Activity's `Button(intent:)` runs it. Compiled into the app
// and into the extension: WidgetKit archives the intent in the extension, and because it is a LiveActivityIntent the
// app also declares, iOS runs `perform()` in the app, where the app's Rust code dispatches the action.
import AppIntents
import Foundation

/// Set by the app's side (ParallaxSurfaceButtons.swift): hands an action to Rust. Nil in the extension, and in the app
/// until its Rust side listens for buttons.
var parallaxSurfaceActionRunner: ((String, String, String) -> Void)?

/// Presses that came before the runner was set (iOS may run the intent before the app's launch reaches `init`); the
/// app's side runs them once it sets it. Main thread.
var parallaxPendingSurfaceActions: [(String, String, String)] = []

#if os(iOS)
/// The intent of every surface button: which surface, which action, its payload. Not offered in Shortcuts or
/// Spotlight.
struct ParallaxSurfaceActionIntent: LiveActivityIntent {
    static var title: LocalizedStringResource = "Surface action"
    static var isDiscoverable: Bool = false

    @Parameter(title: "Surface") var kind: String
    @Parameter(title: "Action") var action: String
    @Parameter(title: "Payload") var payload: String

    init() {}

    init(kind: String, action: String, payload: String) {
        self.kind = kind
        self.action = action
        self.payload = payload
    }

    @MainActor
    func perform() async throws -> some IntentResult {
        switch parallaxSurfaceActionRunner {
        case .some(let run): run(kind, action, payload)
        case .none: parallaxPendingSurfaceActions.append((kind, action, payload))
        }
        return .result()
    }
}

/// A control's button that brings the app to the front too (`opens_app = true`): the same press, an intent iOS runs in
/// the app after opening it.
struct ParallaxOpenAppActionIntent: AppIntent {
    static var title: LocalizedStringResource = "Open and run action"
    static var isDiscoverable: Bool = false
    static var openAppWhenRun: Bool = true

    @Parameter(title: "Control") var kind: String
    @Parameter(title: "Action") var action: String
    @Parameter(title: "Payload") var payload: String

    init() {}

    init(kind: String, action: String, payload: String) {
        self.kind = kind
        self.action = action
        self.payload = payload
    }

    @MainActor
    func perform() async throws -> some IntentResult {
        switch parallaxSurfaceActionRunner {
        case .some(let run): run(kind, action, payload)
        case .none: parallaxPendingSurfaceActions.append((kind, action, payload))
        }
        return .result()
    }
}
#endif
