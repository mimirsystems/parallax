// Ported from flutter/packages packages/quick_actions/quick_actions_ios/ios/quick_actions_ios/Sources/quick_actions_ios/QuickActionsPlugin.swift
// (`setShortcutItems`, `clearShortcutItems`, the shortcut item made from a message, the shortcut that launched the app and the one
// chosen while it runs) @ d97b6c3. Copyright 2013 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Dropped: the
// Flutter plugin, registrar and Pigeon API, `ShortcutItemProviding`. Changed: GPUI owns the app and scene delegates, so the shortcut
// callbacks are added to their classes at run time (the scene delegate's `willConnectToSession` is exchanged to see the launching
// shortcut), as parallax-push-notifications does for APNs; the Mac's Dock badge and progress are here too; one C entry point.

import Foundation
import ObjectiveC.runtime
#if canImport(UIKit)
import UIKit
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

/// The callbacks, hosted here and added to GPUI's delegate classes.
private final class Forwarder: NSObject {
  @objc func ta_application(_ application: AnyObject, _ item: UIApplicationShortcutItem, _ completion: @escaping (Bool) -> Void) {
    send(item.type)
    completion(true)
  }

  @objc func ta_windowScene(_ scene: AnyObject, _ item: UIApplicationShortcutItem, _ completion: @escaping (Bool) -> Void) {
    send(item.type)
    completion(true)
  }

  /// Swapped in over `scene:willConnectToSession:options:`: the shortcut that launched the app, then the original.
  @objc func ta_scene(_ scene: UIScene, _ session: UISceneSession, _ options: UIScene.ConnectionOptions) {
    if let item = options.shortcutItem { send(item.type) }
    self.ta_scene(scene, session, options)
  }
}

private func add(_ cls: AnyClass, _ name: String, _ ours: Selector) {
  guard let method = class_getInstanceMethod(Forwarder.self, ours), class_getInstanceMethod(cls, NSSelectorFromString(name)) == nil else { return }
  class_addMethod(cls, NSSelectorFromString(name), method_getImplementation(method), method_getTypeEncoding(method))
}

private func hook() {
  guard !hooked, let delegate = UIApplication.shared.delegate else { return }
  hooked = true
  add(type(of: delegate), "application:performActionForShortcutItem:completionHandler:", #selector(Forwarder.ta_application(_:_:_:)))
  // The scene delegate's class is named in Info.plist.
  guard let manifest = Bundle.main.object(forInfoDictionaryKey: "UIApplicationSceneManifest") as? [String: Any],
    let configurations = (manifest["UISceneConfigurations"] as? [String: Any])?["UIWindowSceneSessionRoleApplication"] as? [[String: Any]],
    let name = configurations.compactMap({ $0["UISceneDelegateClassName"] as? String }).first,
    let cls = NSClassFromString(name)
  else { return }
  add(cls, "windowScene:performActionForShortcutItem:completionHandler:", #selector(Forwarder.ta_windowScene(_:_:_:)))
  let connect = NSSelectorFromString("scene:willConnectToSession:options:")
  if let original = class_getInstanceMethod(cls, connect), let ours = class_getInstanceMethod(Forwarder.self, #selector(Forwarder.ta_scene(_:_:_:))) {
    // Add ours under its own name to the class, then exchange: `ta_scene` inside it calls the original.
    class_addMethod(cls, #selector(Forwarder.ta_scene(_:_:_:)), method_getImplementation(ours), method_getTypeEncoding(ours))
    if let added = class_getInstanceMethod(cls, #selector(Forwarder.ta_scene(_:_:_:))) { method_exchangeImplementations(original, added) }
  }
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
      UIApplication.shared.applicationIconBadgeNumber = count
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
