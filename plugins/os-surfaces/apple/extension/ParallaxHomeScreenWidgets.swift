// Ported from 0xtlt/prismsdk crates/prism-apple-build/apple/Extension/PrismWidgetKit.swift @ d8dad48 (`PrismEntry`,
// `prismWidgetsDir`, `prismLoadWidget`, `PrismProvider`, the timeline, `PrismWidgetView`, `PrismTile`). Copyright (c)
// 2026 Prism contributors. MIT OR Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger: third_party/prism/PORTED.md.
// Parallax changes: names; the App Group directory is `parallax-widgets`; added: `ParallaxHomeScreenWidget`, one per
// kind of the app's parallax.toml (cargo parallax lists them in the extension's bundle). Dropped: configurable
// widgets (their intents, entities and queries), the refresh hook run by Rust linked into the extension (ours is
// Swift only: the app writes timelines ahead), the Live Activity (ParallaxSurfaces.swift).
//
// Home-screen widgets: a timeline provider reading the drawings the app wrote into the shared App Group
// (parallax-home-screen-widgets), and the widget view.
import SwiftUI
import WidgetKit

/// One widget kind of the app's `[[widgets]]`: its id, the title and description the widget gallery shows, and the
/// families it comes in. A `Widget` needs `init()`, so cargo parallax writes one per kind, whose body is this one's.
struct ParallaxHomeScreenWidget {
    let kind: String
    let title: String
    let description: String
    let families: [WidgetFamily]

    var body: some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: ParallaxProvider(kind: kind)) { entry in
            ParallaxWidgetView(entry: entry)
        }
        .configurationDisplayName(title)
        .description(description)
        .supportedFamilies(families)
    }
}

struct ParallaxProvider: TimelineProvider {
    let kind: String
    func placeholder(in context: Context) -> ParallaxEntry { parallaxEntryNow(parallaxLoadWidget(kind)) }
    func getSnapshot(in context: Context, completion: @escaping (ParallaxEntry) -> Void) {
        completion(placeholder(in: context))
    }
    func getTimeline(in context: Context, completion: @escaping (Timeline<ParallaxEntry>) -> Void) {
        completion(parallaxTimeline(parallaxLoadWidget(kind)))
    }
}

/// A drawing of a widget and the instant it is shown from: its `families`
/// are the ones drawn for that instant.
struct ParallaxEntry: TimelineEntry {
    let date: Date
    let doc: PNode?
}

/// The App Group's `parallax-widgets` directory, shared with the app.
func parallaxWidgetsDir() -> URL? {
    guard let group = Bundle.main.object(forInfoDictionaryKey: "ParallaxAppGroup") as? String,
          let dir = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
    else { return nil }
    return dir.appendingPathComponent("parallax-widgets", isDirectory: true)
}

func parallaxLoadWidget(_ kind: String) -> PNode? {
    guard let dir = parallaxWidgetsDir(),
          let json = try? String(contentsOf: dir.appendingPathComponent("\(kind).json"), encoding: .utf8)
    else { return nil }
    return parallaxParse(json)
}

/// The most entries of a timeline: the drawing now, the drawings ahead (the
/// app writes at most 16, `MAX_AHEAD`) and the ends of timers with
/// an `after` text. Past it, WidgetKit asks for the rest at the last one.
let parallaxMaxEntries = 64

/// The timeline of a snapshot document: its drawing now, each drawing
/// ahead (`"ahead"`, `WidgetTimeline::ahead`) from its instant, and the same drawing
/// again when a timer with an `after` text ends, so the text replaces 0:00.
/// WidgetKit switches between them without the app. The policy is the
/// widget's (`"reload"`, `WidgetTimeline::reload`): `"never"`, `"end"`, or a
/// delay in seconds (`.after`, from now). Without one, `.atEnd`
/// while drawings are left after the last entry (WidgetKit then asks again
/// and the last one stays), `.never` otherwise: the app reloads timelines
/// whenever its state changes.
func parallaxTimeline(_ doc: PNode?, now: Date = .now) -> Timeline<ParallaxEntry> {
    let drawings = parallaxDrawings(doc, now: now)
    var entries: [ParallaxEntry] = []
    for (i, drawing) in drawings.enumerated() {
        entries.append(ParallaxEntry(date: drawing.from, doc: drawing.doc))
        let next = i + 1 < drawings.count ? drawings[i + 1].from : .distantFuture
        for end in parallaxTimerEnds(drawing.doc, after: drawing.from) where end < next {
            entries.append(ParallaxEntry(date: end, doc: drawing.doc))
        }
    }
    let more = entries.count > parallaxMaxEntries
    entries = Array(entries.prefix(parallaxMaxEntries))
    let ahead = drawings.count > 1 || more
    return Timeline(entries: entries, policy: parallaxReloadPolicy(doc?["reload"], ahead: ahead, now: now))
}

