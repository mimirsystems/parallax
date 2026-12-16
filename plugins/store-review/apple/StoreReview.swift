// Ported from expo/expo packages/expo-store-review/ios/StoreReviewModule.swift @ e9e324c. Copyright 2022-present 650
// Industries. MIT, see third_party/expo/LICENSE. Dropped: ExpoModulesCore (`@ExpoModule`, `@JS`, the exceptions) and
// `SceneGeometry` (the foreground scene is found in place). Added: macOS (`SKStoreReviewController.requestReview()`), and
// a C entry point with a callback.

import Foundation
import StoreKit
#if canImport(UIKit)
import UIKit
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxStoreReviewDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void

private func isRunningFromTestFlight() -> Bool {
  #if targetEnvironment(simulator)
  return false
  #else
  // For apps distributed through TestFlight or installed from Xcode the receipt file is named "StoreKit/sandboxReceipt"
  // instead of "StoreKit/receipt"
  let isSandboxEnv = Bundle.main.appStoreReceiptURL?.lastPathComponent == "sandboxReceipt"
  // Apps distributed through TestFlight or the App Store will not have an embedded provisioning profile
  return isSandboxEnv && !hasEmbeddedMobileProvision()
  #endif
}

private func hasEmbeddedMobileProvision() -> Bool {
  return Bundle.main.path(forResource: "embedded", ofType: "mobileprovision") != nil
}

@MainActor
private func requestReview() -> Bool {
  #if canImport(UIKit)
  let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
  // A scene in front: the prompt would not be visible in the background.
  guard let scene = scenes.first(where: { $0.activationState == .foregroundActive }) else { return false }
  if #available(iOS 16.0, *) {
    AppStore.requestReview(in: scene)
  } else {
    SKStoreReviewController.requestReview(in: scene)
  }
  #else
  SKStoreReviewController.requestReview()
  #endif
  return true
}

/// `is_available` and `request_review`; `done` is called once, on the main thread.
@_cdecl("parallax_store_review_call")
public func parallaxStoreReviewCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxStoreReviewDone
) {
  let name = String(cString: name)
  DispatchQueue.main.async {
    switch name {
    case "is_available":
      (isRunningFromTestFlight() ? "false" : "true").withCString { done(context, $0, nil, nil) }
    case "request_review":
      if MainActor.assumeIsolated({ requestReview() }) {
        "done".withCString { done(context, $0, nil, nil) }
      } else {
        "not_in_front".withCString { n in "the app has no scene in front".withCString { done(context, nil, n, $0) } }
      }
    default:
      "failed".withCString { n in "unknown call".withCString { done(context, nil, n, $0) } }
    }
  }
}
