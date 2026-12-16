// Ported from expo/expo packages/expo-apple-authentication/ios/AppleAuthenticationRequest.swift and, from
// AppleAuthenticationUtils.swift, `dataToString` and the scopes @ e9e324c. Copyright 2022-present 650 Industries. MIT, see
// third_party/expo/LICENSE. Dropped: ExpoModulesCore (module, records, exceptions), the sign-in button, credential state,
// the operation, `user` and `state` options. Changed: the answer is one JSON object through a C callback, `performRequest`
// is `parallax_apple_sign_in`, and the macOS window anchor is added.

import AuthenticationServices
import Foundation
#if os(iOS)
import UIKit
#else
import AppKit
#endif

/// `(context, json, error name, error words)`; the json when it worked.
public typealias ParallaxAppleSignInDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void

// A set of pending requests used to retain them until the callback is called
private var pendingRequests = Set<AppleAuthenticationRequest>()

private func dataToString(_ data: Data?) -> String? {
  data.flatMap { String(data: $0, encoding: .utf8) }
}

final class AppleAuthenticationRequest: NSObject, ASAuthorizationControllerPresentationContextProviding, ASAuthorizationControllerDelegate {
  let context: UnsafeMutableRawPointer?
  let done: ParallaxAppleSignInDone
  var authController: ASAuthorizationController?

  init(context: UnsafeMutableRawPointer?, done: @escaping ParallaxAppleSignInDone) {
    self.context = context
    self.done = done
  }

  private func fail(_ name: String, _ words: String) {
    name.withCString { n in words.withCString { w in done(context, nil, n, w) } }
    pendingRequests.remove(self)
  }

  // MARK: - ASAuthorizationControllerDelegate

  func authorizationController(controller: ASAuthorizationController, didCompleteWithAuthorization authorization: ASAuthorization) {
    guard let credential = authorization.credential as? ASAuthorizationAppleIDCredential else {
      return fail("failed", "Apple gave no Apple ID credential")
    }
    let name = credential.fullName
    var answer: [String: Any] = ["provider": "apple", "user": credential.user]
    if let email = credential.email { answer["email"] = email }
    if let given = name?.givenName { answer["givenName"] = given }
    if let family = name?.familyName { answer["familyName"] = family }
    if let name = name {
      let formatted = PersonNameComponentsFormatter().string(from: name)
      if !formatted.isEmpty { answer["displayName"] = formatted }
    }
    if let token = dataToString(credential.identityToken) { answer["idToken"] = token }
    if let code = dataToString(credential.authorizationCode) { answer["authorizationCode"] = code }
    guard let data = try? JSONSerialization.data(withJSONObject: answer),
          let json = String(data: data, encoding: .utf8) else {
      return fail("failed", "the answer could not be written")
    }
    json.withCString { done(context, $0, nil, nil) }
    pendingRequests.remove(self)
  }

  func authorizationController(controller: ASAuthorizationController, didCompleteWithError error: Error) {
    guard let error = error as? ASAuthorizationError else { return fail("failed", error.localizedDescription) }
    switch error.code {
    case .canceled: fail("cancelled", "The user canceled the authorization attempt")
    case .notHandled: fail("not_configured", "The authorization request wasn't handled: is the Sign in with Apple entitlement on?")
    default: fail("failed", error.localizedDescription)
    }
  }

  // MARK: - ASAuthorizationControllerPresentationContextProviding

  func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor {
    #if os(iOS)
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    return scenes.flatMap { $0.windows }.first(where: { $0.isKeyWindow }) ?? ASPresentationAnchor()
    #else
    return NSApp.mainWindow ?? ASPresentationAnchor()
    #endif
  }

  func start(scopes: Int32, nonce: String?) {
    let request = ASAuthorizationAppleIDProvider().createRequest()
    var wanted: [ASAuthorization.Scope] = []
    if scopes & 1 != 0 { wanted.append(.fullName) }
    if scopes & 2 != 0 { wanted.append(.email) }
    request.requestedScopes = wanted
    request.nonce = nonce
    authController = ASAuthorizationController(authorizationRequests: [request])
    authController?.presentationContextProvider = self
    authController?.delegate = self
    // Retain pending request
    pendingRequests.insert(self)
    authController?.performRequests()
  }
}

/// Shows the sheet on the main thread; `done` is called once.
@_cdecl("parallax_apple_sign_in")
public func parallaxAppleSignIn(
  _ scopes: Int32,
  _ nonce: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxAppleSignInDone
) {
  AppleAuthenticationRequest(context: context, done: done)
    .start(scopes: scopes, nonce: nonce.map { String(cString: $0) })
}
