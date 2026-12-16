// Ported from Expo's packages/expo-location/ios/ExpoLocationObjC/EXLocationTaskConsumer.m (`didRegisterTask`, `setOptions`, the delegate,
// `reset`) and EXBackgroundLocationPermissionRequester.m (the always permission) @ e9e324c. Copyright 2018-present 650 Industries. MIT,
// see third_party/expo/LICENSE. Dropped: ExpoModulesCore's task manager and `EXTaskInterface`, deferred updates (distance and interval),
// activity types, geofencing. Changed: Objective-C to Swift; a fix is JSON through a C callback; `showsBackgroundLocationIndicator` is on
// (the person sees it); the significant-change monitor stays on, so iOS relaunches the app after a move.

import CoreLocation
import Foundation

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxBackgroundLocationDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: a fix (`location`) or a failure (`failed`).
public typealias ParallaxBackgroundLocationEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private var eventSink: ParallaxBackgroundLocationEvent?
private var held: [(String, String)] = []

private func send(_ name: String, _ text: String) {
  guard let eventSink else { return held.append((name, text)) }
  name.withCString { n in text.withCString { eventSink(n, $0) } }
}

private func json(_ location: CLLocation) -> String {
  var out: [String: Any] = [
    "latitude": location.coordinate.latitude, "longitude": location.coordinate.longitude,
    "time": Int(location.timestamp.timeIntervalSince1970 * 1000),
  ]
  if location.horizontalAccuracy >= 0 { out["accuracy"] = location.horizontalAccuracy }
  if location.verticalAccuracy >= 0 { out["altitude"] = location.altitude }
  if location.speed >= 0 { out["speed"] = location.speed }
  if location.course >= 0 { out["heading"] = location.course }
  let data = try? JSONSerialization.data(withJSONObject: out)
  return data.flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
}

private final class Follower: NSObject, CLLocationManagerDelegate {
  let manager = CLLocationManager()
  /// Each answer carries its own id: a timeout answers only its own ask, never a later one.
  var answers: [(id: UUID, answer: (String) -> Void)] = []

  override init() {
    super.init()
    manager.delegate = self
  }

  func word() -> String {
    switch manager.authorizationStatus {
    case .notDetermined: return "not_asked"
    case .restricted: return "restricted"
    case .denied: return "blocked"
    case .authorizedAlways: return "allowed"
    // Only "while using": asking for always may still show Apple's second question.
    default: return "refused"
    }
  }

  func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
    // "While using" is answered at once; "always" comes later, in Settings, and is told when it does.
    guard manager.authorizationStatus != .notDetermined else { return }
    let done = answers.map(\.answer)
    answers = []
    done.forEach { $0(word()) }
  }

  func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
    locations.forEach { send("location", json($0)) }
  }

  func locationManager(_ manager: CLLocationManager, didFailWithError error: Error) {
    send("failed", error.localizedDescription)
  }
}

private let shared = Follower()

/// `permission`, `ask_permission`, `start` (the options as JSON) and `stop`; `done` is called once, on the main thread.
@_cdecl("parallax_background_location_call")
public func parallaxBackgroundLocationCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxBackgroundLocationDone
) {
  let name = String(cString: name)
  let argument = argument.map { String(cString: $0) } ?? ""
  DispatchQueue.main.async {
    let follower = shared
    func ok(_ text: String) { text.withCString { done(context, $0, nil, nil) } }
    func fail(_ errorName: String, _ words: String) {
      errorName.withCString { n in words.withCString { done(context, nil, n, $0) } }
    }
    switch name {
    case "permission":
      ok(follower.word())
    case "ask_permission":
      // Apple's second question ("always") is asked after "while using" has been answered.
      if follower.manager.authorizationStatus == .authorizedAlways || follower.manager.authorizationStatus == .denied {
        return ok(follower.word())
      }
      let id = UUID()
      follower.answers.append((id: id, answer: { ok($0) }))
      follower.manager.requestAlwaysAuthorization()
      // The system answers "while using" on the spot and "always" in Settings: do not wait on the second.
      // Only this ask times out; a later ask keeps its own sixty seconds.
      DispatchQueue.main.asyncAfter(deadline: .now() + 60) {
        guard let at = follower.answers.firstIndex(where: { $0.id == id }) else { return }
        let answer = follower.answers.remove(at: at).answer
        answer(follower.word())
      }
    case "start":
      guard follower.manager.authorizationStatus == .authorizedAlways else {
        return fail("not_allowed", "the person has not allowed location all the time")
      }
      let options = (argument.data(using: .utf8).flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any]) ?? [:]
      let manager = follower.manager
      #if os(iOS)
      manager.allowsBackgroundLocationUpdates = true
      manager.pausesLocationUpdatesAutomatically = false
      manager.showsBackgroundLocationIndicator = true
      #endif
      manager.desiredAccuracy = options["precise"] as? Bool == false ? kCLLocationAccuracyHundredMeters : kCLLocationAccuracyBest
      manager.distanceFilter = options["distance"] as? Double ?? kCLDistanceFilterNone
      manager.startUpdatingLocation()
      #if os(iOS)
      manager.startMonitoringSignificantLocationChanges()
      #endif
      ok("done")
    case "stop":
      follower.manager.stopUpdatingLocation()
      #if os(iOS)
      follower.manager.stopMonitoringSignificantLocationChanges()
      #endif
      ok("done")
    default:
      fail("failed", "unknown call")
    }
  }
}

/// Starts the stream of fixes; `event` is called on the main thread, with what came before first.
@_cdecl("parallax_background_location_watch")
public func parallaxBackgroundLocationWatch(_ event: @escaping ParallaxBackgroundLocationEvent) {
  DispatchQueue.main.async {
    eventSink = event
    for (name, text) in held { name.withCString { n in text.withCString { event(n, $0) } } }
    held = []
  }
}
