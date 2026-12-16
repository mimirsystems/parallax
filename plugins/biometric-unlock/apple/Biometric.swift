// Follows expo/expo packages/expo-local-authentication/ios (`authenticateAsync`, `supportedAuthenticationTypesAsync`) @ e9e324c,
// MIT, see third_party/expo/LICENSE, and robius-authentication's src/sys/apple.rs @ 17c6a25 (the policy: biometrics, with
// the passcode as a fallback only when asked), MIT, see third_party/robius/LICENSE. Dropped: ExpoModulesCore, the fallback
// button label, `disableDeviceFallback` flags, the companion and wrist policies. Written as a C entry point with a callback.

import Foundation
import LocalAuthentication

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxBiometricDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void

private func kind(_ context: LAContext) -> String {
  switch context.biometryType {
  case .touchID: return "fingerprint"
  case .faceID: return "face"
  #if os(visionOS)
  case .opticID: return "iris"
  #endif
  default: return "none"
  }
}

/// `status` and `authenticate` (the argument: "1" or "0" for the passcode, a newline, the reason).
@_cdecl("parallax_biometric_call")
public func parallaxBiometricCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxBiometricDone
) {
  func text(_ value: String) {
    DispatchQueue.main.async { value.withCString { done(context, $0, nil, nil) } }
  }
  func failure(_ name: String, _ words: String) {
    DispatchQueue.main.async { name.withCString { n in words.withCString { done(context, nil, n, $0) } } }
  }
  let la = LAContext()
  switch String(cString: name) {
  case "status":
    let enrolled = la.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)
    let passcode = la.canEvaluatePolicy(.deviceOwnerAuthentication, error: nil)
    text("\(kind(la)),\(enrolled),\(passcode)")
  case "authenticate":
    let argument = argument.map { String(cString: $0) } ?? "0\n"
    let passcode = argument.hasPrefix("1")
    let reason = String(argument.drop(while: { $0 != "\n" }).dropFirst())
    let policy: LAPolicy = passcode ? .deviceOwnerAuthentication : .deviceOwnerAuthenticationWithBiometrics
    var error: NSError?
    guard la.canEvaluatePolicy(policy, error: &error) else { return failure("unavailable", error?.localizedDescription ?? "") }
    la.evaluatePolicy(policy, localizedReason: reason) { ok, error in
      if ok { return text("ok") }
      switch (error as? LAError)?.code {
      case .userCancel, .appCancel, .systemCancel: failure("cancelled", "")
      case .authenticationFailed, .biometryLockout: failure("not_recognised", error?.localizedDescription ?? "")
      case .biometryNotAvailable, .biometryNotEnrolled, .passcodeNotSet: failure("unavailable", error?.localizedDescription ?? "")
      default: failure("failed", error?.localizedDescription ?? "unknown")
      }
    }
  default:
    failure("failed", "unknown call")
  }
}
