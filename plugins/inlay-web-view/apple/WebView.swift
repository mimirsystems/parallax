// `propsChanged`'s backgrounds and insets ported from react-native-webview/react-native-webview
// packages/react-native-webview/apple/RNCWebViewImpl.m @ 7b70587c0cacb285f840a2eda9d74f9621a7f142 (Objective-C to
// Swift). Copyright (c) 2015-present, Facebook, Inc. MIT, see third_party/react-native-webview/LICENSE.

import WebKit
import parallax_inlay

/// The place a session's `WKWebView` is in while this is the last inlay to show it.
final class WebViewInlay: WebViewInlayBase {
  private let place = PlatformView()
  private var session: WebSessionInlay?

  override var view: PlatformView { place }

  override func setSession(_ session: WebSessionInlay?) {
    guard session !== self.session else { return }
    self.session?.leave(self)
    self.session = session
    session?.join(self)
  }

  /// After a change, and whenever the web view comes here from another inlay, which dressed it its own way.
  override func propsChanged() {
    guard let web = session?.web, web.superview === place else { return }
    let insets = props.contentInsets
    #if canImport(UIKit)
    // Without a background color the webview stays opaque and white, flashing before the page paints, so fall back to
    // the system background to follow the current appearance.
    // isOpaque must come first since the color is applied too late on its own.
    web.isOpaque = false
    web.backgroundColor = props.transparentBackground ? .clear : .systemBackground
    web.scrollView.backgroundColor = web.backgroundColor
    let scroll = web.scrollView
    if scroll.contentInset != insets {
      // At its top, the page stays at its top.
      let wasAtTop = scroll.contentOffset.y <= -scroll.contentInset.top
      scroll.contentInset = insets
      scroll.verticalScrollIndicatorInsets = insets
      scroll.horizontalScrollIndicatorInsets = insets
      if wasAtTop { scroll.contentOffset.y = -insets.top }
    }
    #else
    // No public way to a clear page on macOS; wry and react-native-webview set this key too.
    web.setValue(!props.transparentBackground, forKey: "drawsBackground")
    web.underPageBackgroundColor = props.transparentBackground ? .clear : nil
    if #available(macOS 26.0, *) { web.obscuredContentInsets = insets }
    #endif
  }

  /// WebKit's own snapshot, drawn small in its process: the page is not UIKit's or AppKit's to draw.
  override func takePictureForGlass(on canvas: PictureForGlassCanvas) async -> PictureForGlass {
    guard let web = session?.web, web.superview === place else { return .unavailable }
    let snapshot = WKSnapshotConfiguration()
    snapshot.snapshotWidth = NSNumber(value: canvas.widthInPoints)
    snapshot.afterScreenUpdates = false
    // It fails while the page's process restarts.
    guard let image = try? await web.takeSnapshot(configuration: snapshot) else { return .unavailable }
    #if canImport(UIKit)
    let bitmap = image.cgImage
    #else
    let bitmap = image.cgImage(forProposedRect: nil, context: nil, hints: nil)
    #endif
    guard let bitmap else { return .unavailable }
    return await canvas.draw(bitmap)
  }

  override func willBeDestroyed() {
    super.willBeDestroyed()
    session?.leave(self)
    session = nil
  }
}
