// Follows GPUI's gpui_platform_macos/src/system_notifications.rs (Apache-2.0; the same UserNotifications calls, here
// for the iPhone, which GPUI has none for) and Choochmeque/tauri-plugin-notifications ios/Sources/NotificationHandler.swift,
// NotificationManager.swift and NotificationPlugin.swift (`requestPermissions`, `checkPermissions`, the trigger kinds,
// categories and text input actions, `willPresent` and `didReceive`) @ c542e20. Copyright (c) 2025 Vladimir Pankratov. MIT,
// see third_party/tauri-notifications/LICENSE. Dropped: the Tauri plugin and its channels, attachments, groups, sounds,
// the stored actions, the app delegate swizzle. Changed: one C entry point with a callback; the delegate is set only on the
// iPhone (on the Mac GPUI owns it); a scheduled one is a time interval or a date.

import Foundation
import UserNotifications
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxNotificationsDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: something the person did.
public typealias ParallaxNotificationsEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private var eventSink: ParallaxNotificationsEvent?
private let replyActionId = "parallax.reply"

private func send(_ name: String, _ json: [String: Any]) {
  DispatchQueue.main.async { sendNow(name, json) }
}

private func sendNow(_ name: String, _ json: [String: Any]) {
  guard let eventSink,
    let data = try? JSONSerialization.data(withJSONObject: json),
    let text = String(data: data, encoding: .utf8)
  else { return }
  name.withCString { n in text.withCString { eventSink(n, $0) } }
}

/// Hears the person: a tap, a button, a reply. The iPhone only: on the Mac GPUI's delegate hears them.
private final class Delegate: NSObject, UNUserNotificationCenterDelegate {
  func userNotificationCenter(
    _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
    withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
  ) {
    completionHandler([.banner, .list, .sound, .badge])
  }

  func userNotificationCenter(
    _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
    withCompletionHandler completionHandler: @escaping () -> Void
  ) {
    let id = response.notification.request.identifier
    switch response.actionIdentifier {
    case UNNotificationDefaultActionIdentifier:
      // A push may carry the page to open (`link`).
      var tapped: [String: Any] = ["id": id]
      if let link = response.notification.request.content.userInfo["link"] as? String { tapped["link"] = link }
      send("tapped", tapped)
    case UNNotificationDismissActionIdentifier: break
    case replyActionId:
      let text = (response as? UNTextInputNotificationResponse)?.userText ?? ""
      send("reply", ["id": id, "text": text])
    default: send("action", ["id": id, "action": response.actionIdentifier])
    }
    completionHandler()
  }
}

private let delegate = Delegate()

private func word(_ status: UNAuthorizationStatus) -> String {
  switch status {
  case .notDetermined: return "not_asked"
  case .denied: return "blocked"
  case .provisional: return "provisional"
  default: return "allowed"
  }
}

/// A category holding the notification's buttons, registered next to the ones already there.
private func category(for json: [String: Any], center: UNUserNotificationCenter, then: @escaping (String?) -> Void) {
  let buttons = (json["buttons"] as? [[String: Any]]) ?? []
  let reply = json["reply"] as? String
  if buttons.isEmpty && reply == nil { return then(nil) }
  var actions = buttons.compactMap { button -> UNNotificationAction? in
    guard let id = button["id"] as? String, let title = button["title"] as? String else { return nil }
    return UNNotificationAction(identifier: id, title: title, options: [])
  }
  if let reply {
    actions.append(
      UNTextInputNotificationAction(identifier: replyActionId, title: reply, options: [], textInputButtonTitle: "Send", textInputPlaceholder: ""))
  }
  let id = "parallax." + actions.map { $0.identifier }.joined(separator: ",")
  center.getNotificationCategories { existing in
    var all = existing.filter { $0.identifier != id }
    all.insert(UNNotificationCategory(identifier: id, actions: actions, intentIdentifiers: [], options: []))
    center.setNotificationCategories(all)
    then(id)
  }
}

