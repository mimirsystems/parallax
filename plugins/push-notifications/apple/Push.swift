// Ported from Choochmeque/tauri-plugin-notifications ios/Sources/AppDelegateSwizzler.swift (`swizzlePushCallbacks`, `PushForwarder`)
// and NotificationPlugin.swift (`registerForPushNotifications`, `handlePushTokenReceived`) @ c542e20, Copyright (c) 2025 Vladimir
// Pankratov (MIT, third_party/tauri-notifications/LICENSE), and from Prism's crates/prism-apple-build/apple/Bridge/PrismPush.swift
// (`prismPushJSON`, `prismHex`, the macOS callbacks) @ d8dad48, Copyright (c) 2026 Prism contributors (MIT, third_party/prism/LICENSE).
// Dropped: the Tauri plugin and events, the run-time method swizzling (patch 0224 gives GPUI's delegates hooks), the token timeout timer, Prism's Rust delegate hooks, Live Activity tokens (the
// live-activities crate's), watchOS and tvOS. Changed: the app's delegate is GPUI's, which calls the three APNs
// callbacks through registered hooks; the iPhone and the Mac share the code (AppKit's delegate has the same names);
// one C entry point with a callback.

import Foundation
#if canImport(UIKit)
import UIKit
typealias PushApplication = UIApplication
#else
import AppKit
typealias PushApplication = NSApplication
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxPushDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: a token, a message, a failure.
public typealias ParallaxPushEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private var eventSink: ParallaxPushEvent?
private var lastToken: String?
/// Each waiter carries its own id: a timeout answers only its own register call, never a later one.
private var waiting: [(id: UUID, finish: (String?, String?) -> Void)] = []
private var hooked = false  // the hooks are set

private func sendNow(_ name: String, _ json: [String: Any]) {
  guard let eventSink,
    let data = try? JSONSerialization.data(withJSONObject: json),
    let text = String(data: data, encoding: .utf8)
  else { return }
  name.withCString { n in text.withCString { eventSink(n, $0) } }
}

private func send(_ name: String, _ json: [String: Any]) {
  DispatchQueue.main.async { sendNow(name, json) }
}

private func hex(_ data: Data) -> String { data.map { String(format: "%02x", $0) }.joined() }

private func tokenJSON(_ token: String) -> String { "{\"service\":\"apns\",\"token\":\"\(token)\"}" }

/// A push's userInfo: `title`, `body` (from `aps.alert`), `link`, `silent`, and the other top-level keys in `data` (Prism's
/// `prismPushJSON`).
private func payload(_ info: [AnyHashable: Any]) -> [String: Any] {
  var out: [String: Any] = [:]
  var data: [String: Any] = [:]
  for (key, value) in info {
    guard let key = key as? String, key != "aps" else { continue }
    if key == "link", let link = value as? String { out["link"] = link } else { data[key] = String(describing: value) }
  }
  if let aps = info["aps"] as? [String: Any] {
    if let alert = aps["alert"] as? [String: Any] {
      for k in ["title", "body"] { if let v = alert[k] as? String { out[k] = v } }
    } else if let alert = aps["alert"] as? String {
      out["body"] = alert
    }
    if (aps["content-available"] as? NSNumber)?.intValue == 1, out["title"] == nil, out["body"] == nil {
      out["silent"] = true
    }
  }
  out["data"] = data
  return out
}

/// GPUI's backend registers these callbacks (patch 0224); `kind` numbers `AppDelegateHook`.
@_silgen_name("gpui_apple_set_app_delegate_hook")
private func setAppDelegateHook(
  _ kind: UInt32, _ function: @convention(c) (UnsafeMutableRawPointer?, UnsafeMutableRawPointer?) -> Void)

private func object(_ pointer: UnsafeMutableRawPointer?) -> AnyObject? {
  pointer.map { Unmanaged<AnyObject>.fromOpaque($0).takeUnretainedValue() }
}

private func didRegister(_ token: UnsafeMutableRawPointer?, _: UnsafeMutableRawPointer?) {
  guard let data = object(token) as? Data else { return }
  let token = hex(data)
  lastToken = token
  DispatchQueue.main.async {
    let done = waiting.map(\.finish)
    waiting = []
    done.forEach { $0(nil, tokenJSON(token)) }
    sendNow("token", ["service": "apns", "token": token])
  }
}

private func didFail(_ error: UnsafeMutableRawPointer?, _: UnsafeMutableRawPointer?) {
  let words = (object(error) as? Error)?.localizedDescription ?? "registration failed"
  DispatchQueue.main.async {
    let done = waiting.map(\.finish)
    waiting = []
    done.forEach { $0("failed", words) }
    sendNow("failed", ["words": words])
  }
}

private func didReceive(_ info: UnsafeMutableRawPointer?, _ completion: UnsafeMutableRawPointer?) {
  if let info = object(info) as? [AnyHashable: Any] { send("message", payload(info)) }
  #if canImport(UIKit)
  // Work longer than a moment is `parallax-background-tasks`'.
  if let completion {
    unsafeBitCast(completion, to: (@convention(block) (UInt) -> Void).self)(UIBackgroundFetchResult.newData.rawValue)
  }
  #endif
}

private func hookDelegate() {
  guard !hooked else { return }
  hooked = true
  setAppDelegateHook(0, didRegister)
  setAppDelegateHook(1, didFail)
  setAppDelegateHook(2, didReceive)
}

/// `register` (answers the first token as JSON) and `unregister`; `done` is called once, on the main thread.
@_cdecl("parallax_push_notifications_call")
public func parallaxPushNotificationsCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxPushDone
) {
  let name = String(cString: name)
  let finish: (String?, String?) -> Void = { errorName, text in
    DispatchQueue.main.async {
      guard let errorName else { return (text ?? "").withCString { done(context, $0, nil, nil) } }
      errorName.withCString { n in (text ?? "").withCString { done(context, nil, n, $0) } }
    }
  }
  DispatchQueue.main.async {
    switch name {
    case "register":
      guard Bundle.main.bundleIdentifier != nil else { return finish("not_configured", "push needs a bundled app") }
      hookDelegate()
      if let lastToken { return finish(nil, tokenJSON(lastToken)) }
      let id = UUID()
      waiting.append((id: id, finish: finish))
      PushApplication.shared.registerForRemoteNotifications()
      // No answer in ten seconds: no entitlement, no network, or a simulator without an account.
      // Only this waiter times out; a later register keeps its own ten seconds.
      DispatchQueue.main.asyncAfter(deadline: .now() + 10) {
        guard let at = waiting.firstIndex(where: { $0.id == id }) else { return }
        let stuck = waiting.remove(at: at).finish
        stuck("not_configured", "APNs gave no token: is the push entitlement set?")
      }
    case "unregister":
      lastToken = nil
      // A register still waiting will never get its token now.
      let stuck = waiting.map(\.finish)
      waiting = []
      stuck.forEach { $0("failed", "unregistered") }
      PushApplication.shared.unregisterForRemoteNotifications()
      finish(nil, "done")
    default:
      finish("failed", "unknown call")
    }
  }
}

/// Starts the stream of tokens and pushes; `event` is called on the main thread.
@_cdecl("parallax_push_notifications_watch")
public func parallaxPushNotificationsWatch(_ event: @escaping ParallaxPushEvent) {
  eventSink = event
  DispatchQueue.main.async { hookDelegate() }
}
