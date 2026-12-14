// Ported from expo/expo packages/expo-camera/ios/ExpoCamera/Current/CameraSessionManager.swift, BarcodeScanner.swift,
// BarcodeScannerUtils.swift, CameraPhotoCapture.swift and Common/DeviceDiscovery.swift @
// 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright 2015-present 650 Industries. MIT, see third_party/expo/LICENSE.
// The photo's turn and mirroring ported from expo/exact packages/camera/apple/Camera.swift (`PhotoOutput`) @
// dab971559dfb6d46160f9fb068a512146c95b8cc. Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see
// third_party/exact/LICENSE.

import AVFoundation

/// Barcode formats and what AVFoundation calls them: a row adds one.
private let codeTypes: [(format: BarcodeFormat, type: AVMetadataObject.ObjectType)] = [
  (.qr, .qr),
  (.ean13, .ean13),
  (.ean8, .ean8),
  (.code128, .code128),
  (.code39, .code39),
  (.pdf417, .pdf417),
  (.aztec, .aztec),
  (.dataMatrix, .dataMatrix),
]

/// A capture session and what hangs on it. Everything but `session` itself is touched on `queue` only: starting and
/// configuring a session block for up to a second.
final class CameraRig: NSObject, @unchecked Sendable {
  let session = AVCaptureSession()
  private let queue = DispatchQueue(label: "parallax.inlay.camera")
  private weak var camera: CameraSessionInlay?
  private var input: AVCaptureDeviceInput?
  private let photos = AVCapturePhotoOutput()
  private var codes: AVCaptureOutput?
  /// The session's frames for the glass over a preview. Added with the first glass, and quiet while there is none.
  private let frames = AVCaptureVideoDataOutput()
  private var newestFrame: CVPixelBuffer?
  /// The codes in the last frame, each told when it came into view.
  private var inView: [ScannedBarcode] = []
  private var errorObserver: NSObjectProtocol?

  init(_ camera: CameraSessionInlay) {
    self.camera = camera
    super.init()
    errorObserver = NotificationCenter.default.addObserver(
      forName: .AVCaptureSessionRuntimeError, object: session, queue: nil
    ) { [weak self] notification in
      self?.recover(from: notification.userInfo?[AVCaptureSessionErrorKey] as? AVError)
    }
  }

  private func recover(from error: AVError?) {
    #if canImport(UIKit)
    if error?.code == .mediaServicesWereReset {
      queue.async { if !self.session.isRunning { self.session.startRunning() } }
      return
    }
    #endif
    camera?.sendCameraFailedEvent(error?.localizedDescription ?? "the camera stopped")
  }

  // MARK: - Setting up

  /// Makes the session what `props` say.
  func apply(_ props: CameraSessionProps) {
    queue.async {
      guard props.running else {
        if self.session.isRunning { self.session.stopRunning() }
        return
      }
      // As a web page's camera does, the first use asks; whatever the answer, the props of that moment are tried.
      if AVCaptureDevice.authorizationStatus(for: .video) == .notDetermined {
        AVCaptureDevice.requestAccess(for: .video) { _ in
          DispatchQueue.main.async { self.camera?.propsChanged() }
        }
        return
      }
      do {
        try self.configure(props)
        if !self.session.isRunning { self.session.startRunning() }
        // The torch goes out when a session starts.
        try self.adjust(props)
      } catch {
        self.camera?.sendCameraFailedEvent(error.localizedDescription)
      }
    }
  }

  private struct Failure: LocalizedError {
    let errorDescription: String?
  }

  private func configure(_ props: CameraSessionProps) throws {
    guard AVCaptureDevice.authorizationStatus(for: .video) == .authorized else {
      throw Failure(errorDescription: "the app has no permission to use the camera")
    }
    guard let device = Self.device(props.facing) else {
      throw Failure(errorDescription: "this device has no camera to use")
    }
    session.beginConfiguration()
    defer { session.commitConfiguration() }
    if device.uniqueID != input?.device.uniqueID {
      if let input { session.removeInput(input) }
      input = nil
      let next = try AVCaptureDeviceInput(device: device)
      guard session.canAddInput(next) else { throw Failure(errorDescription: "the camera can't be used now") }
      session.addInput(next)
      input = next
      DispatchQueue.main.async { [weak camera] in camera?.turn(with: device) }
    }
    if session.canSetSessionPreset(.photo) { session.sessionPreset = .photo }
    if !session.outputs.contains(photos), session.canAddOutput(photos) { session.addOutput(photos) }
    try scan(props.scannedBarcodeFormats)
  }

