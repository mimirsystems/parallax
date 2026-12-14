// Ported from expo/exact packages/maps/apple/Maps.swift @ dab971559dfb6d46160f9fb068a512146c95b8cc (the camera's Web
// Mercator zoom, placing it once the map has a size, markers diffed by id).
// Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.
// The camera's distance ported from LuisThein/apple_maps_flutter
// ios/Classes/MapView/MapViewExtension.swift @ 2848c569b9b45ecb1268b845a188deebee7f79ae. Copyright (c) 2019, Luis
// Thein. BSD-2-Clause, see third_party/apple_maps_flutter/LICENSE.
// Taps ported from react-native-maps/react-native-maps ios/AirMaps/AIRMapManager.m @
// 39c6fd177d6c91ea087fcf083fd484f2499b6ea8 (Objective-C to Swift). Copyright (c) 2015 Airbnb. MIT, see
// third_party/react-native-maps/LICENSE.

import MapKit
import parallax_inlay

#if canImport(UIKit)
import UIKit

typealias TapRecognizer = UITapGestureRecognizer
typealias Recognizer = UIGestureRecognizer
typealias RecognizerDelegate = UIGestureRecognizerDelegate
#else
import AppKit

typealias TapRecognizer = NSClickGestureRecognizer
typealias Recognizer = NSGestureRecognizer
typealias RecognizerDelegate = NSGestureRecognizerDelegate
#endif

extension MapCoordinate {
  fileprivate init(_ at: CLLocationCoordinate2D) { self.init(latitude: at.latitude, longitude: at.longitude) }
  fileprivate var coordinate: CLLocationCoordinate2D {
    CLLocationCoordinate2D(latitude: latitude, longitude: longitude)
  }
}

extension MapStyle {
  @available(macOS 13.0, *)
  fileprivate var configuration: MKMapConfiguration {
    switch self {
    case .standard: return MKStandardMapConfiguration()
    case .muted: return MKStandardMapConfiguration(elevationStyle: .flat, emphasisStyle: .muted)
    case .satellite: return MKImageryMapConfiguration()
    case .hybrid: return MKHybridMapConfiguration()
    }
  }

  /// Before macOS 13.
  fileprivate var type: MKMapType {
    switch self {
    case .standard: return .standard
    case .muted: return .mutedStandard
    case .satellite: return .satellite
    case .hybrid: return .hybrid
    }
  }
}

private final class Pin: MKPointAnnotation {
  var marker: MapMarker {
    didSet {
      // MapKit hears a change here and moves the pin; the same value would restart that.
      if marker.coordinate != oldValue.coordinate { coordinate = marker.coordinate.coordinate }
      if marker.title != oldValue.title { title = marker.title }
    }
  }

  init(_ marker: MapMarker) {
    self.marker = marker
    super.init()
    coordinate = marker.coordinate.coordinate
    title = marker.title
  }
}

/// How a line or an area is drawn, which MapKit asks for by the shape.
private struct Stroke {
  let color: PlatformColor
  let width: Double
  var fill: PlatformColor?
}

/// Told after each layout: a camera asked before the map had a size is placed then.
private final class PartedMap: MKMapView {
  var laidOut: () -> Void = {}
  #if canImport(UIKit)
  override func layoutSubviews() {
    super.layoutSubviews()
    laidOut()
  }
  #else
  override func layout() {
    super.layout()
    laidOut()
  }
  #endif
}

final class MapViewInlay: MapViewInlayBase {
  /// Who a change of region belongs to.
  private enum Motion {
    case person
    /// A `fly_to` on its way.
    case flying
    /// The app's own move, which MapKit reports while it is made.
    case placing
  }

  private let map = PartedMap()
  /// Where the app or the person put it last: what it returns to when its size changes.
  private var camera = MapCamera()
  private var motion = Motion.person
  private var placedSize = CGSize.zero
  private var strokes: [ObjectIdentifier: Stroke] = [:]
  private var lines: [String: (line: MapLine, shape: MKPolyline)] = [:]
  private var areas: [String: (area: MapArea, shape: MKPolygon)] = [:]

  override var view: PlatformView { map }

