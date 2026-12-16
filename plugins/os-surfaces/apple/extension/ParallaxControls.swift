// Parallax's own; no code is ported. Pattern: apple-targets' WidgetControl.swift (MIT), a `ControlWidgetButton` over an App Intent.
//
// Control Center buttons (iOS 18), one per `[[controls]]` entry of the app's parallax.toml: a button whose intent
// (shared/ParallaxSurfaceAction.swift) hands the `AppAction`'s name to the app. cargo parallax writes one `ControlWidget`
// per control, whose body is one of these.
#if os(iOS)
import AppIntents
import SwiftUI
import WidgetKit

/// A control that runs its action in the app without opening it.
@available(iOS 18.0, *)
struct ParallaxControl {
    let kind: String
    let title: String
    let symbol: String
    let action: String

    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: kind) {
            ControlWidgetButton(action: ParallaxSurfaceActionIntent(kind: kind, action: action, payload: "")) {
                Label(title, systemImage: symbol)
            }
        }
        .displayName(LocalizedStringResource(stringLiteral: title))
    }
}

/// A control that runs its action in the app after bringing it to the front.
@available(iOS 18.0, *)
struct ParallaxControlOpening {
    let kind: String
    let title: String
    let symbol: String
    let action: String

    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: kind) {
            ControlWidgetButton(action: ParallaxOpenAppActionIntent(kind: kind, action: action, payload: "")) {
                Label(title, systemImage: symbol)
            }
        }
        .displayName(LocalizedStringResource(stringLiteral: title))
    }
}
#endif