  private static func device(_ facing: CameraFacing) -> AVCaptureDevice? {
    #if canImport(UIKit)
    let lenses = AVCaptureDevice.DiscoverySession(
      deviceTypes: [.builtInWideAngleCamera, .builtInTripleCamera, .builtInDualWideCamera, .builtInTrueDepthCamera],
      mediaType: .video, position: facing == .back ? .back : .front
    ).devices
    return lenses.first(where: switchesForCloseUps) ?? lenses.first
    #else
    // A Mac's cameras mostly don't say which way they look: the one the person chose, then.
    return AVCaptureDevice.default(for: .video)
    #endif
  }

  #if canImport(UIKit)
  /// AVFoundation switches to the ultra-wide for close-ups only when it focuses closer than the wide lens.
  private static func switchesForCloseUps(_ device: AVCaptureDevice) -> Bool {
    let lenses = device.constituentDevices
    guard let ultraWide = lenses.first(where: { $0.deviceType == .builtInUltraWideCamera }),
      let wide = lenses.first(where: { $0.deviceType == .builtInWideAngleCamera })
    else { return false }
    return ultraWide.minimumFocusDistance > 0 && ultraWide.minimumFocusDistance < wide.minimumFocusDistance
  }

  /// On a virtual device with an ultra-wide, zoom factor 1 is the ultra-wide. The wide lens takes over at the first
  /// switch-over factor.
  private static func wideLensZoomFactor(_ device: AVCaptureDevice) -> CGFloat {
    guard device.constituentDevices.contains(where: { $0.deviceType == .builtInUltraWideCamera }),
      let switchOver = device.virtualDeviceSwitchOverVideoZoomFactors.first
    else { return 1 }
    return CGFloat(truncating: switchOver)
  }
  #endif

  private func adjust(_ props: CameraSessionProps) throws {
    guard let device = input?.device else { return }
    try device.lockForConfiguration()
    defer { device.unlockForConfiguration() }
    let torch: AVCaptureDevice.TorchMode = props.torchOn ? .on : .off
    if device.hasTorch, device.isTorchModeSupported(torch), device.torchMode != torch { device.torchMode = torch }
    // A Mac's cameras have no zoom factor.
    #if canImport(UIKit)
    let zoom = Self.wideLensZoomFactor(device) * props.zoomFactor
    let limits = device.minAvailableVideoZoomFactor...device.maxAvailableVideoZoomFactor
    device.videoZoomFactor = min(max(zoom, limits.lowerBound), limits.upperBound)
    #endif
  }

  // MARK: - Codes