  override init() {
    super.init()
    map.delegate = self
    map.laidOut = { [weak self] in
      guard let self, map.bounds.size != placedSize else { return }
      place()
    }
    // The second tap of two zooms. Of both, only the single one says anything.
    let taps = [2, 1].map { count in
      let tap = TapRecognizer(target: self, action: count == 1 ? #selector(tapped(_:)) : nil)
      tap.delegate = self
      #if canImport(UIKit)
      tap.numberOfTapsRequired = count
      tap.cancelsTouchesInView = false
      #else
      tap.numberOfClicksRequired = count
      tap.delaysPrimaryMouseButtonEvents = false
      #endif
      return tap
    }
    for tap in taps { map.addGestureRecognizer(tap) }
    #if canImport(UIKit)
    // `insets` says it all: the safe area is the app's to add.
    map.insetsLayoutMarginsFromSafeArea = false
    #else
    map.showsZoomControls = true
    #endif
  }

  // MARK: - Camera

  /// Metres from the camera to `center` at `zoom`. MapKit's world is `MKMapSize.world.width` (2^28) map points wide,
  /// which is 256 × 2^20, so at zoom z one point spans 2^(20 - z) map points; its camera sees 30° from top to bottom.
  private func distance(_ center: CLLocationCoordinate2D, _ zoom: Double) -> Double {
    let height = Double(map.bounds.height) * pow(2, 20 - zoom) * MKMetersPerMapPointAtLatitude(center.latitude)
    return height / 2 / tan(.pi * (15 / 180.0))
  }

  /// The camera as it stands.
  private var actual: MapCamera {
    let center = map.centerCoordinate
    let zoom = log2(distance(center, 0) / map.camera.centerCoordinateDistance)
    return MapCamera(
      center: MapCoordinate(center), zoomLevel: zoom, bearingDegrees: map.camera.heading,
      pitchDegrees: Double(map.camera.pitch))
  }

  private func place(animated: Bool = false) {
    guard map.bounds.width > 0, map.bounds.height > 0 else { return }
    placedSize = map.bounds.size
    motion = animated ? .flying : .placing
    let center = camera.center.coordinate
    map.setCamera(
      MKMapCamera(
        lookingAtCenter: center, fromDistance: distance(center, camera.zoomLevel), pitch: camera.pitchDegrees,
        heading: camera.bearingDegrees),
      animated: animated)
    if !animated { motion = .person }
  }

  override func setCamera(_ camera: MapCamera) {
    guard camera != self.camera else { return }
    self.camera = camera
    place()
  }

  override func animateCameraTo(_ value: MapCamera) {
    camera = value
    // MapKit reports no change, and so no end, for a flight to where it is.
    guard placedSize != .zero, isOff(from: value) else { return }
    place(animated: true)
  }

  /// Whether the map shows another place than `camera`, by more than MapKit's own rounding.
  private func isOff(from camera: MapCamera) -> Bool {
    let now = actual
    let points = map.convert(camera.center.coordinate, toPointTo: map)
    let middle = map.convert(now.center.coordinate, toPointTo: map)
    let turn = abs(now.bearingDegrees - camera.bearingDegrees).truncatingRemainder(dividingBy: 360)
    return hypot(points.x - middle.x, points.y - middle.y) > 1 || abs(now.zoomLevel - camera.zoomLevel) > 0.01
      || min(turn, 360 - turn) > 0.5 || abs(now.pitchDegrees - camera.pitchDegrees) > 0.5
  }

  // MARK: - Props

  override func setStyle(_ style: MapStyle) {
    if #available(macOS 13.0, *) {
      map.preferredConfiguration = style.configuration
    } else {
      map.mapType = style.type
    }
  }

  override func setShowUserLocation(_ userLocation: Bool) { map.showsUserLocation = userLocation }
  override func setScrollGestureEnabled(_ scroll: Bool) { map.isScrollEnabled = scroll }
  override func setZoomGestureEnabled(_ zoom: Bool) { map.isZoomEnabled = zoom }
  override func setRotateGestureEnabled(_ rotate: Bool) { map.isRotateEnabled = rotate }
  override func setPitchGestureEnabled(_ pitch: Bool) { map.isPitchEnabled = pitch }

