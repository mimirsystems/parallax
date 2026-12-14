import AVFoundation
import parallax_inlay

extension VideoFit {
  fileprivate var frameFit: PictureForGlassCanvas.FrameFit {
    switch self {
    case .contain: return .contain
    case .cover: return .cover
    case .fill: return .fill
    }
  }
}

/// A player's frames for the glass over one of its views: the layer that shows them is nothing UIKit or AppKit can draw.
@MainActor final class VideoFramesForGlass {
  /// In SDR, as the rest of the glass: AVFoundation tone maps an HDR video for it.
  private let output = AVPlayerItemVideoOutput(outputSettings: [
    kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
    kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
    AVVideoColorPropertiesKey: [
      AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
      AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
      AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
    ],
  ])
  private weak var item: AVPlayerItem?
  /// The frame last drawn, and where: a paused video has no other for glass that wants another size.
  private var last: (frame: CVPixelBuffer, canvas: PictureForGlassCanvas)?

  func picture(
    of player: VideoPlayerInlay?, _ fit: VideoFit, on canvas: PictureForGlassCanvas
  ) async -> PictureForGlass {
    // A protected video is nobody's to read.
    guard let player, player.props.drm == nil, let shown = player.av.currentItem else {
      stop()
      return .unavailable
    }
    if shown !== item {
      stop()
      shown.add(output)
      item = shown
    }
    let now = output.itemTime(forHostTime: CACurrentMediaTime())
    let new =
      output.hasNewPixelBuffer(forItemTime: now)
      ? output.copyPixelBuffer(forItemTime: now, itemTimeForDisplay: nil) : nil
    guard let frame = new ?? (last?.canvas === canvas ? nil : last?.frame) else { return .same }
    last = (frame, canvas)
    return await canvas.draw(frame, fit.frameFit)
  }

  func stop() {
    item?.remove(output)
    item = nil
    last = nil
  }
}