private func trigger(_ json: [String: Any]) -> UNNotificationTrigger? {
  if let at = json["at"] as? Double {
    let seconds = at / 1000 - Date().timeIntervalSince1970
    return UNTimeIntervalNotificationTrigger(timeInterval: max(1, seconds), repeats: false)
  }
  if let every = json["every"] as? Double {
    // Apple repeats a time interval only from a minute.
    return UNTimeIntervalNotificationTrigger(timeInterval: max(60, every / 1000), repeats: true)
  }
  return nil
}

private func show(_ json: [String: Any], _ finish: @escaping (String?, String?) -> Void) {
  let center = UNUserNotificationCenter.current()
  center.getNotificationSettings { settings in
    guard word(settings.authorizationStatus) != "blocked", settings.authorizationStatus != .notDetermined else {
      return finish("not_allowed", "the person has not allowed notifications")
    }
    category(for: json, center: center) { categoryId in
      let content = UNMutableNotificationContent()
      content.title = json["title"] as? String ?? ""
      content.body = json["body"] as? String ?? ""
      content.sound = .default
      if let categoryId { content.categoryIdentifier = categoryId }
      let request = UNNotificationRequest(
        identifier: json["id"] as? String ?? UUID().uuidString, content: content, trigger: trigger(json))
      center.add(request) { error in
        if let error { finish("failed", error.localizedDescription) } else { finish(nil, "done") }
      }
    }
  }
}

private func setBadge(_ count: Int, _ finish: @escaping (String?, String?) -> Void) {
  #if canImport(UIKit)
  if #available(iOS 16.0, *) {
    UNUserNotificationCenter.current().setBadgeCount(count) { error in
      if let error { finish("failed", error.localizedDescription) } else { finish(nil, "done") }
    }
  } else {
    DispatchQueue.main.async {
      UIApplication.shared.applicationIconBadgeNumber = count
      finish(nil, "done")
    }
  }
  #else
  DispatchQueue.main.async {
    NSApp.dockTile.badgeLabel = count == 0 ? nil : String(count)
    finish(nil, "done")
  }
  #endif
}

/// `show` (argument: the notification as JSON), `cancel` (the id), `permission`, `ask_permission` and `set_badge` (the number);
/// `done` is called once.
@_cdecl("parallax_notifications_call")
public func parallaxNotificationsCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxNotificationsDone
) {
  let name = String(cString: name)
  let argument = argument.map { String(cString: $0) } ?? ""
  let finish: (String?, String?) -> Void = { errorName, text in
    DispatchQueue.main.async {
      guard let errorName else { return (text ?? "").withCString { done(context, $0, nil, nil) } }
      errorName.withCString { n in (text ?? "").withCString { done(context, nil, n, $0) } }
    }
  }
  let center = UNUserNotificationCenter.current()
  switch name {
  case "show":
    guard let data = argument.data(using: .utf8), let json = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
    else { return finish("failed", "the notification was not understood") }
    show(json, finish)
  case "cancel":
    center.removePendingNotificationRequests(withIdentifiers: [argument])
    center.removeDeliveredNotifications(withIdentifiers: [argument])
    finish(nil, "done")
  case "permission":
    center.getNotificationSettings { finish(nil, word($0.authorizationStatus)) }
  case "ask_permission":
    center.getNotificationSettings { settings in
      guard settings.authorizationStatus == .notDetermined || settings.authorizationStatus == .provisional else {
        return finish(nil, word(settings.authorizationStatus))
      }
      center.requestAuthorization(options: [.alert, .sound, .badge]) { granted, error in
        if let error { finish("failed", error.localizedDescription) } else { finish(nil, granted ? "allowed" : "blocked") }
      }
    }
  case "set_badge":
    setBadge(Int(argument) ?? 0, finish)
  default:
    finish("failed", "unknown call")
  }
}

/// Starts hearing the person; `event` is called on the main thread, with what was held since launch first.
@_cdecl("parallax_notifications_watch")
public func parallaxNotificationsWatch(_ event: @escaping ParallaxNotificationsEvent) {
  eventSink = event
  #if canImport(UIKit)
  UNUserNotificationCenter.current().delegate = delegate
  #endif
}
