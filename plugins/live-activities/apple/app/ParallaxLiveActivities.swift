// Ported from 0xtlt/prismsdk crates/prism-apple-build/apple/Bridge/PrismBridge.swift (its Live Activities part) and
// Bridge/PrismPush.swift (its Live Activity push tokens part) @ d8dad48. Copyright (c) 2026 Prism contributors. MIT OR
// Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger: third_party/prism/PORTED.md. Parallax changes: names; one
// `parallax_live_activities_init` observes activities and watches push-to-start tokens;
// dropped: tvOS and visionOS stubs (the crate's Rust answers `NotAvailable` there), notifications, widgets, background
// tasks and the rest of the bridge.
//
// The app's side of Live Activities: what the crate's Rust (src/ios.rs) calls, and what calls it back. The
// attributes and the buttons are parallax-os-surfaces'.
#if os(iOS)
import ActivityKit
import Foundation
import parallax_os_surfaces

/// Implemented in Rust: the id an activity the app did not start in this run joins the app's activities with
/// (`requested`, or a new one when 0).
@_silgen_name("parallax_live_activities_adopt")
func parallaxRustActivityAdopt(_ requested: UInt64) -> UInt64

/// Implemented in Rust: an activity's push token (`key` its id), or a push-to-start token (`key` null), in hex.
@_silgen_name("parallax_live_activities_push_token")
func parallaxRustActivityPushToken(_ key: UnsafePointer<CChar>?, _ kind: UnsafePointer<CChar>, _ hex: UnsafePointer<CChar>)

/// The app's activities by id. Main thread.
private var parallaxActivities: [String: Activity<ParallaxActivityAttributes>] = [:]

private func parallaxIsOver(_ activity: Activity<ParallaxActivityAttributes>) -> Bool {
    switch activity.activityState {
    case .ended, .dismissed: return true
    default: return false
    }
}

/// An activity the app does not hold yet: one a push-to-start push started, or an earlier run of the app. It keeps
/// the id of its attributes unless a live activity of this run has it, is updated and ended like the app's own, and
/// its push token is reported.
@MainActor
private func parallaxAdopt(_ activity: Activity<ParallaxActivityAttributes>) {
    guard !parallaxIsOver(activity), !parallaxActivities.values.contains(where: { $0.id == activity.id }) else { return }
    var requested = activity.attributes.id.flatMap { UInt64($0) } ?? 0
    if let held = parallaxActivities[String(requested)], !parallaxIsOver(held) { requested = 0 }
    let key = String(parallaxRustActivityAdopt(requested))
    parallaxActivities[key] = activity
    parallaxWatchActivityToken(key, activity.attributes.kind, activity)
}

private var parallaxStarted = false

/// From launch: the running activities, then each one that starts outside the app (iOS wakes the
/// app in the background when a push starts one, so the token gets to the server), and push-to-start tokens.
@_cdecl("parallax_live_activities_init")
public func parallaxLiveActivitiesInit() {
    guard !parallaxStarted else { return }
    parallaxStarted = true
    Task { @MainActor in
        for activity in Activity<ParallaxActivityAttributes>.activities { parallaxAdopt(activity) }
        for await activity in Activity<ParallaxActivityAttributes>.activityUpdates { parallaxAdopt(activity) }
    }
    if #available(iOS 17.2, *) {
        Task {
            for await data in Activity<ParallaxActivityAttributes>.pushToStartTokenUpdates {
                let hex = parallaxHex(data)
                await MainActor.run { "".withCString { kind in hex.withCString { parallaxRustActivityPushToken(nil, kind, $0) } } }
            }
        }
    }
}

private func content(_ json: UnsafePointer<CChar>, _ stale: Double) -> ActivityContent<ParallaxActivityAttributes.ContentState> {
    ActivityContent(state: .init(json: String(cString: json)),
                    staleDate: stale > 0 ? Date(timeIntervalSince1970: stale) : nil)
}

@_cdecl("parallax_live_activities_supported")
public func parallaxActivitySupported() -> Bool { ActivityAuthorizationInfo().areActivitiesEnabled }

@_cdecl("parallax_live_activities_start")
public func parallaxActivityStart(_ key: UnsafePointer<CChar>, _ kind: UnsafePointer<CChar>,
                                  _ json: UnsafePointer<CChar>, _ stale: Double, _ push: Bool) -> Bool {
    do {
        // `push`: updates come from the app's server too (needs aps-environment).
        let attributes = ParallaxActivityAttributes(kind: String(cString: kind), id: String(cString: key))
        let activity = try Activity.request(attributes: attributes,
                                            content: content(json, stale), pushType: push ? .token : nil)
        parallaxActivities[String(cString: key)] = activity
        if push { parallaxWatchActivityToken(String(cString: key), String(cString: kind), activity) }
        return true
    } catch {
        NSLog("parallax: Live Activity failed: %@", "\(error)")
        return false
    }
}

@_cdecl("parallax_live_activities_update")
public func parallaxActivityUpdate(_ key: UnsafePointer<CChar>, _ json: UnsafePointer<CChar>, _ stale: Double) {
    guard let activity = parallaxActivities[String(cString: key)] else { return }
    let c = content(json, stale)
    Task { await activity.update(c) }
}

@_cdecl("parallax_live_activities_end")
public func parallaxActivityEnd(_ key: UnsafePointer<CChar>, _ json: UnsafePointer<CChar>?, _ immediately: Bool) {
    guard let activity = parallaxActivities.removeValue(forKey: String(cString: key)) else { return }
    let c = json.map { content($0, 0) }
    Task { await activity.end(c, dismissalPolicy: immediately ? .immediate : .default) }
}

/// The live activities, as JSON for Rust's `running()`: `[{"id":"<id>","kind":"<kind>"}]`, `strdup`ed (Rust frees it).
/// An activity of an earlier run that the app does not hold yet is adopted first, so the ids can update and end it.
@_cdecl("parallax_live_activities_running")
public func parallaxActivityRunning() -> UnsafeMutablePointer<CChar>? {
    MainActor.assumeIsolated {
        for activity in Activity<ParallaxActivityAttributes>.activities { parallaxAdopt(activity) }
        let running = parallaxActivities
            .filter { !parallaxIsOver($0.value) }
            .map { ["id": $0.key, "kind": $0.value.attributes.kind] }
        let json = (try? JSONSerialization.data(withJSONObject: running)).flatMap { String(data: $0, encoding: .utf8) } ?? "[]"
        return strdup(json)
    }
}

/// Reports `activity`'s update token as `key`: the current one (an activity adopted after it started may have it
/// already), then each new one.
func parallaxWatchActivityToken(_ key: String, _ kind: String, _ activity: Activity<ParallaxActivityAttributes>) {
    Task {
        var last = activity.pushToken
        if let data = last { await parallaxReportActivityToken(key, kind, data) }
        for await data in activity.pushTokenUpdates where data != last {
            last = data
            await parallaxReportActivityToken(key, kind, data)
        }
    }
}

private func parallaxReportActivityToken(_ key: String, _ kind: String, _ data: Data) async {
    let hex = parallaxHex(data)
    await MainActor.run {
        key.withCString { key in kind.withCString { kind in hex.withCString { parallaxRustActivityPushToken(key, kind, $0) } } }
    }
}

private func parallaxHex(_ data: Data) -> String { data.map { String(format: "%02x", $0) }.joined() }
#endif
