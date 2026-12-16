// Written for Parallax. The app's half of the share extension (apple/extension): reads what it left in the App Group, once.

import Foundation

/// Calls `give` with what the share extension left (a JSON array of items) and takes it away, or with null when there is none.
@_cdecl("parallax_receive_shared_content_take")
public func parallaxReceiveSharedContentTake(_ give: @convention(c) (UnsafePointer<CChar>?) -> Void) {
  guard let group = Bundle.main.object(forInfoDictionaryKey: "ParallaxShareAppGroup") as? String,
    let defaults = UserDefaults(suiteName: group),
    let data = defaults.data(forKey: "parallax-shared-content"),
    let text = String(data: data, encoding: .utf8)
  else { return give(nil) }
  defaults.removeObject(forKey: "parallax-shared-content")
  text.withCString { give($0) }
}
