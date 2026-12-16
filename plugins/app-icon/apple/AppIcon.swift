// Ported from flutter/packages packages/quick_actions/quick_actions_ios/ios/quick_actions_ios/Sources/quick_actions_ios/QuickActionsPlugin.swift
// (`setShortcutItems`, `clearShortcutItems`, the shortcut item made from a message, the shortcut that launched the app and the one
// chosen while it runs) @ d97b6c3. Copyright 2013 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Dropped: the
// Flutter plugin, registrar and Pigeon API, `ShortcutItemProviding`. Changed: GPUI owns the app and scene delegates, so the shortcut
// callbacks come through the hooks it registers for (patch 0224), as in parallax-push-notifications; the Mac's Dock badge and progress are here too; one C entry point.

import Foundation
#if canImport(UIKit)
import UIKit
import UserNotifications
#else
import AppKit
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxAppIconDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: an action was chosen (`action`, `{"id"}`).
public typealias ParallaxAppIconEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private var eventSink: ParallaxAppIconEvent?
private var held: [(String, String)] = []

private func send(_ id: String) {
  let json = "{\"id\":\"\(id)\"}"
  DispatchQueue.main.async {
    guard let eventSink else { return held.append(("action", json)) }
    "action".withCString { n in json.withCString { eventSink(n, $0) } }
  }
}

#if canImport(UIKit)
private var hooked = false

/// GPUI's backend registers these callbacks (patch 0224); `kind` numbers `AppDelegateHook`.
@_silgen_name("gpui_apple_set_app_delegate_hook")
private func setAppDelegateHook(
  _ kind: UInt32, _ function: @convention(c) (UnsafeMutableRawPointer?, UnsafeMutableRawPointer?) -> Void)

private func shortcut(_ item: UnsafeMutableRawPointer?) {
  guard let item, let item = Unmanaged<AnyObject>.fromOpaque(item).takeUnretainedValue() as? UIApplicationShortcutItem else { return }
  send(item.type)
}

/// A shortcut chosen while the app runs: the app's delegate or the scene's.
private func chosen(_ item: UnsafeMutableRawPointer?, _ completion: UnsafeMutableRawPointer?) {
  shortcut(item)
  if let completion { unsafeBitCast(completion, to: (@convention(block) (Bool) -> Void).self)(true) }
}

private func hook() {
  guard !hooked else { return }
  hooked = true
  setAppDelegateHook(3, chosen)
  // The shortcut that launched the app.
  setAppDelegateHook(4) { item, _ in shortcut(item) }
}

private func setActions(_ json: String) {
  let list = (json.data(using: .utf8).flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [[String: Any]]) ?? []
  UIApplication.shared.shortcutItems = list.compactMap { item in
    guard let id = item["id"] as? String, let title = item["title"] as? String else { return nil }
    var icon: UIApplicationShortcutIcon?
    if let name = item["icon"] as? String {
      // An image the app bundles, else the SF Symbol of that name.
      if UIImage(named: name) != nil { icon = UIApplicationShortcutIcon(templateImageName: name) }
      else if UIImage(systemName: name) != nil { icon = UIApplicationShortcutIcon(systemImageName: name) }
    }
    return UIApplicationShortcutItem(type: id, localizedTitle: title, localizedSubtitle: nil, icon: icon, userInfo: nil)
  }
}
#else
/// The Dock icon, with a bar along its foot while there is progress.
private func setProgress(_ fraction: Double?) {
  guard let fraction else {
    NSApp.dockTile.contentView = nil
    return NSApp.dockTile.display()
  }
  let size = NSApp.dockTile.size
  let view = NSImageView(frame: NSRect(origin: .zero, size: size))
  view.image = NSApp.applicationIconImage
  let bar = NSProgressIndicator(frame: NSRect(x: 4, y: 4, width: size.width - 8, height: 14))
  bar.style = .bar
  bar.isIndeterminate = false
  bar.minValue = 0
  bar.maxValue = 1
  bar.doubleValue = fraction
  view.addSubview(bar)
  NSApp.dockTile.contentView = view
  NSApp.dockTile.display()
}
#endif

/// `set_actions` (a JSON list), `set_badge` (the number) and `set_progress` (a fraction, or empty); `done` is called once.
@_cdecl("parallax_app_icon_call")
public func parallaxAppIconCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxAppIconDone
) {
  let name = String(cString: name)
  let argument = argument.map { String(cString: $0) } ?? ""
  DispatchQueue.main.async {
    func ok() { "done".withCString { done(context, $0, nil, nil) } }
    func fail(_ errorName: String, _ words: String) {
      errorName.withCString { n in words.withCString { done(context, nil, n, $0) } }
    }
    switch name {
    case "set_badge":
      let count = Int(argument) ?? 0
      #if canImport(UIKit)
      // The icon shows the number only where the person allowed badges to notifications.
      UNUserNotificationCenter.current().setBadgeCount(count)
      #else
      NSApp.dockTile.badgeLabel = count == 0 ? nil : String(count)
      #endif
      ok()
    #if canImport(UIKit)
    case "set_actions":
      hook()
      setActions(argument)
      ok()
    case "set_progress":
      fail("unsupported", "the iPhone has no progress on its icon")
    #else
    case "set_progress":
      setProgress(Double(argument))
      ok()
    case "set_actions":
      fail("unsupported", "the Mac's Dock menu is set by GPUI")
    #endif
    default:
      fail("failed", "unknown call")
    }
  }
}

/// Starts the stream of chosen actions; `event` is called on the main thread, with what came before first.
@_cdecl("parallax_app_icon_watch")
public func parallaxAppIconWatch(_ event: @escaping ParallaxAppIconEvent) {
  DispatchQueue.main.async {
    eventSink = event
    #if canImport(UIKit)
    hook()
    #endif
    for (name, json) in held { name.withCString { n in json.withCString { event(n, $0) } } }
    held = []
  }
}
