// What glass over an inlay refracts: small pictures of the view, taken only while glass lies over it (the loop is
// `InlayView.setPictureForGlass`). docs/inlay-apple-glass.md has each kind's source and what it costs.

import CoreImage
@preconcurrency import CoreVideo
import QuartzCore

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// What a view shows now.
public enum PictureForGlass {
  case new(CVPixelBuffer)
  /// What the last picture has: nothing is drawn again.
  case same
  /// No picture can be had (a protected video): the glass takes its fallback colour.
  case unavailable
}

/// Where the pictures of one view are drawn: BGRA buffers of the size the glass asked for, used again once neither the
/// GPU nor the last picture needs them.
@MainActor public final class PictureForGlassCanvas {
  /// How a frame of another shape goes into the view.
  public enum FrameFit {
    case contain
    case cover
    case fill
  }

  /// The most a second, while the view changes.
  private static let shortestInterval = 1.0 / 30
  /// A view that showed the same this many times in a row is asked at `stillInterval` until it changes.
  private static let picturesUntilStill = 10
  private static let stillInterval = 0.25
  /// The most of the main thread drawing a view may take: a slow view is drawn less often.
  private static let mainThreadShare = 0.2

  /// The view pictured.
  private let view: PlatformView
  /// In pixels.
  public let size: CGSize
  private let pool: PicturePool
  private var same = 0
  private var mainThreadSeconds = 0.0

  init(view: PlatformView, size: CGSize) {
    self.view = view
    self.size = size
    pool = PicturePool(width: Int(size.width), height: Int(size.height))
  }

  /// Whether anybody can see the view: nothing is drawn for an app in the background or a covered window.
  var isSeen: Bool {
    #if canImport(UIKit)
    return view.window != nil && UIApplication.shared.applicationState != .background
    #else
    return view.window?.occlusionState.contains(.visible) ?? false
    #endif
  }

  /// The seconds until the next picture, after one `began` at that time.
  func rest(after taken: PictureForGlass, began: CFTimeInterval) -> Double {
    switch taken {
    case .new: same = 0
    case .same: same += 1
    case .unavailable:
      same += 1
      pool.forgetLast()
    }
    let interval = same < Self.picturesUntilStill ? Self.shortestInterval : Self.stillInterval
    let cost = mainThreadSeconds
    mainThreadSeconds = 0
    return max(interval - (CACurrentMediaTime() - began), cost / Self.mainThreadShare - cost, 0)
  }

  /// The window's pixels per point.
  private var scale: CGFloat {
    #if canImport(UIKit)
    return view.traitCollection.displayScale
    #else
    return view.window?.backingScaleFactor ?? 1
    #endif
  }

  /// What lies behind the view's own drawing (`setBackgroundColor`).
  private var background: CGColor? {
    #if canImport(UIKit)
    return view.layer.backgroundColor
    #else
    return view.layer?.backgroundColor
    #endif
  }

  /// `size.width` in points, for an OS call that takes those.
  public var widthInPoints: CGFloat { size.width / scale }

  /// The view as UIKit or AppKit draws it, over `image` of what they can't.
  public func drawView(over image: CGImage? = nil) async -> PictureForGlass {
    await drawOnMainThread { context in
      let bounds = CGRect(origin: .zero, size: view.bounds.size)
      #if canImport(AppKit)
      // It leaves out its layer's colour.
      if let background {
        context.setFillColor(background)
        context.fill(bounds)
      }
      #endif
      if let image { context.draw(image, in: bounds) }
      #if canImport(UIKit)
      // UIKit's y runs down.
      context.translateBy(x: 0, y: bounds.height)
      context.scaleBy(x: 1, y: -1)
      UIGraphicsPushContext(context)
      defer { UIGraphicsPopContext() }
      return view.drawHierarchy(in: bounds, afterScreenUpdates: false)
      #else
      // AppKit has no bitmap of the buffer's byte order, so it draws in one of its own.
      guard
        let bitmap = NSBitmapImageRep(
          bitmapDataPlanes: nil, pixelsWide: context.width, pixelsHigh: context.height, bitsPerSample: 8,
          samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0,
          bitsPerPixel: 32)
      else { return false }
      bitmap.size = bounds.size
      view.cacheDisplay(in: view.bounds, to: bitmap)
      guard let drawn = bitmap.cgImage else { return false }
      context.draw(drawn, in: bounds)
      return true
      #endif
    }
  }

  /// What `draw` draws at the view's points, y running up; nothing to be had when it says false. Timed: the slower it is,
  /// the less often the view is pictured.
  public func drawOnMainThread(_ draw: (CGContext) -> Bool) async -> PictureForGlass {
    let bounds = view.bounds.size
    guard bounds.width > 0, bounds.height > 0, let picture = pool.next() else { return .unavailable }
    let began = CACurrentMediaTime()
    let drew = picture.withContext {
      $0.scaleBy(x: size.width / bounds.width, y: size.height / bounds.height)
      return draw($0)
    }
    mainThreadSeconds += CACurrentMediaTime() - began
    return drew ? await pool.compared(picture) : .unavailable
  }

  /// `image`, which is of the whole view, drawn off the main thread.
  public func draw(_ image: CGImage) async -> PictureForGlass {
    guard let picture = pool.next() else { return .unavailable }
    let whole = CGRect(origin: .zero, size: size)
    return await pool.compared(picture) { $0.draw(image, in: whole) }
  }

