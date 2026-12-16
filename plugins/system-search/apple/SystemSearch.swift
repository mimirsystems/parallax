// Written for Parallax, on Apple's Core Spotlight (CSSearchableIndex, CSSearchableItem, CSSearchableItemAttributeSet). A result the
// person taps opens the app with an NSUserActivity that GPUI's delegates give to a registered function (patch 0225).

import CoreSpotlight
import Foundation
import UniformTypeIdentifiers

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxSystemSearchDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: a result was tapped (`opened`, `{"id"}`).
public typealias ParallaxSystemSearchEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

/// GPUI's backend registers these callbacks (patch 0224); `kind` numbers `AppDelegateHook`.
@_silgen_name("gpui_apple_set_app_delegate_hook")
private func setAppDelegateHook(
  _ kind: UInt32, _ function: @convention(c) (UnsafeMutableRawPointer?, UnsafeMutableRawPointer?) -> Void)

private let domain = "parallax"
private var eventSink: ParallaxSystemSearchEvent?
private var held: [String] = []
private var hooked = false

private func opened(_ id: String) {
  let json = (try? JSONSerialization.data(withJSONObject: ["id": id])).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
  DispatchQueue.main.async {
    guard let eventSink else { return held.append(json) }
    "opened".withCString { n in json.withCString { eventSink(n, $0) } }
  }
}

/// A Spotlight result: its activity carries the item's identifier.
private func continued(_ activity: UnsafeMutableRawPointer?, _: UnsafeMutableRawPointer?) {
  guard let activity, let activity = Unmanaged<AnyObject>.fromOpaque(activity).takeUnretainedValue() as? NSUserActivity,
    activity.activityType == CSSearchableItemActionType,
    let id = activity.userInfo?[CSSearchableItemActivityIdentifier] as? String
  else { return }
  opened(id)
}

private func hook() {
  guard !hooked else { return }
  hooked = true
  setAppDelegateHook(5, continued)
}

private func items(_ json: String) -> [CSSearchableItem] {
  let list = (json.data(using: .utf8).flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [[String: Any]]) ?? []
  return list.compactMap { item in
    guard let id = item["id"] as? String, let title = item["title"] as? String else { return nil }
    let attributes = CSSearchableItemAttributeSet(contentType: .content)
    attributes.title = title
    attributes.contentDescription = item["description"] as? String
    attributes.keywords = item["keywords"] as? [String]
    if let path = item["thumbnail"] as? String { attributes.thumbnailURL = URL(fileURLWithPath: path) }
    return CSSearchableItem(uniqueIdentifier: id, domainIdentifier: domain, attributeSet: attributes)
  }
}

@_cdecl("parallax_system_search_call")
public func parallaxSystemSearchCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxSystemSearchDone
) {
  let name = String(cString: name)
  let argument = argument.map { String(cString: $0) } ?? ""
  func finish(_ error: Error?) {
    DispatchQueue.main.async {
      guard let error else { return "done".withCString { done(context, $0, nil, nil) } }
      "failed".withCString { n in error.localizedDescription.withCString { done(context, nil, n, $0) } }
    }
  }
  guard CSSearchableIndex.isIndexingAvailable() else {
    return "unsupported".withCString { n in "Spotlight indexing is not available here".withCString { done(context, nil, n, $0) } }
  }
  let index = CSSearchableIndex.default()
  switch name {
  case "index": index.indexSearchableItems(items(argument), completionHandler: finish)
  case "remove":
    let ids = (argument.data(using: .utf8).flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String]) ?? []
    index.deleteSearchableItems(withIdentifiers: ids, completionHandler: finish)
  case "remove_all": index.deleteSearchableItems(withDomainIdentifiers: [domain], completionHandler: finish)
  default: "failed".withCString { n in "unknown call".withCString { done(context, nil, n, $0) } }
  }
}

/// Starts the stream of tapped results; `event` is called on the main thread, with what came before first.
@_cdecl("parallax_system_search_watch")
public func parallaxSystemSearchWatch(_ event: @escaping ParallaxSystemSearchEvent) {
  DispatchQueue.main.async {
    eventSink = event
    hook()
    for json in held { "opened".withCString { n in json.withCString { event(n, $0) } } }
    held = []
  }
}
