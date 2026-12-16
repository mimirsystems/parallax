// Follows project-robius/robius-location's src/sys/apple/mod.rs and delegate.rs @ 1974355 (CLLocationManager, its delegate,
// `requestWhenInUseAuthorization`, `requestLocation`, `startUpdatingLocation`, `stopUpdatingLocation`; Rust over objc2, here in Swift).
// MIT, see third_party/robius/LICENSE. Dropped: the `Handler` trait, the `Access` choice (background is its own crate),
// the objc2 delegate class. Added: the person's answer as a word (permission-handler's `LocationPermissionStrategy` names the
// same states), reduced accuracy as `limited`, answers and events across a C callback.

import CoreLocation
import Foundation

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxLocationDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: a fix (`location`) or a failure (`failed`).
public typealias ParallaxLocationEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private var eventSink: ParallaxLocationEvent?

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

private final class Locator: NSObject, CLLocationManagerDelegate {
  let manager = CLLocationManager()
  /// Waiting for one fix, or for the person's answer.
  var fixes: [(String?, String?) -> Void] = []
  var answers: [(String) -> Void] = []
  var watching = false

  override init() {
    super.init()
    manager.delegate = self
  }

  func word(precise: Bool) -> String {
    switch manager.authorizationStatus {
    case .notDetermined: return "not_asked"
    case .restricted: return "restricted"
    case .denied: return "blocked"
    default:
      if #available(iOS 14.0, macOS 11.0, *), manager.accuracyAuthorization == .reducedAccuracy, precise { return "limited" }
      return "allowed"
    }
  }

  func aim(precise: Bool) {
    if #available(iOS 14.0, macOS 11.0, *), !precise {
      manager.desiredAccuracy = kCLLocationAccuracyReduced
    } else {
      manager.desiredAccuracy = kCLLocationAccuracyBest
    }
  }

  func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
    guard manager.authorizationStatus != .notDetermined else { return }
    let done = answers
    answers = []
    done.forEach { $0(word(precise: true)) }
  }

  func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
    guard let last = locations.last else { return }
    let text = json(last)
    let done = fixes
    fixes = []
    done.forEach { $0(nil, text) }
    if watching, let eventSink { "location".withCString { n in text.withCString { eventSink(n, $0) } } }
  }

  func locationManager(_ manager: CLLocationManager, didFailWithError error: Error) {
    let done = fixes
    fixes = []
    done.forEach { $0("no_fix", error.localizedDescription) }
    if watching, let eventSink { "failed".withCString { n in error.localizedDescription.withCString { eventSink(n, $0) } } }
  }
}

/// One manager, made on first use on the main thread; CLLocationManager's delegate is weak, so this keeps it alive.
private let shared = Locator()

/// `permission`, `ask_permission`, `current`, `start` and `stop`, the accuracy (`precise` or `approximate`) as the argument; `done` is
/// called once, on the main thread.
@_cdecl("parallax_location_call")
public func parallaxLocationCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxLocationDone
) {
  let name = String(cString: name)
  let precise = (argument.map { String(cString: $0) } ?? "") == "precise"
  DispatchQueue.main.async {
    let locator = shared
    func ok(_ text: String) { text.withCString { done(context, $0, nil, nil) } }
    func fail(_ errorName: String, _ words: String) {
      errorName.withCString { n in words.withCString { done(context, nil, n, $0) } }
    }
    locator.aim(precise: precise)
    switch name {
    case "permission":
      ok(locator.word(precise: precise))
    case "ask_permission":
      if locator.manager.authorizationStatus != .notDetermined { return ok(locator.word(precise: precise)) }
      locator.answers.append { _ in ok(locator.word(precise: precise)) }
      #if os(iOS)
      locator.manager.requestWhenInUseAuthorization()
      #else
      if #available(macOS 10.15, *) { locator.manager.requestWhenInUseAuthorization() }
      #endif
    case "current":
      guard locator.word(precise: false) == "allowed" || locator.word(precise: false) == "limited" else {
        return fail("not_allowed", "the person has not allowed location")
      }
      locator.fixes.append { errorName, text in
        if let errorName { fail(errorName, text ?? "") } else { ok(text ?? "{}") }
      }
      locator.manager.requestLocation()
    case "start":
      locator.watching = true
      locator.manager.startUpdatingLocation()
      ok("done")
    case "stop":
      locator.watching = false
      locator.manager.stopUpdatingLocation()
      ok("done")
    default:
      fail("failed", "unknown call")
    }
  }
}

/// Starts the stream of fixes; `event` is called on the main thread.
@_cdecl("parallax_location_watch")
public func parallaxLocationWatch(_ event: @escaping ParallaxLocationEvent) {
  eventSink = event
}
