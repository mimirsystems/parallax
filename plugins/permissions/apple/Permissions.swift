// Ported from Baseflow/flutter-permission-handler permission_handler_apple/ios/.../PermissionManager.m (`openAppSettings`)
// @ a19f4bf. Copyright (c) 2020 Baseflow. MIT, see third_party/permission-handler/LICENSE. Dropped: the Flutter channel,
// every permission strategy (each service crate asks for its own), service status. Added: macOS (System Settings'
// privacy page) and a C entry point with a callback.

import Foundation
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxPermissionsDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void

/// `open_settings`; `done` is called once, on the main thread.
@_cdecl("parallax_permissions_call")
public func parallaxPermissionsCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxPermissionsDone
) {
  let name = String(cString: name)
  DispatchQueue.main.async {
    guard name == "open_settings" else {
      "failed".withCString { n in "unknown call".withCString { done(context, nil, n, $0) } }
      return
    }
    #if canImport(UIKit)
    let url = URL(string: UIApplication.openSettingsURLString)
    UIApplication.shared.open(url!, options: [:]) { opened in
      if opened {
        "done".withCString { done(context, $0, nil, nil) }
      } else {
        "failed".withCString { n in "the settings page did not open".withCString { done(context, nil, n, $0) } }
      }
    }
    #else
    let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy")!
    if NSWorkspace.shared.open(url) {
      "done".withCString { done(context, $0, nil, nil) }
    } else {
      "failed".withCString { n in "the settings page did not open".withCString { done(context, nil, n, $0) } }
    }
    #endif
  }
}
