// Follows expo/expo packages/expo-keep-awake/ios/KeepAwakeModule.swift (`isIdleTimerDisabled`) and
// packages/expo-screen-capture (the secure-window idea) @ e9e324c. MIT, see third_party/expo/LICENSE. Dropped:
// ExpoModulesCore, tags, listeners, the blur view, the screenshot event. Added: macOS (`NSWindow.sharingType`) and a C entry
// point with a callback.

import Foundation
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxScreenControlDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void

/// `keep_screen_on` (iPhone), `hide_from_capture` (Mac); the argument is "1" or "0". `done` is called once, on the main thread.
@_cdecl("parallax_screen_control_call")
public func parallaxScreenControlCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxScreenControlDone
) {
  let name = String(cString: name)
  let on = argument.map { String(cString: $0) == "1" } ?? false
  DispatchQueue.main.async {
    func ok() { "ok".withCString { done(context, $0, nil, nil) } }
    func unsupported() { "unsupported".withCString { n in "".withCString { done(context, nil, n, $0) } } }
    switch name {
    #if canImport(UIKit)
    case "keep_screen_on":
      UIApplication.shared.isIdleTimerDisabled = on
      ok()
    #else
    case "hide_from_capture":
      for window in NSApp.windows { window.sharingType = on ? .none : .readOnly }
      ok()
    #endif
    default:
      unsupported()
    }
  }
}
