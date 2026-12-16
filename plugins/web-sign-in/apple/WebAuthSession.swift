// Ported from expo/expo packages/expo-web-browser/ios/WebAuthSession.swift @ e9e324c. Copyright 2022-present 650
// Industries. MIT, see third_party/expo/LICENSE. Dropped: ExpoModulesCore (the module, its options record and
// exceptions), additional header fields, HTTPS universal-link callbacks, the async continuation (a C callback instead:
// Rust waits). Added: a table of live sessions, so Rust can cancel one by its handle.

import AuthenticationServices
import Foundation
#if os(iOS)
import UIKit
#else
import AppKit
#endif

private class PresentationContextProvider: NSObject, ASWebAuthenticationPresentationContextProviding {
  func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
    #if os(iOS)
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    return scenes.flatMap { $0.windows }.first(where: { $0.isKeyWindow }) ?? ASPresentationAnchor()
    #else
    return NSApp.mainWindow ?? ASPresentationAnchor()
    #endif
  }
}

/// How the session ended, for Rust: 0 the redirect came (`url`), 1 the person cancelled, 2 failed (`message`).
public typealias ParallaxWebSignInDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, Int32
) -> Void

private final class Live {
  let session: ASWebAuthenticationSession
  // `ASWebAuthenticationSession` holds it as a weak property.
  let provider = PresentationContextProvider()
  init(session: ASWebAuthenticationSession) { self.session = session }
}

private var live: [Int: Live] = [:]
private var nextHandle = 1

/// Starts the session on the main thread; `done` is called once, on the main thread. Returns a handle for
/// `parallax_web_sign_in_cancel`, or 0 when the session would not start (`done` has been told).
@_cdecl("parallax_web_sign_in_start")
public func parallaxWebSignInStart(
  _ url: UnsafePointer<CChar>,
  _ scheme: UnsafePointer<CChar>,
  _ ephemeral: Bool,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxWebSignInDone
) -> Int {
  let handle = nextHandle
  nextHandle += 1
  guard let authUrl = URL(string: String(cString: url)) else {
    "the address is not a URL".withCString { done(context, nil, $0, 2) }
    return 0
  }
  let completion: ASWebAuthenticationSession.CompletionHandler = { callbackUrl, error in
    live[handle] = nil
    if let callbackUrl = callbackUrl {
      callbackUrl.absoluteString.withCString { done(context, $0, nil, 0) }
    } else if let error = error as? ASWebAuthenticationSessionError, error.code == .canceledLogin {
      done(context, nil, nil, 1)
    } else {
      (error?.localizedDescription ?? "the sign-in ended").withCString { done(context, nil, $0, 2) }
    }
  }
  let session = ASWebAuthenticationSession(
    url: authUrl, callbackURLScheme: String(cString: scheme), completionHandler: completion)
  session.prefersEphemeralWebBrowserSession = ephemeral
  let entry = Live(session: session)
  session.presentationContextProvider = entry.provider
  live[handle] = entry
  guard session.start() else {
    live[handle] = nil
    "the sign-in sheet would not open".withCString { done(context, nil, $0, 2) }
    return 0
  }
  return handle
}

/// Closes the sheet; `done` is told it was cancelled.
@_cdecl("parallax_web_sign_in_cancel")
public func parallaxWebSignInCancel(_ handle: Int) {
  live[handle]?.session.cancel()
}
