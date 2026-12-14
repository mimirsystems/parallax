// The UIKit half ported from expo/expo packages/expo-video/ios/VideoView.swift, OrientationAVPlayerViewController.swift
// and OrientationAVPlayerViewControllerWrapper.swift @ 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright 2023-present
// 650 Industries. MIT, see third_party/expo/LICENSE.

import AVKit
import parallax_inlay

/// `AVPlayerViewController` on iOS, `AVPlayerView` on macOS. In full screen and picture in picture the player keeps it,
/// so that goes on when the view it left goes to another inlay.
@MainActor private final class Controls: NSObject {
  #if canImport(UIKit)
  let controller = AVPlayerViewController()
  var view: UIView { controller.view }
  #else
  let controller = AVPlayerView()
  var view: NSView { controller }
  #endif
  private(set) var player: VideoPlayerInlay?
  weak var viewer: VideoViewWithControlsInlay?
  private var readyObserver: NSKeyValueObservation?
  private var isFullScreen = false
  private var isInPictureInPicture = false

  override init() {
    super.init()
    // MediaCenter does, for every player.
    controller.updatesNowPlayingInfoCenter = false
    controller.allowsPictureInPicturePlayback = true
    controller.delegate = self
    #if canImport(AppKit)
    controller.controlsStyle = .inline
    controller.showsFullScreenToggleButton = true
    controller.pictureInPictureDelegate = self
    #else
    view.backgroundColor = .clear
    #endif
    readyObserver = controller.observe(\.isReadyForDisplay) { [weak self] _, _ in
      DispatchQueue.main.async { self?.refresh() }
    }
  }

  var isOutside: Bool { isFullScreen || isInPictureInPicture }

  func show(_ player: VideoPlayerInlay?) {
    guard player !== self.player else { return }
    self.player = player
    // Reassigning the same `AVPlayer` tears down and recreates the controller's KVO observers for no benefit.
    controller.player = player?.av
    refresh()
  }

  func refresh() {
    if controller.isReadyForDisplay { viewer?.firstFrameDrawn() }
  }

  private func setOutside(fullScreen: Bool? = nil, pictureInPicture: Bool? = nil) {
    if let fullScreen {
      isFullScreen = fullScreen
      viewer?.sendFullScreenChangedEvent(fullScreen)
    }
    if let pictureInPicture { isInPictureInPicture = pictureInPicture }
    if isOutside { player?.outside = self } else if player?.outside === self { player?.outside = nil }
  }
}

#if canImport(UIKit)
extension Controls: @preconcurrency AVPlayerViewControllerDelegate {
  func playerViewController(
    _ controller: AVPlayerViewController,
    willBeginFullScreenPresentationWithAnimationCoordinator coordinator: UIViewControllerTransitionCoordinator
  ) {
    setOutside(fullScreen: true)
    coordinator.animate(alongsideTransition: nil) { context in
      if context.isCancelled { self.setOutside(fullScreen: false) }
    }
  }

  func playerViewController(
    _ controller: AVPlayerViewController,
    willEndFullScreenPresentationWithAnimationCoordinator coordinator: UIViewControllerTransitionCoordinator
  ) {
    // Platform's behavior is to pause the player when exiting the fullscreen mode. It seems better to continue playing,
    // so we resume the player once the dismissing animation finishes.
    player?.expect(.leavingFullScreen)
    coordinator.animate(alongsideTransition: nil) { context in
      DispatchQueue.main.async { self.player?.release(.leavingFullScreen) }
      if !context.isCancelled { self.setOutside(fullScreen: false) }
    }
  }

  func playerViewControllerWillStartPictureInPicture(_ controller: AVPlayerViewController) {
    setOutside(pictureInPicture: true)
  }

  func playerViewController(
    _ controller: AVPlayerViewController, failedToStartPictureInPictureWithError error: Error
  ) {
    setOutside(pictureInPicture: false)
  }

  func playerViewControllerDidStopPictureInPicture(_ controller: AVPlayerViewController) {
    setOutside(pictureInPicture: false)
  }

