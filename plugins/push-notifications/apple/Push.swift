// Ported from Choochmeque/tauri-plugin-notifications ios/Sources/AppDelegateSwizzler.swift (`swizzlePushCallbacks`, `PushForwarder`)
// and NotificationPlugin.swift (`registerForPushNotifications`, `handlePushTokenReceived`) @ c542e20, Copyright (c) 2025 Vladimir
// Pankratov (MIT, third_party/tauri-notifications/LICENSE), and from Prism's crates/prism-apple-build/apple/Bridge/PrismPush.swift
// (`prismPushJSON`, `prismHex`, the macOS callbacks) @ d8dad48, Copyright (c) 2026 Prism contributors (MIT, third_party/prism/LICENSE).
// Dropped: the Tauri plugin and events, exchanging an existing method (a delegate that has one keeps it), the token timeout timer, Prism's Rust delegate hooks, Live Activity tokens (the
// live-activities crate's), watchOS and tvOS. Changed: the app's delegate is GPUI's (no hook of ours), so the three APNs
// callbacks are added to its class at run time; the iPhone and the Mac share the code (AppKit's delegate has the same names);
// one C entry point with a callback.

import Foundation
import ObjectiveC.runtime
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
private var waiting: [(String?, String?) -> Void] = []
private var swizzled = false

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

/// The three APNs callbacks, hosted here and added to (or swapped into) the app delegate's class.
private final class PushForwarder: NSObject {
  @objc func ta_didRegister(_ application: AnyObject, _ deviceToken: Data) {
    let token = hex(deviceToken)
    lastToken = token
    DispatchQueue.main.async {
      let done = waiting
      waiting = []
      done.forEach { $0(nil, tokenJSON(token)) }
      sendNow("token", ["service": "apns", "token": token])
    }
  }

  @objc func ta_didFail(_ application: AnyObject, _ error: Error) {
    DispatchQueue.main.async {
      let done = waiting
      waiting = []
      done.forEach { $0("failed", error.localizedDescription) }
      sendNow("failed", ["words": error.localizedDescription])
    }
  }

  #if canImport(UIKit)
  @objc func ta_didReceive(_ application: AnyObject, _ userInfo: [AnyHashable: Any], _ completion: @escaping (UIBackgroundFetchResult) -> Void) {
    send("message", payload(userInfo))
    // Work longer than a moment is `parallax-background-tasks`'.
    completion(.newData)
  }
  #else
  @objc func ta_didReceive(_ application: AnyObject, _ userInfo: [String: Any]) {
    send("message", payload(userInfo))
  }
  #endif
}

/// AppDelegateSwizzler.swizzle: add ours where the delegate has no such method (GPUI's has none; an app's own delegate that does is
/// left alone, as it hears the callback itself).
private func swizzle(_ cls: AnyClass, _ original: String, _ replacement: Selector) {
  guard let ours = class_getInstanceMethod(PushForwarder.self, replacement) else { return }
  let selector = NSSelectorFromString(original)
  if class_getInstanceMethod(cls, selector) == nil {
    class_addMethod(cls, selector, method_getImplementation(ours), method_getTypeEncoding(ours))
  }
}

private func hookDelegate() {
  guard !swizzled, let delegate = PushApplication.shared.delegate else { return }
  swizzled = true
  let cls: AnyClass = type(of: delegate)
  swizzle(cls, "application:didRegisterForRemoteNotificationsWithDeviceToken:", #selector(PushForwarder.ta_didRegister(_:_:)))
  swizzle(cls, "application:didFailToRegisterForRemoteNotificationsWithError:", #selector(PushForwarder.ta_didFail(_:_:)))
  #if canImport(UIKit)
  swizzle(cls, "application:didReceiveRemoteNotification:fetchCompletionHandler:", #selector(PushForwarder.ta_didReceive(_:_:_:)))
  #else
  swizzle(cls, "application:didReceiveRemoteNotification:", #selector(PushForwarder.ta_didReceive(_:_:)))
  #endif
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
      waiting.append(finish)
      PushApplication.shared.registerForRemoteNotifications()
      // No answer in ten seconds: no entitlement, no network, or a simulator without an account.
      DispatchQueue.main.asyncAfter(deadline: .now() + 10) {
        guard !waiting.isEmpty else { return }
        let stuck = waiting
        waiting = []
        stuck.forEach { $0("not_configured", "APNs gave no token: is the push entitlement set?") }
      }
    case "unregister":
      lastToken = nil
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
