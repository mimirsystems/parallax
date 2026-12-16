// Ported from 0xtlt/prismsdk crates/prism-apple-build/apple/Shared/PrismActivityAttributes.swift @ d8dad48.
// Copyright (c) 2026 Prism contributors. MIT OR Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger:
// third_party/prism/PORTED.md. Parallax changes: the name; `id` is a string only (Parallax's own push payloads write
// it as one).
//
// Shared by the app (to start activities) and the extension (to render them). ActivityKit matches the two by this
// type.
#if os(iOS)
import ActivityKit

public struct ParallaxActivityAttributes: ActivityAttributes {
    public struct ContentState: Codable, Hashable {
        /// The regions as compact JSON (parallax-live-activities `ActivityContent::to_json`).
        public var json: String
        public init(json: String) { self.json = json }
    }

    /// The app-defined activity kind (`"delivery"`).
    public var kind: String
    /// The activity's id: the one `start` returned, or the one a push-to-start push gave it.
    public var id: String?
    public init(kind: String, id: String? = nil) { self.kind = kind; self.id = id }
}
#endif