  func playerViewController(
    _ controller: AVPlayerViewController,
    restoreUserInterfaceForPictureInPictureStopWithCompletionHandler completionHandler: @escaping (Bool) -> Void
  ) {
    completionHandler(viewer != nil)
  }
}
#else
extension Controls: @preconcurrency AVPlayerViewDelegate, @preconcurrency AVPlayerViewPictureInPictureDelegate {
  func playerViewWillEnterFullScreen(_ playerView: AVPlayerView) { setOutside(fullScreen: true) }
  func playerViewDidExitFullScreen(_ playerView: AVPlayerView) { setOutside(fullScreen: false) }
  func playerViewWillStartPicture(inPicture playerView: AVPlayerView) { setOutside(pictureInPicture: true) }

  func playerView(_ playerView: AVPlayerView, failedToStartPictureInPictureWithError error: Error) {
    setOutside(pictureInPicture: false)
  }

  func playerViewDidStopPicture(inPicture playerView: AVPlayerView) { setOutside(pictureInPicture: false) }

  func playerView(
    _ playerView: AVPlayerView,
    restoreUserInterfaceForPictureInPictureStopWithCompletionHandler completionHandler: @escaping (Bool) -> Void
  ) {
    completionHandler(viewer != nil)
  }
}
#endif

final class VideoViewWithControlsInlay: VideoViewWithControlsInlayBase {
  #if canImport(UIKit)
  /// The controller hears it appear and disappear without a parent: the app's own view controller is GPUI's.
  private final class Place: UIView {
    var moved: (Bool) -> Void = { _ in }

    override func didMoveToWindow() {
      super.didMoveToWindow()
      moved(window != nil)
    }
  }
  private let place = Place()
  #else
  private let place = NSView()
  #endif
  private var controls = Controls()
  private var player: VideoPlayerInlay?
  private lazy var framesForGlass = VideoFramesForGlass()

  override var view: PlatformView { place }

  override init() {
    super.init()
    #if canImport(UIKit)
    place.clipsToBounds = true
    place.moved = { [weak self] appears in self?.appear(appears) }
    #endif
    place.fill(with: controls.view)
    controls.viewer = self
  }

  #if canImport(UIKit)
  private func appear(_ appears: Bool) {
    controls.controller.beginAppearanceTransition(appears, animated: true)
    controls.controller.endAppearanceTransition()
  }
  #endif

  override func setPlayer(_ player: VideoPlayerInlay?) {
    guard player !== self.player else { return }
    leave()
    self.player = player
    guard let player else { return }
    player.controls.add(self)
    if let outside = player.outside as? Controls, outside.viewer == nil { take(outside) }
    controls.show(player)
    if player.showsNoPicture { firstFrameDrawn() }
  }

  override func propsChanged() { controls.controller.videoGravity = props.fit.gravity }

  private func take(_ next: Controls) {
    #if canImport(UIKit)
    if place.window != nil { appear(false) }
    #endif
    controls.viewer = nil
    controls.view.removeFromSuperview()
    controls = next
    next.viewer = self
    place.fill(with: next.view)
    #if canImport(UIKit)
    if place.window != nil { appear(true) }
    #endif
  }

  private func leave() {
    player?.controls.remove(self)
    player = nil
    // The player keeps these until the person is done with them.
    if controls.isOutside { take(Controls()) } else { controls.show(nil) }
  }

  /// Out of sight is back in the pool, which must not keep a player. The next inlay sends its own.
  override func screenProximityChanged(_ proximity: ScreenProximity) {
    if proximity == .far { leave() }
  }

  override func takePictureForGlass(on canvas: PictureForGlassCanvas) async -> PictureForGlass {
    await framesForGlass.picture(of: player, props.fit, on: canvas)
  }

  override func pictureForGlassNoLongerWanted() { framesForGlass.stop() }

  override func willBeDestroyed() {
    super.willBeDestroyed()
    leave()
  }
}