  private func scan(_ formats: [BarcodeFormat]) throws {
    guard !formats.isEmpty else {
      if let codes { session.removeOutput(codes) }
      codes = nil
      inView = []
      return
    }
    guard #available(macOS 13.0, *) else {
      throw Failure(errorDescription: "scanning codes needs macOS 13")
    }
    let output = codes as? AVCaptureMetadataOutput ?? AVCaptureMetadataOutput()
    if codes == nil {
      output.setMetadataObjectsDelegate(self, queue: queue)
      guard session.canAddOutput(output) else { throw Failure(errorDescription: "this camera can't scan codes") }
      session.addOutput(output)
      codes = output
    }
    // It throws, in Objective-C, for a type it doesn't have.
    let available = output.availableMetadataObjectTypes
    output.metadataObjectTypes = codeTypes.filter { formats.contains($0.format) && available.contains($0.type) }
      .map(\.type)
  }

  // MARK: - Frames

  /// The newest frame since the last call, turned as `preview` is. From the first call on the session has frames to
  /// give, until `stopFrames`.
  func takeFrame(like preview: AVCaptureConnection?) async -> CVPixelBuffer? {
    let mirrored = preview?.isVideoMirrored ?? false
    var angle: CGFloat?
    if #available(macOS 14.0, *) { angle = preview?.videoRotationAngle }
    return await withCheckedContinuation { [angle] done in
      queue.async {
        if !self.session.outputs.contains(self.frames), self.session.canAddOutput(self.frames) {
          self.frames.setSampleBufferDelegate(self, queue: self.queue)
          self.session.addOutput(self.frames)
        }
        if let connection = self.frames.connection(with: .video) {
          if !connection.isEnabled { connection.isEnabled = true }
          if connection.isVideoMirroringSupported, connection.isVideoMirrored != mirrored {
            connection.automaticallyAdjustsVideoMirroring = false
            connection.isVideoMirrored = mirrored
          }
          if #available(macOS 14.0, *), let angle, connection.videoRotationAngle != angle,
            connection.isVideoRotationAngleSupported(angle)
          {
            connection.videoRotationAngle = angle
          }
        }
        done.resume(returning: self.newestFrame)
        self.newestFrame = nil
      }
    }
  }

  func stopFrames() {
    queue.async {
      self.frames.connection(with: .video)?.isEnabled = false
      self.newestFrame = nil
    }
  }

  // MARK: - Photos

  func capture() {
    queue.async {
      guard self.session.isRunning, let connection = self.photos.connection(with: .video), connection.isActive,
        let device = self.input?.device
      else {
        self.camera?.sendCameraFailedEvent("the camera is not running")
        return
      }
      // The capture turned upright as the person holds the device, and a front camera's photo not mirrored.
      if #available(macOS 14.0, *) {
        let angle = AVCaptureDevice.RotationCoordinator(device: device, previewLayer: nil)
          .videoRotationAngleForHorizonLevelCapture
        if connection.isVideoRotationAngleSupported(angle) { connection.videoRotationAngle = angle }
      }
      if connection.isVideoMirroringSupported {
        connection.automaticallyAdjustsVideoMirroring = false
        connection.isVideoMirrored = false
      }
      let codec: AVVideoCodecType = self.photos.availablePhotoCodecTypes.contains(.hevc) ? .hevc : .jpeg
      self.photos.capturePhoto(with: AVCapturePhotoSettings(format: [AVVideoCodecKey: codec]), delegate: self)
    }
  }

  // MARK: - The end

  func stop() {
    if let errorObserver { NotificationCenter.default.removeObserver(errorObserver) }
    queue.async {
      // Stop before deconfiguring. Removing inputs and outputs from a session that is still running rebuilds the
      // capture graph just to tear it down.
      if self.session.isRunning { self.session.stopRunning() }
      self.session.beginConfiguration()
      for input in self.session.inputs { self.session.removeInput(input) }
      for output in self.session.outputs { self.session.removeOutput(output) }
      self.session.commitConfiguration()
    }
  }
}

extension CameraRig: AVCaptureVideoDataOutputSampleBufferDelegate {
  func captureOutput(
    _ output: AVCaptureOutput, didOutput sampleBuffer: CMSampleBuffer, from connection: AVCaptureConnection
  ) {
    newestFrame = CMSampleBufferGetImageBuffer(sampleBuffer)
  }
}

@available(macOS 13.0, *)
extension CameraRig: AVCaptureMetadataOutputObjectsDelegate {
  func metadataOutput(
    _ output: AVCaptureMetadataOutput, didOutput metadataObjects: [AVMetadataObject],
    from connection: AVCaptureConnection
  ) {
    let seen = metadataObjects.compactMap { object -> ScannedBarcode? in
      guard let code = object as? AVMetadataMachineReadableCodeObject, let text = code.stringValue,
        let row = codeTypes.first(where: { $0.type == code.type })
      else { return nil }
      return ScannedBarcode(format: row.format, text: text)
    }
    for code in seen where !inView.contains(code) { camera?.sendBarcodeScannedEvent(code) }
    inView = seen
  }
}

extension CameraRig: AVCapturePhotoCaptureDelegate {
  func photoOutput(_ output: AVCapturePhotoOutput, didFinishProcessingPhoto photo: AVCapturePhoto, error: Error?) {
    guard error == nil, let data = photo.fileDataRepresentation() else {
      camera?.sendCameraFailedEvent(error?.localizedDescription ?? "the photo came out empty")
      return
    }
    // As `capture` chose.
    let isHeic = output.availablePhotoCodecTypes.contains(.hevc)
    let file = FileManager.default.temporaryDirectory
      .appendingPathComponent(UUID().uuidString)
      .appendingPathExtension(isHeic ? "heic" : "jpg")
    DispatchQueue.global(qos: .userInitiated).async { [weak camera] in
      do {
        try data.write(to: file)
        camera?.sendPhotoCapturedEvent(file.path)
      } catch {
        camera?.sendCameraFailedEvent(error.localizedDescription)
      }
    }
  }
}
