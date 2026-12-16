// Ported from 0xtlt/prismsdk crates/prism-apple-build/apple/Extension/PrismWidgetKit.swift @ d8dad48
// (`PrismLiveActivity`). Copyright (c) 2026 Prism contributors. MIT OR Apache-2.0, see third_party/prism/LICENSE-MIT.
// Ledger: third_party/prism/PORTED.md. Parallax changes: names. Home-screen widgets are in
// ParallaxHomeScreenWidgets.swift; the extension's `@main` bundle is written by cargo parallax (Cargo.toml's
// `widget_bundle`).
//
// The Live Activity: the lock screen and every Dynamic Island region are trees of compact JSON in the activity's
// content state.
import ActivityKit
import SwiftUI
import WidgetKit

struct ParallaxLiveActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: ParallaxActivityAttributes.self) { context in
            let doc = parallaxParse(context.state.json)
            parallaxView(doc?["ls"])
                .activityBackgroundTint(parallaxColor(doc?["tn"]))
                .widgetURL(parallaxURL(doc?["l"]))
                .accessibilityLabel(Text(doc?["sm"] as? String ?? ""))
        } dynamicIsland: { context in
            let doc = parallaxParse(context.state.json)
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) { parallaxView(doc?["el"]).padding(.leading, 6) }
                DynamicIslandExpandedRegion(.trailing) { parallaxView(doc?["et"]).padding(.trailing, 6) }
                DynamicIslandExpandedRegion(.center) { parallaxView(doc?["ec"]) }
                DynamicIslandExpandedRegion(.bottom) { parallaxView(doc?["eb"]) }
            } compactLeading: {
                parallaxView(doc?["cl"])
            } compactTrailing: {
                parallaxView(doc?["ct"])
            } minimal: {
                parallaxView(doc?["mn"])
            }
            .widgetURL(parallaxURL(doc?["l"]))
            .keylineTint(parallaxColor(doc?["tn"]))
        }
    }
}