  override func setContentInsets(_ insets: PlatformInsets) {
    // MapKit centres in what these leave, and keeps its compass and legal line there.
    #if canImport(UIKit)
    map.layoutMargins = insets
    #else
    map.additionalSafeAreaInsets = insets
    #endif
    place()
  }

  /// Diff markers by id so live updates keep annotation identity and avoid flicker.
  override func setMarkers(_ markers: [MapMarker]) {
    let pins = map.annotations.compactMap { $0 as? Pin }
    let next = Dictionary(markers.map { ($0.id, $0) }, uniquingKeysWith: { $1 })
    var known: Set<String> = []
    for pin in pins {
      guard let marker = next[pin.marker.id] else { continue }
      known.insert(marker.id)
      guard marker != pin.marker else { continue }
      pin.marker = marker
      if let view = map.view(for: pin) as? MKMarkerAnnotationView { configure(view, pin) }
    }
    map.removeAnnotations(pins.filter { next[$0.marker.id] == nil })
    map.addAnnotations(next.values.filter { !known.contains($0.id) }.map(Pin.init))
  }

  private func configure(_ view: MKMarkerAnnotationView, _ pin: Pin) {
    view.annotation = pin
    view.canShowCallout = false
    view.markerTintColor = pin.marker.color
    // Every marker shows: the app has the only say in which there are.
    view.displayPriority = .required
  }

  override func setLines(_ lines: [MapLine]) {
    let next = Dictionary(lines.map { ($0.id, $0) }, uniquingKeysWith: { $1 })
    for (id, shown) in self.lines where next[id] != shown.line {
      remove(shown.shape)
      self.lines[id] = nil
    }
    for line in lines where self.lines[line.id] == nil {
      let points = line.points.map(\.coordinate)
      let shape = MKPolyline(coordinates: points, count: points.count)
      self.lines[line.id] = (line, shape)
      add(shape, Stroke(color: line.color, width: line.width))
    }
  }

  override func setAreas(_ areas: [MapArea]) {
    let next = Dictionary(areas.map { ($0.id, $0) }, uniquingKeysWith: { $1 })
    for (id, shown) in self.areas where next[id] != shown.area {
      remove(shown.shape)
      self.areas[id] = nil
    }
    for area in areas where self.areas[area.id] == nil {
      let points = area.points.map(\.coordinate)
      let shape = MKPolygon(coordinates: points, count: points.count)
      self.areas[area.id] = (area, shape)
      add(shape, Stroke(color: area.strokeColor, width: area.strokeWidth, fill: area.fillColor))
    }
  }

  private func add(_ shape: MKOverlay, _ stroke: Stroke) {
    strokes[ObjectIdentifier(shape)] = stroke
    map.addOverlay(shape, level: .aboveRoads)
  }

  private func remove(_ shape: MKOverlay) {
    strokes[ObjectIdentifier(shape)] = nil
    map.removeOverlay(shape)
  }

  // MARK: - Taps

  @objc private func tapped(_ tap: Recognizer) {
    let at = tap.location(in: map)
    #if canImport(UIKit)
    var hit = map.hitTest(at, with: nil)
    #else
    var hit = map.hitTest(map.convert(at, to: map.superview))
    #endif
    // A pin's tap is `marker_tapped`'s.
    while let view = hit, view !== map {
      if view is MKAnnotationView { return }
      hit = view.superview
    }
    sendMapTappedEvent(MapCoordinate(map.convert(at, toCoordinateFrom: map)))
  }

  #if canImport(AppKit)
  // MARK: - The picture for glass

  /// What a snapshot of the map shows.
  private struct Scenery: Equatable {
    let camera: MapCamera
    let size: CGSize
    let style: MapStyle
    let appearance: NSAppearance.Name
  }
  private var snapshot: (scenery: Scenery, image: CGImage)?

