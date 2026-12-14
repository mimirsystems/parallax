// The Swift end of src/host/apple.rs, which finds this class by name: an app built without it has no OS views.

import CoreVideo
import Foundation
import os

private let log = Logger(subsystem: "parallax", category: "inlay")

/// src/wire.rs's op codes.
private enum Op: UInt8 {
  case props = 1
  case proximity = 2
  case command = 3
  case renew = 4
  case destroy = 5
  case background = 6
  case appearance = 7
}

@MainActor @objc(PLXInlayHost) public final class InlayHost: NSObject {
  private let sink: Sink
  private(set) var live: [UInt32: InlayObject] = [:]
  /// One instance per kind that is only measured, so no live view is disturbed.
  private var prototypes: [ObjectIdentifier: InlayObject] = [:]

  @objc(initWithHear:context:)
  init(hear: @escaping Sink.Hear, context: UnsafeMutableRawPointer?) {
    sink = Sink(hear: hear, context: context)
  }

  private func make(_ factory: AnyClass) -> InlayObject? {
    guard let factory = factory as? any InlayFactory.Type else {
      log.error("\(NSStringFromClass(factory), privacy: .public) is not an InlayFactory")
      return nil
    }
    let made = factory.make()
    made.host = self
    return made
  }

  /// Makes a view or object of `factory`'s kind, known by `id` from here on. False: that class makes none.
  @objc(create:id:generation:)
  func create(_ factory: AnyClass, id: UInt32, generation: UInt32) -> Bool {
    guard let made = make(factory) else { return false }
    made.address.route = Route(sink: sink, id: id, generation: generation)
    live[id] = made
    return true
  }

  /// One frame's changes.
  @objc(apply:length:)
  func apply(_ bytes: UnsafeRawPointer, length: UInt) {
    var reader = WireReader(bytes, Int(length))
    while !reader.isEmpty {
      guard op(&reader), !reader.failed else {
        // A kind that reads other bytes than it was sent: nothing after it can be trusted.
        log.error("a batch that does not decode; its remaining changes are lost")
        return
      }
    }
  }

  private func op(_ reader: inout WireReader) -> Bool {
    let code = Op(rawValue: reader.u8())
    let id = reader.u32()
    guard let code, let inlay = live[id] else { return false }
    switch code {
    case .props:
      inlay.applyProps(mask: reader.u64(), from: &reader)
      inlay.applied()
    case .proximity:
      guard let proximity = ScreenProximity(rawValue: reader.u8()) else { return false }
      inlay.isVisible = proximity == .visible
      inlay.screenProximityChanged(proximity)
    case .command:
      inlay.runCommand(reader.u16(), from: &reader)
    case .renew:
      let generation = reader.u32()
      // First, so what `resetForNextInlay` itself sets off belongs to the new life.
      inlay.address.route?.generation = generation
      inlay.resetForNextInlay()
    case .destroy:
      inlay.address.route = nil
      (inlay as? InlayView)?.setPictureForGlass(.zero) { _ in }
      inlay.willBeDestroyed()
      live[id] = nil
    case .background:
      let color = reader.color()
      (inlay as? InlayView)?.setBackgroundColor(color)
    case .appearance:
      let dark = reader.u8() == 1
      (inlay as? InlayView)?.setAppearance(dark: dark)
    }
    return true
  }

  /// The size a view of `factory`'s kind with exactly these props wants; an infinite limit is no limit, and a size
  /// that isn't a number is no answer.
  @objc(measure:props:length:width:height:)
  func measure(_ factory: AnyClass, props: UnsafeRawPointer, length: UInt, width: CGFloat, height: CGFloat) -> CGSize {
    let none = CGSize(width: CGFloat.nan, height: CGFloat.nan)
    let key = ObjectIdentifier(factory)
    guard let prototype = (prototypes[key] ?? make(factory)) as? InlayView else { return none }
    prototypes[key] = prototype
    var reader = WireReader(props, Int(length))
    prototype.applyProps(mask: .max, from: &reader)
    prototype.applied()
    guard !reader.failed else {
      log.error("\(NSStringFromClass(factory), privacy: .public): props that do not decode")
      return none
    }
    return prototype.measure(
      SizeLimits(width: width.isFinite ? width : nil, height: height.isFinite ? height : nil))
  }

  /// Glass lies over `id`'s view, and pictures of it of `size` pixels are enough: each goes to `show`, nil for none to be
  /// had. No size: the glass is gone.
  @objc(setPictureForGlass:size:show:)
  func setPictureForGlass(_ id: UInt32, size: CGSize, show: @escaping (CVPixelBuffer?) -> Void) {
    (live[id] as? InlayView)?.setPictureForGlass(size, show: show)
  }

  /// The `UIView` or `NSView` of `id`, which this host keeps until the id's destroy op; nil for an object.
  @objc(raw:)
  func raw(_ id: UInt32) -> UnsafeMutableRawPointer? {
    (live[id] as? InlayView).map { Unmanaged.passUnretained($0.view).toOpaque() }
  }
}
