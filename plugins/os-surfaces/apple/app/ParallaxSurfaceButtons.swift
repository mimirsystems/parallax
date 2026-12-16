// Moved out of parallax-live-activities' ParallaxLiveActivities.swift (its button runner), itself ported from
// 0xtlt/prismsdk crates/prism-apple-build/apple/Bridge/PrismBridge.swift @ d8dad48. Copyright (c) 2026 Prism
// contributors. MIT OR Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger: third_party/prism/PORTED.md.
//
// The app's side of surface buttons: the runner the buttons' App Intent (shared/ParallaxSurfaceAction.swift) hands
// presses to, set when the app's Rust starts listening (src/ios.rs).
#if os(iOS)
import Foundation

/// Implemented in Rust: a surface button was pressed (its `AppAction`'s name).
@_silgen_name("parallax_os_surfaces_action")
func parallaxRustSurfaceAction(_ kind: UnsafePointer<CChar>, _ action: UnsafePointer<CChar>, _ payload: UnsafePointer<CChar>)

/// Sets the button runner, then runs the presses that came before it. Again: nothing.
@_cdecl("parallax_os_surfaces_listen")
public func parallaxOsSurfacesListen() {
    guard parallaxSurfaceActionRunner == nil else { return }
    parallaxSurfaceActionRunner = { kind, action, payload in
        kind.withCString { k in action.withCString { a in payload.withCString { p in parallaxRustSurfaceAction(k, a, p) } } }
    }
    // On the next turn: the call comes from the app's Rust, which is inside GPUI's update now.
    DispatchQueue.main.async {
        for (kind, action, payload) in parallaxPendingSurfaceActions { parallaxSurfaceActionRunner?(kind, action, payload) }
        parallaxPendingSurfaceActions.removeAll()
    }
}
#endif
