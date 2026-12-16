// Ported from expo/expo packages/expo-print/ios/ExpoPrintWithPrinter.swift (`makePrintInteractionController`, the present
// call and its completion handler) @ e9e324c. Copyright 2015-present 650 Industries. MIT, see third_party/expo/LICENSE.
// Dropped: ExpoModulesCore, HTML rendering (`WKWebView` renderers), the printer picker and cached printers, paper size,
// orientation and data-URI options, remote URLs. Added: macOS through PDFKit's `printOperation`, and a C entry point.

import Foundation
#if canImport(UIKit)
import UIKit
#else
import AppKit
import PDFKit
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxPrintDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void

/// `print_pdf`; the argument is the path's UTF-8 byte length, a newline, the path, then the job name. `done` is called once, on the main thread.
@_cdecl("parallax_print_call")
public func parallaxPrintCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxPrintDone
) {
  func text(_ value: String) { value.withCString { done(context, $0, nil, nil) } }
  func failure(_ name: String, _ words: String) { name.withCString { n in words.withCString { done(context, nil, n, $0) } } }
  let argument = argument.map { String(cString: $0) } ?? ""
  // The path's length is in UTF-8 bytes (src/lib.rs, print_args): cut the bytes, not the characters.
  let parts = argument.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
  let rest = Array((parts.count > 1 ? parts[1] : "").utf8)
  let length = parts.count > 1 ? Int(parts[0]) ?? -1 : -1
  let fits = length >= 0 && length <= rest.count
  let path = fits ? String(decoding: rest[..<length], as: UTF8.self) : ""
  let jobName = fits ? String(decoding: rest[length...], as: UTF8.self) : ""
  DispatchQueue.main.async {
    guard String(cString: name) == "print_pdf" else { return failure("failed", "unknown call") }
    let url = URL(fileURLWithPath: path)
    #if canImport(UIKit)
    guard (try? url.checkResourceIsReachable()) == true else { return failure("bad_file", "no file at \(path)") }
    let controller = UIPrintInteractionController()
    let info = UIPrintInfo.printInfo()
    info.outputType = .general
    info.jobName = jobName
    info.duplex = .longEdge
    controller.printInfo = info
    controller.printingItem = url
    controller.showsNumberOfCopies = true
    controller.showsPaperSelectionForLoadedPapers = true
    let completion = { (_: UIPrintInteractionController, completed: Bool, error: Error?) in
      if let error = error { failure("failed", error.localizedDescription) }
      else if completed { text("ok") }
      else { failure("cancelled", "") }
    }
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    let root = scenes.flatMap { $0.windows }.first(where: { $0.isKeyWindow })?.rootViewController
    if let root = root, root.traitCollection.horizontalSizeClass == .regular {
      controller.present(from: root.view.frame, in: root.view, animated: true, completionHandler: completion)
    } else {
      controller.present(animated: true, completionHandler: completion)
    }
    #else
    guard let pdf = PDFDocument(url: url) else { return failure("bad_file", "\(path) is not a PDF") }
    let operation = pdf.printOperation(for: NSPrintInfo.shared, scalingMode: .pageScaleToFit, autoRotate: true)
    operation?.jobTitle = jobName
    if operation?.run() == true { text("ok") } else { failure("cancelled", "") }
    #endif
  }
}