  /// The pins and controls over MapKit's own snapshot: Metal draws the map itself, which AppKit leaves out. A snapshot
  /// takes a quarter of a second, off the main thread, so there is one per place and the glass trails a map in motion.
  override func takePictureForGlass(on canvas: PictureForGlassCanvas) async -> PictureForGlass {
    let scenery = Scenery(
      camera: actual, size: map.bounds.size, style: props.style, appearance: map.effectiveAppearance.name)
    if snapshot?.scenery != scenery {
      let options = MKMapSnapshotter.Options()
      options.camera = map.camera
      options.size = scenery.size
      options.appearance = map.effectiveAppearance
      if #available(macOS 14.0, *) {
        options.preferredConfiguration = map.preferredConfiguration
      } else {
        options.mapType = props.style.type
      }
      // Without a network, or asked too often, it fails: the last one stays until the next picture asks again.
      let image = try? await MKMapSnapshotter(options: options).start().image
      if let bitmap = image?.cgImage(forProposedRect: nil, context: nil, hints: nil) { snapshot = (scenery, bitmap) }
    }
    guard let snapshot else { return .unavailable }
    return await canvas.drawView(over: snapshot.image)
  }

  override func pictureForGlassNoLongerWanted() { snapshot = nil }
  #endif

  override func willBeDestroyed() {
    super.willBeDestroyed()
    map.delegate = nil
    map.laidOut = {}
    map.showsUserLocation = false
    map.removeAnnotations(map.annotations)
    map.removeOverlays(map.overlays)
  }
}

extension MapViewInlay: RecognizerDelegate {
  func gestureRecognizer(_ recognizer: Recognizer, shouldRecognizeSimultaneouslyWith other: Recognizer) -> Bool { true }

  func gestureRecognizer(_ recognizer: Recognizer, shouldRequireFailureOf other: Recognizer) -> Bool {
    guard recognizer.delegate === other.delegate, let single = recognizer as? TapRecognizer else { return false }
    #if canImport(UIKit)
    return single.numberOfTapsRequired == 1
    #else
    return single.numberOfClicksRequired == 1
    #endif
  }
}

extension MapViewInlay: MKMapViewDelegate {
  func mapView(_ mapView: MKMapView, regionDidChangeAnimated animated: Bool) {
    switch motion {
    case .placing: return
    case .flying: motion = .person
    case .person:
      guard placedSize != .zero, map.bounds.size == placedSize, isOff(from: camera) else { return }
      camera = actual
      sendCameraMovedByUserEvent(camera)
    }
  }

  func mapView(_ mapView: MKMapView, didSelect view: MKAnnotationView) {
    guard let pin = view.annotation as? Pin else { return }
    sendMarkerTappedEvent(pin.marker.id)
    // Which one is chosen is the app's to show; and a pin still selected would not hear its next tap.
    mapView.deselectAnnotation(pin, animated: false)
  }

  func mapView(_ mapView: MKMapView, viewFor annotation: MKAnnotation) -> MKAnnotationView? {
    guard let pin = annotation as? Pin else { return nil }
    let view =
      mapView.dequeueReusableAnnotationView(withIdentifier: "marker") as? MKMarkerAnnotationView
      ?? MKMarkerAnnotationView(annotation: pin, reuseIdentifier: "marker")
    configure(view, pin)
    return view
  }

  func mapView(_ mapView: MKMapView, rendererFor overlay: MKOverlay) -> MKOverlayRenderer {
    let renderer: MKOverlayPathRenderer
    switch overlay {
    case let line as MKPolyline: renderer = MKPolylineRenderer(polyline: line)
    case let area as MKPolygon: renderer = MKPolygonRenderer(polygon: area)
    default: return MKOverlayRenderer(overlay: overlay)
    }
    if let stroke = strokes[ObjectIdentifier(overlay)] {
      renderer.strokeColor = stroke.color
      renderer.lineWidth = stroke.width
      renderer.fillColor = stroke.fill
    }
    return renderer
  }

  func mapViewDidFinishRenderingMap(_ mapView: MKMapView, fullyRendered: Bool) { firstFrameDrawn() }

  /// No network: the map still shows its grid, pins and what it has cached, and loads the rest later.
  func mapViewDidFailLoadingMap(_ mapView: MKMapView, withError error: Error) {
    firstFrameDrawn()
    sendLoadingFailedEvent(error.localizedDescription)
  }
}
