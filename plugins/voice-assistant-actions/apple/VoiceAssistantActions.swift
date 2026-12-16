// Written for Parallax, after the App Intents the plugin ParallaxSurfaceAction.swift of parallax-live-activities declares (an App Intent
// is Swift the app compiles, whose metadata `cargo parallax` extracts with `app_intents = true`, docs/plugins-apple.md). The shape of an
// App Shortcut with an entity in its phrase is Apple's: one intent, `Run <action> in <app>`, whose entities are the app's actions, read from
// the defaults where the Rust side wrote them.

import Foundation

#if os(iOS)
import AppIntents

/// `(context, text, error name, error words)`; the text when it worked.
public typealias ParallaxVoiceActionsDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// `(name, json)`: an action was spoken or chosen (`action`, `{"id"}`).
public typealias ParallaxVoiceActionsEvent = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> Void

private let defaultsKey = "parallax-voice-assistant-actions"
private var eventSink: ParallaxVoiceActionsEvent?
private var held: [String] = []

private func deliver(_ id: String) {
  let json = (try? JSONSerialization.data(withJSONObject: ["id": id])).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
  guard let eventSink else { return held.append(json) }
  "action".withCString { n in json.withCString { eventSink(n, $0) } }
}

/// What the app offered: `[{"id", "title"}]`.
private func offered() -> [ParallaxVoiceActionEntity] {
  guard let text = UserDefaults.standard.string(forKey: defaultsKey),
    let list = text.data(using: .utf8).flatMap({ try? JSONSerialization.jsonObject(with: $0) }) as? [[String: Any]]
  else { return [] }
  return list.compactMap { item in
    guard let id = item["id"] as? String, let title = item["title"] as? String else { return nil }
    return ParallaxVoiceActionEntity(id: id, title: title)
  }
}

/// One of the app's actions, as Siri and Shortcuts know it.
struct ParallaxVoiceActionEntity: AppEntity {
  static var typeDisplayRepresentation: TypeDisplayRepresentation = "Action"
  static var defaultQuery = ParallaxVoiceActionQuery()

  var id: String
  var title: String

  var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(title)") }
}

struct ParallaxVoiceActionQuery: EntityQuery {
  func entities(for identifiers: [String]) async throws -> [ParallaxVoiceActionEntity] {
    offered().filter { identifiers.contains($0.id) }
  }

  func suggestedEntities() async throws -> [ParallaxVoiceActionEntity] { offered() }
}

/// Runs one of the app's actions: opens the app, which runs it when its Rust side listens.
struct ParallaxRunActionIntent: AppIntent {
  static var title: LocalizedStringResource = "Run an action"
  static var openAppWhenRun: Bool = true

  @Parameter(title: "Action") var action: ParallaxVoiceActionEntity

  init() {}

  @MainActor
  func perform() async throws -> some IntentResult {
    deliver(action.id)
    return .result()
  }
}

/// The phrases Siri and Shortcuts offer without the person setting anything up.
struct ParallaxVoiceShortcuts: AppShortcutsProvider {
  static var appShortcuts: [AppShortcut] {
    AppShortcut(
      intent: ParallaxRunActionIntent(),
      phrases: ["Run \(\.$action) in \(.applicationName)", "\(.applicationName) \(\.$action)"],
      shortTitle: "Run an action",
      systemImageName: "bolt")
  }
}

@_cdecl("parallax_voice_assistant_actions_call")
public func parallaxVoiceAssistantActionsCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxVoiceActionsDone
) {
  let name = String(cString: name)
  let argument = argument.map { String(cString: $0) } ?? "[]"
  DispatchQueue.main.async {
    switch name {
    case "set_actions":
      UserDefaults.standard.set(argument, forKey: defaultsKey)
      ParallaxVoiceShortcuts.updateAppShortcutParameters()
      "done".withCString { done(context, $0, nil, nil) }
    default:
      "failed".withCString { n in "unknown call".withCString { done(context, nil, n, $0) } }
    }
  }
}

/// Starts the stream of spoken actions; `event` is called on the main thread, with what came before first.
@_cdecl("parallax_voice_assistant_actions_watch")
public func parallaxVoiceAssistantActionsWatch(_ event: @escaping ParallaxVoiceActionsEvent) {
  DispatchQueue.main.async {
    eventSink = event
    for json in held { "action".withCString { n in json.withCString { event(n, $0) } } }
    held = []
  }
}
#endif
