// Ported from workmanager's workmanager_apple/ios/workmanager_apple/Sources/workmanager_apple/BGContinuedProcessingTaskScheduler.swift
// (`registerContinuedProcessingTask`, `scheduleContinuedProcessingTask`, `handleBGContinuedProcessingTask`) @ 896c4c1. Copyright (c) 2019
// vrtdev, (c) 2023 Flutter Community. MIT, see third_party/workmanager/LICENSE. Dropped: the Pigeon host API, the stored input data,
// the operation queue, the debug hooks, macOS (it has no such task). Changed: the identifier is `<bundle id>.longrunning.<id>` under
// one wildcard; progress and the line under the title are the task's own (`progress`, `updateTitle`); answers and events cross a C
// callback.

import Foundation
#if os(iOS)
import BackgroundTasks
#endif

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxLongRunningDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: the OS or the person ended a job (`stop`).
public typealias ParallaxLongRunningEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private var eventSink: ParallaxLongRunningEvent?
private var held: [(String, String)] = []

private func prefix() -> String { (Bundle.main.bundleIdentifier ?? "app") + ".longrunning." }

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
/// What was asked for a job before the OS gave its task (it starts "near submission").
private struct Latest {
  var fraction = 0.0
  var text: String?
}

private var tasks: [String: Any] = [:]
private var latest: [String: Latest] = [:]
private var titles: [String: String] = [:]

@available(iOS 26.0, *)
private func apply(_ id: String) {
  guard let task = tasks[id] as? BGContinuedProcessingTask, let now = latest[id] else { return }
  task.progress.totalUnitCount = 1000
  task.progress.completedUnitCount = Int64(now.fraction * 1000)
  if let text = now.text { task.updateTitle(titles[id] ?? "", subtitle: text) }
}

/// Registers the wildcard handler: Apple wants it before the app finishes launching, so it is the stream's start (`on_stop` at launch).
@available(iOS 26.0, *)
private func register() {
  BGTaskScheduler.shared.register(forTaskWithIdentifier: prefix() + "*", using: nil) { task in
    guard let task = task as? BGContinuedProcessingTask else { return }
    let id = String(task.identifier.dropFirst(prefix().count))
    tasks[id] = task
    task.expirationHandler = { send("stop", id) }
    apply(id)
  }
}
#endif

/// `start` (the job as JSON), `progress` (`{id, fraction, text}`) and `finish` (`{id, ok}`); `done` is called once.
@_cdecl("parallax_long_running_tasks_call")
public func parallaxLongRunningTasksCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxLongRunningDone
) {
  let name = String(cString: name)
  let argument = argument.map { String(cString: $0) } ?? ""
  DispatchQueue.main.async {
    func ok() { "done".withCString { done(context, $0, nil, nil) } }
    func fail(_ errorName: String, _ words: String) {
      errorName.withCString { n in words.withCString { done(context, nil, n, $0) } }
    }
    #if os(iOS)
    guard #available(iOS 26.0, *) else { return fail("unsupported", "continued processing needs iOS 26") }
    guard let data = argument.data(using: .utf8), let json = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
      let id = json["id"] as? String
    else { return fail("failed", "the job was not understood") }
    switch name {
    case "start":
      titles[id] = json["title"] as? String ?? ""
      latest[id] = Latest()
      let request = BGContinuedProcessingTaskRequest(
        identifier: prefix() + id, title: json["title"] as? String ?? "", subtitle: json["text"] as? String ?? "")
      do {
        try BGTaskScheduler.shared.submit(request)
        ok()
      } catch {
        fail("failed", "\(error.localizedDescription) (is `\(prefix())*` in BGTaskSchedulerPermittedIdentifiers, and was the call made from the foreground?)")
      }
    case "progress":
      latest[id] = Latest(fraction: json["fraction"] as? Double ?? 0, text: json["text"] as? String)
      apply(id)
      ok()
    case "finish":
      (tasks.removeValue(forKey: id) as? BGContinuedProcessingTask)?.setTaskCompleted(success: json["ok"] as? Bool ?? true)
      latest[id] = nil
      titles[id] = nil
      ok()
    default:
      fail("failed", "unknown call")
    }
    #else
    fail("unsupported", "the Mac has no continued processing task")
    #endif
  }
}

/// Registers for jobs and starts the stream of stops; `event` is called on the main thread.
@_cdecl("parallax_long_running_tasks_watch")
public func parallaxLongRunningTasksWatch(_ event: @escaping ParallaxLongRunningEvent) {
  DispatchQueue.main.async {
    eventSink = event
    #if os(iOS)
    if #available(iOS 26.0, *) { register() }
    #endif
    for (name, json) in held { name.withCString { n in json.withCString { event(n, $0) } } }
    held = []
  }
}