/// A snapshot's `"reload"` as WidgetKit's policy (`ahead`: drawings are
/// left after the last entry, for the default).
func parallaxReloadPolicy(_ reload: Any?, ahead: Bool, now: Date) -> TimelineReloadPolicy {
    switch reload {
    case let s as String where s == "never": return .never
    case let s as String where s == "end": return .atEnd
    case let n as NSNumber: return .after(now.addingTimeInterval(max(n.doubleValue, 0)))
    default: return ahead ? .atEnd : .never
    }
}

/// The drawing shown now (the system's placeholder and snapshot).
func parallaxEntryNow(_ doc: PNode?, now: Date = .now) -> ParallaxEntry {
    let drawing = parallaxDrawings(doc, now: now)[0]
    return ParallaxEntry(date: drawing.from, doc: drawing.doc)
}

/// The drawings of a document from now on, soonest first: the latest whose
/// instant has come (the families written, or a drawing ahead), from `now`,
/// then each one ahead from its instant. Always one at least.
func parallaxDrawings(_ doc: PNode?, now: Date) -> [(from: Date, doc: PNode?)] {
    guard var doc, let ahead = doc["ahead"] as? [PNode], !ahead.isEmpty else { return [(now, doc)] }
    doc["ahead"] = nil
    var drawings: [(from: Date, doc: PNode?)] = [(now, doc)]
    for e in ahead {
        guard let at = (e["at"] as? NSNumber)?.doubleValue, let families = e["families"] else { continue }
        var drawn = doc
        drawn["families"] = families
        let from = Date(timeIntervalSince1970: at)
        if from <= now {
            drawings[0] = (now, drawn)
        } else {
            drawings.append((from, drawn))
        }
    }
    return drawings
}

/// The ends after `now` of the timers that show an `after` text (`"ph"`), in
/// every family of `doc`, sorted.
func parallaxTimerEnds(_ doc: PNode?, after now: Date) -> [Date] {
    var ends = Set<Date>()
    func walk(_ n: PNode) {
        if n["k"] as? String == "m", let after = n["ph"] as? String, !after.isEmpty,
           let v = (n["v"] as? NSNumber)?.doubleValue {
            let end = Date(timeIntervalSince1970: v)
            if end > now { ends.insert(end) }
        }
        (n["c"] as? [PNode])?.forEach(walk)
    }
    (doc?["families"] as? PNode)?.values.compactMap { $0 as? PNode }.forEach(walk)
    return ends.sorted()
}

func parallaxFamilyName(_ f: WidgetFamily) -> String {
    switch f {
    case .systemSmall: return "systemSmall"
    case .systemMedium: return "systemMedium"
    case .systemLarge: return "systemLarge"
    case .systemExtraLarge: return "systemExtraLarge"
    #if os(iOS)
    case .accessoryCircular: return "accessoryCircular"
    case .accessoryRectangular: return "accessoryRectangular"
    case .accessoryInline: return "accessoryInline"
    #endif
    default: return "systemSmall"
    }
}

struct ParallaxWidgetView: View {
    @Environment(\.widgetFamily) private var family
    let entry: ParallaxEntry

    var body: some View {
        let (node, tile) = root()
        Group {
            if node != nil {
                parallaxView(node)
            } else {
                Text("Open the app to set up this widget.").font(.caption).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .containerBackground(for: .widget) { ParallaxTile(color: tile.color, gradient: tile.gradient) }
        .widgetURL(parallaxURL(entry.doc?["link"]))
        // Timers compare their end with the entry's instant.
        .environment(\.parallaxEntryDate, entry.date)
    }

    /// The family's root node, and its `bg` and gradient (`gr`) taken
    /// out: they fill the whole widget (the container background) instead
    /// of the area inside the system's margins.
    private func root() -> (PNode?, (color: Color?, gradient: [String: Any]?)) {
        guard var node = (entry.doc?["families"] as? PNode)?[parallaxFamilyName(family)] as? PNode else {
            return (nil, (nil, nil))
        }
        let color = parallaxColor(node["bg"])
        let gradient = node["gr"] as? [String: Any]
        if color != nil { node["bg"] = nil }
        if gradient != nil { node["gr"] = nil }
        return (node, (color, gradient))
    }
}

/// A widget's container background: the root's color (the system's
/// background without one), under its gradient.
struct ParallaxTile: View {
    let color: Color?
    let gradient: [String: Any]?

    var body: some View {
        ZStack {
            if let color { Rectangle().fill(color) } else { Rectangle().fill(.background) }
            if let gradient { ParallaxGradientFill(spec: gradient, box: UnevenRoundedRectangle()) }
        }
    }
}

