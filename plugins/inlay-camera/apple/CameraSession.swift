// The preview's turn ported from expo/expo packages/expo-camera/ios/ExpoCamera/Current/CameraView.swift @
// 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright 2015-present 650 Industries. MIT, see third_party/expo/LICENSE.

import AVFoundation
import parallax_inlay

/// A capture session, whoever shows its preview.
final class CameraSessionInlay: CameraSessionInlayBase {
  private(set) lazy var rig = CameraRig(self)
  private let previews = NSHashTable<CameraPreviewInlay>.weakObjects()
  private var device: AVCaptureDevice?

  override func propsChanged() { rig.apply(props) }
  override func capturePhoto() { rig.capture() }
  override func willBeDestroyed() { rig.stop() }

  func join(_ preview: CameraPreviewInlay) {
    previews.add(preview)
    if let device { preview.turn(with: device) }
  }

  func leave(_ preview: CameraPreviewInlay) { previews.remove(preview) }

  /// The session has another camera.
  func turn(with device: AVCaptureDevice) {
    self.device = device
    for preview in previews.allObjects { preview.turn(with: device) }
  }
}

/// A session's preview. Several may show one.
final class CameraPreviewInlay: CameraPreviewInlayBase {
  private let place = CoreAnimationLayerView()
  private let preview = AVCaptureVideoPreviewLayer()
  private var camera: CameraSessionInlay?
  private var previewObserver: NSKeyValueObservation?
  /// An `AVCaptureDevice.RotationCoordinator`, from macOS 14.
  private var rotation: NSObject?
  private var rotationObserver: NSKeyValueObservation?

  override var view: PlatformView { place }

  override init() {
    super.init()
    preview.videoGravity = .resizeAspectFill
    place.hostedLayer = preview
  }

  override func setSession(_ camera: CameraSessionInlay?) {
    guard camera !== self.camera else { return }
    leave()
    self.camera = camera
    preview.session = camera?.rig.session
    camera?.join(self)
    #if canImport(UIKit)
    previewObserver = preview.observe(\.isPreviewing, options: .initial) { [weak self] preview, _ in
      if preview.isPreviewing { self?.firstFrameDrawn() }
    }
    #else
    // macOS doesn't say when the preview begins: with the session, but for a frame or two.
    previewObserver = camera?.rig.session.observe(\.isRunning, options: .initial) { [weak self] session, _ in
      if session.isRunning { self?.firstFrameDrawn() }
    }
    #endif
  }

  /// Keeps the picture level as the device turns.
  func turn(with device: AVCaptureDevice) {
    guard #available(macOS 14.0, *) else { return }
    let coordinator = AVCaptureDevice.RotationCoordinator(device: device, previewLayer: preview)
    rotation = coordinator
    rotationObserver = coordinator.observe(\.videoRotationAngleForHorizonLevelPreview, options: .initial) {
      [weak self] coordinator, _ in
      let angle = coordinator.videoRotationAngleForHorizonLevelPreview
      MainActor.assumeIsolated {
        guard let connection = self?.preview.connection, connection.isVideoRotationAngleSupported(angle) else { return }
        connection.videoRotationAngle = angle
      }
    }
  }

  /// Out of sight nothing is drawn; the session, with its photos and codes, runs on.
  override func screenProximityChanged(_ proximity: ScreenProximity) {
    preview.connection?.isEnabled = proximity != .far
  }

  override func takePictureForGlass(on canvas: PictureForGlassCanvas) async -> PictureForGlass {
    guard let camera else { return .unavailable }
    guard let frame = await camera.rig.takeFrame(like: preview.connection) else { return .same }
    return await canvas.draw(frame, .cover)
  }

  /// Another preview of the session with glass over it has the frames back with its next picture.
  override func pictureForGlassNoLongerWanted() { camera?.rig.stopFrames() }

  private func leave() {
    camera?.leave(self)
    camera = nil
    previewObserver = nil
    rotationObserver = nil
    rotation = nil
    preview.session = nil
  }

  override func willBeDestroyed() {
    super.willBeDestroyed()
    leave()
  }
}
