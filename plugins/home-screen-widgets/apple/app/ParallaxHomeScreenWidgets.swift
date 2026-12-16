// The app's side of home-screen widgets: writes a kind's drawings where parallax-os-surfaces' extension reads them
// (ParallaxHomeScreenWidgets.swift there, ported from Prism's PrismWidgetKit.swift: `prismWidgetsDir`), then has
// WidgetKit reload the kind's timelines. Parallax's own.
#if os(iOS)
import Foundation
import WidgetKit

/// Writes `json` as `<App Group>/parallax-widgets/<kind>.json` and reloads the kind's timelines; false without the
/// App Group (`ParallaxAppGroup` in Info.plist, set by cargo parallax for an app with `[[widgets]]`) or when the write
/// fails.
@_cdecl("parallax_home_screen_widgets_write")
public func parallaxHomeScreenWidgetsWrite(_ kind: UnsafePointer<CChar>, _ json: UnsafePointer<CChar>) -> Bool {
    let kind = String(cString: kind)
    guard let group = Bundle.main.object(forInfoDictionaryKey: "ParallaxAppGroup") as? String,
          let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
    else { return false }
    let dir = container.appendingPathComponent("parallax-widgets", isDirectory: true)
    do {
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        try String(cString: json).write(to: dir.appendingPathComponent("\(kind).json"), atomically: true, encoding: .utf8)
    } catch {
        NSLog("parallax: widget %@ not written: %@", kind, "\(error)")
        return false
    }
    WidgetCenter.shared.reloadTimelines(ofKind: kind)
    return true
}
#endif
