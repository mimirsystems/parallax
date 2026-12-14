import AVKit
import parallax_inlay

extension VideoFit {
  var gravity: AVLayerVideoGravity {
    switch self {
    case .contain: return .resizeAspect
    case .cover: return .resizeAspectFill
    case .fill: return .resize
    }
  }
}

/// One player's picture on a layer. While picture in picture is up the player keeps this, so it goes on when the view
/// it left goes to another inlay; the next inlay of that player takes it back.
@MainActor private final class Picture: NSObject, @preconcurrency AVPictureInPictureControllerDelegate {
  let player: VideoPlayerInlay
  let layer: AVPlayerLayer
  weak var viewer: VideoViewInlay?
  private var controller: AVPictureInPictureController?
  private var observers: [NSKeyValueObservation] = []
  /// Asked for before the OS was ready for it.
  private var isWanted = false

  init(_ player: VideoPlayerInlay) {
    self.player = player
    layer = AVPlayerLayer(player: player.av)
    super.init()
    observers = [
      layer.observe(\.isReadyForDisplay, options: .initial) { [weak self] _, _ in
        DispatchQueue.main.async { self?.refresh() }
      }
    ]
  }

  var isOutside: Bool { player.outside === self }

  func refresh() {
    if layer.isReadyForDisplay { viewer?.firstFrameDrawn() }
    if isWanted, let controller, controller.isPictureInPicturePossible {
      isWanted = false
      controller.startPictureInPicture()
    }
  }

  func setAutomatic(_ automatic: Bool) {
    // macOS has no such thing.
    #if canImport(UIKit)
    if automatic { makeController() }
    controller?.canStartPictureInPictureAutomaticallyFromInline = automatic
    #endif
  }

  private func makeController() {
    guard controller == nil, let made = AVPictureInPictureController(playerLayer: layer) else { return }
    made.delegate = self
    controller = made
    observers.append(
      made.observe(\.isPictureInPicturePossible) { [weak self] _, _ in
        DispatchQueue.main.async { self?.refresh() }
      })
  }

  func enter() {
    guard AVPictureInPictureController.isPictureInPictureSupported() else { return }
    makeController()
    isWanted = true
    refresh()
  }

  func exit() {
    isWanted = false
    controller?.stopPictureInPicture()
  }

  func pictureInPictureControllerWillStartPictureInPicture(_ controller: AVPictureInPictureController) {
    // Before the app is in the background, where a player that shows nowhere is paused.
    player.outside = self
    viewer?.sendPictureInPictureChangedEvent(true)
  }

  func pictureInPictureController(
    _ controller: AVPictureInPictureController, failedToStartPictureInPictureWithError error: Error
  ) {
    comeBack()
  }

  func pictureInPictureControllerDidStopPictureInPicture(_ controller: AVPictureInPictureController) { comeBack() }

  private func comeBack() {
    if isOutside { player.outside = nil }
    viewer?.sendPictureInPictureChangedEvent(false)
  }

  func pictureInPictureController(
    _ controller: AVPictureInPictureController,
    restoreUserInterfaceForPictureInPictureStopWithCompletionHandler completionHandler: @escaping (Bool) -> Void
  ) {
    completionHandler(viewer != nil)
  }
}

final class VideoViewInlay: VideoViewInlayBase {
  private let place = CoreAnimationLayerView()
  private var picture: Picture?
  private lazy var framesForGlass = VideoFramesForGlass()

  override var view: PlatformView { place }

  override func setPlayer(_ player: VideoPlayerInlay?) {
    guard player !== picture?.player else { return }
    leave()
    guard let player else { return }
    if let outside = player.outside as? Picture, outside.viewer == nil {
      picture = outside
      sendPictureInPictureChangedEvent(true)
    } else {
      picture = Picture(player)
    }
    picture?.viewer = self
    place.hostedLayer = picture?.layer
    picture?.refresh()
  }

  override func propsChanged() {
    picture?.layer.videoGravity = props.fit.gravity
    picture?.setAutomatic(props.autoPictureInPicture)
  }

  override func enterPictureInPicture() { picture?.enter() }
  override func exitPictureInPicture() { picture?.exit() }

  /// Out of sight is back in the pool, which must not keep a player. The next inlay sends its own.
  override func screenProximityChanged(_ proximity: ScreenProximity) {
    if proximity == .far { leave() }
  }

  private func leave() {
    if picture?.isOutside == true { sendPictureInPictureChangedEvent(false) }
    place.hostedLayer = nil
    picture?.viewer = nil
    picture = nil
  }

  override func takePictureForGlass(on canvas: PictureForGlassCanvas) async -> PictureForGlass {
    await framesForGlass.picture(of: picture?.player, props.fit, on: canvas)
  }

  override func pictureForGlassNoLongerWanted() { framesForGlass.stop() }

  override func willBeDestroyed() {
    super.willBeDestroyed()
    leave()
  }
}
