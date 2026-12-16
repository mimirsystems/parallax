// Ported from Expo's packages/expo-background-task/ios/BackgroundTaskScheduler.swift @ e9e324c (Copyright 2024-present 650 Industries; MIT,
// third_party/expo/LICENSE: the BGProcessingTaskRequest, the earliest begin date, the error cases) and from Prism's
// crates/prism-core/src/background.rs @ d8dad48 (Copyright (c) 2026 Prism contributors; MIT, third_party/prism/LICENSE: the Mac's
// NSBackgroundActivityScheduler, the Refresh and Processing kinds). Dropped: Expo's module, the registration gate, the task counter,
// the testing hooks, `isWorkerRunning`; Prism's Rust runtime. Changed: one handler per task id registered when `schedule` is called;
// a finished task submits its next run; answers and events cross a C callback, events held until Rust listens.

import Foundation
#if os(iOS)
import BackgroundTasks
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxBackgroundDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: a task to run (`run`) or out of time (`expired`).
public typealias ParallaxBackgroundEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private var eventSink: ParallaxBackgroundEvent?
private var held: [(String, String)] = []
/// The tasks as scheduled, to submit the next run when one ends.
private var configs: [String: [String: Any]] = [:]
private var registered: Set<String> = []
#if os(iOS)
private var running: [String: BGTask] = [:]
#else
private var schedulers: [String: NSBackgroundActivityScheduler] = [:]
private var running: [String: (NSBackgroundActivityScheduler.CompletionHandler)] = [:]
#endif

private func identifier(_ id: String) -> String { (Bundle.main.bundleIdentifier ?? "app") + "." + id }

private func send(_ name: String, _ id: String) {
  // Built as JSON, not interpolated: an id with a quote or backslash must still parse in Rust.
  let data = (try? JSONSerialization.data(withJSONObject: ["id": id])) ?? Data()
  let json = String(data: data, encoding: .utf8) ?? "{}"
  DispatchQueue.main.async {
    guard let eventSink else { return held.append((name, json)) }
    name.withCString { n in json.withCString { eventSink(n, $0) } }
  }
}

#if os(iOS)
/// Expo's `scheduleWorker`: a request with the earliest begin date; the refresh kind is short, the overnight one a processing request.
private func submit(_ id: String) throws {
  guard let config = configs[id] else { return }
  let seconds = Double(config["every"] as? Int ?? 900)
  let request: BGTaskRequest
  if config["overnight"] as? Bool == true {
    let processing = BGProcessingTaskRequest(identifier: identifier(id))
    processing.requiresNetworkConnectivity = config["network"] as? Bool ?? false
    processing.requiresExternalPower = config["power"] as? Bool ?? false
    request = processing
  } else {
    request = BGAppRefreshTaskRequest(identifier: identifier(id))
  }
  request.earliestBeginDate = Date().addingTimeInterval(seconds)
  // One pending request per id: rescheduling replaces, never queues a second (or throws tooManyPending).
  BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: identifier(id))
  try BGTaskScheduler.shared.submit(request)
}

private func describe(_ error: Error) -> (String, String) {
  guard let error = error as? BGTaskScheduler.Error else { return ("failed", error.localizedDescription) }
  switch error.code {
  case .unavailable: return ("unsupported", "Background task scheduling is unavailable.")
  case .tooManyPendingTaskRequests: return ("failed", "Too many pending task requests.")
  case .notPermitted: return ("failed", "Task request not permitted: is its identifier in BGTaskSchedulerPermittedIdentifiers?")
  @unknown default: return ("failed", "An unknown BGTaskScheduler error occurred.")
  }
}
#endif

private func schedule(_ config: [String: Any]) throws {
  guard let id = config["id"] as? String else { return }
  configs[id] = config
  #if os(iOS)
  if registered.insert(id).inserted {
    // Apple wants every handler registered before the app finishes launching: `schedule` belongs in the app's launch.
    BGTaskScheduler.shared.register(forTaskWithIdentifier: identifier(id), using: nil) { task in
      running[id] = task
      task.expirationHandler = { send("expired", id) }
      send("run", id)
    }
  }
  try submit(id)
  #else
  schedulers[id]?.invalidate()
  let scheduler = NSBackgroundActivityScheduler(identifier: identifier(id))
  scheduler.repeats = true
  scheduler.interval = Double(config["every"] as? Int ?? 900)
  scheduler.qualityOfService = config["overnight"] as? Bool == true ? .background : .utility
  scheduler.schedule { completion in
    running[id] = completion
    send("run", id)
  }
  schedulers[id] = scheduler
  #endif
}

private func cancel(_ id: String) {
  configs[id] = nil
  #if os(iOS)
  BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: identifier(id))
  #else
  schedulers.removeValue(forKey: id)?.invalidate()
  #endif
}

/// The work ended: tell the OS, and queue the next run.
private func finished(_ id: String, ok: Bool) {
  #if os(iOS)
  running.removeValue(forKey: id)?.setTaskCompleted(success: ok)
  try? submit(id)
  #else
  running.removeValue(forKey: id)?(ok ? .finished : .deferred)
  #endif
}

/// `schedule` (the task as JSON), `cancel` (the id) and `finished` (the id, a line, `true` or `false`); `done` is called once.
@_cdecl("parallax_background_tasks_call")
public func parallaxBackgroundTasksCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxBackgroundDone
) {
  let name = String(cString: name)
  let argument = argument.map { String(cString: $0) } ?? ""
  DispatchQueue.main.async {
    func ok() { "done".withCString { done(context, $0, nil, nil) } }
    func fail(_ errorName: String, _ words: String) {
      errorName.withCString { n in words.withCString { done(context, nil, n, $0) } }
    }
    switch name {
    case "schedule":
      guard let data = argument.data(using: .utf8), let json = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
      else { return fail("failed", "the task was not understood") }
      do {
        try schedule(json)
        ok()
      } catch {
        #if os(iOS)
        let (n, w) = describe(error)
        fail(n, w)
        #else
        fail("failed", error.localizedDescription)
        #endif
      }
    case "cancel":
      cancel(argument)
      ok()
    case "finished":
      let parts = argument.split(separator: "\n", maxSplits: 1).map(String.init)
      finished(parts.first ?? "", ok: parts.last == "true")
      ok()
    default:
      fail("failed", "unknown call")
    }
  }
}

/// Starts the stream of runs; `event` is called on the main thread, with what came before first.
@_cdecl("parallax_background_tasks_watch")
public func parallaxBackgroundTasksWatch(_ event: @escaping ParallaxBackgroundEvent) {
  DispatchQueue.main.async {
    eventSink = event
    for (name, json) in held { name.withCString { n in json.withCString { event(n, $0) } } }
    held = []
  }
}