  /// A video's or camera's `frame`, over the view's background, drawn by the GPU off the main thread.
  public func draw(_ frame: CVPixelBuffer, _ fit: FrameFit) async -> PictureForGlass {
    let image = CIImage(cvPixelBuffer: frame)
    let (bounds, whole) = (view.bounds.size, image.extent.size)
    guard let picture = pool.next(), bounds.width > 0, bounds.height > 0 else { return .unavailable }
    // In the view's points, then in the picture's pixels, which need not have the view's shape exactly.
    let (across, down) = (bounds.width / whole.width, bounds.height / whole.height)
    let points: (CGFloat, CGFloat)
    switch fit {
    case .contain: points = (min(across, down), min(across, down))
    case .cover: points = (max(across, down), max(across, down))
    case .fill: points = (across, down)
    }
    let (x, y) = (points.0 * size.width / bounds.width, points.1 * size.height / bounds.height)
    let placed = image.transformed(
      by: CGAffineTransform(
        a: x, b: 0, c: 0, d: y, tx: (size.width - whole.width * x) / 2, ty: (size.height - whole.height * y) / 2))
    let filled = placed.composited(over: CIImage(color: background.map(CIColor.init(cgColor:)) ?? .clear))
    await PicturePool.draw(filled, in: picture)
    return .new(picture)
  }
}

/// The buffers, and the work on them that is not the main thread's.
private final class PicturePool: @unchecked Sendable {
  private static let queue = DispatchQueue(label: "parallax.inlay.pictures-for-glass", qos: .userInitiated)
  private static let coreImage = CIContext(options: [.cacheIntermediates: false])
  private static let sRGB = CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB()

  private let pool: CVPixelBufferPool?
  /// Only read and written on `queue`.
  private var last: CVPixelBuffer?

  init(width: Int, height: Int) {
    var made: CVPixelBufferPool?
    CVPixelBufferPoolCreate(
      nil, nil,
      [
        kCVPixelBufferPixelFormatTypeKey: kCVPixelFormatType_32BGRA,
        kCVPixelBufferWidthKey: width,
        kCVPixelBufferHeightKey: height,
        kCVPixelBufferMetalCompatibilityKey: true,
        kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary,
      ] as CFDictionary, &made)
    pool = made
  }

  func next() -> CVPixelBuffer? {
    var made: CVPixelBuffer?
    if let pool { CVPixelBufferPoolCreatePixelBuffer(nil, pool, &made) }
    return made
  }

  /// `picture`, once `draw` drew in it off the main thread, or `same` when the last one has the same pixels.
  func compared(_ picture: CVPixelBuffer, _ draw: ((CGContext) -> Void)? = nil) async -> PictureForGlass {
    // Nobody else has it before this returns.
    nonisolated(unsafe) let picture = picture
    return await withCheckedContinuation { done in
      Self.queue.async {
        if let draw {
          picture.withContext {
            draw($0)
            return true
          }
        }
        let same = self.last.map { picture.hasSamePixels(as: $0) } ?? false
        if !same { self.last = picture }
        done.resume(returning: same ? .same : .new(picture))
      }
    }
  }

  /// The glass has no picture now: the next one is new, whatever it shows.
  func forgetLast() { Self.queue.async { self.last = nil } }

  static func draw(_ image: CIImage, in picture: CVPixelBuffer) async {
    // Nobody else has it before this returns.
    nonisolated(unsafe) let picture = picture
    await withCheckedContinuation { done in
      queue.async {
        let whole = CGRect(x: 0, y: 0, width: CVPixelBufferGetWidth(picture), height: CVPixelBufferGetHeight(picture))
        coreImage.render(image, to: picture, bounds: whole, colorSpace: sRGB)
        done.resume()
      }
    }
  }
}

extension CVPixelBuffer {
  /// Draws in the cleared buffer; false when `draw` says so or there is no context for it.
  @discardableResult
  fileprivate func withContext(_ draw: (CGContext) -> Bool) -> Bool {
    CVPixelBufferLockBaseAddress(self, [])
    defer { CVPixelBufferUnlockBaseAddress(self, []) }
    let bytesPerRow = CVPixelBufferGetBytesPerRow(self)
    guard let bytes = CVPixelBufferGetBaseAddress(self),
      let context = CGContext(
        data: bytes, width: CVPixelBufferGetWidth(self), height: CVPixelBufferGetHeight(self), bitsPerComponent: 8,
        bytesPerRow: bytesPerRow, space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
    else { return false }
    memset(bytes, 0, bytesPerRow * CVPixelBufferGetHeight(self))
    return draw(context)
  }

  /// Of two buffers of one pool.
  fileprivate func hasSamePixels(as other: CVPixelBuffer) -> Bool {
    CVPixelBufferLockBaseAddress(self, .readOnly)
    CVPixelBufferLockBaseAddress(other, .readOnly)
    defer {
      CVPixelBufferUnlockBaseAddress(self, .readOnly)
      CVPixelBufferUnlockBaseAddress(other, .readOnly)
    }
    guard let mine = CVPixelBufferGetBaseAddress(self), let others = CVPixelBufferGetBaseAddress(other) else {
      return false
    }
    // Row by row: what pads them is whatever it was.
    let (bytesPerRow, width) = (CVPixelBufferGetBytesPerRow(self), CVPixelBufferGetWidth(self) * 4)
    return bytesPerRow == CVPixelBufferGetBytesPerRow(other)
      && (0..<CVPixelBufferGetHeight(self)).allSatisfy {
        memcmp(mine + $0 * bytesPerRow, others + $0 * bytesPerRow, width) == 0
      }
  }
}
