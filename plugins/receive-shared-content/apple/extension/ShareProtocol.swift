// Ported from expo/expo packages/expo-sharing/ios/shared/ShareProtocol.swift and Constants.swift @ e9871f1. Copyright (c) 2015-present
// 650 Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE. Changed: one flat item, whose JSON is what the Rust side's
// `SharedItem` reads (`kind`, `value`, `mime_type`, `name`, `size`); the defaults key is ours.

import Foundation

let SHARE_INTO_DEFAULTS_KEY = "parallax-shared-content"

struct SharePayload: Codable {
  let kind: ShareType
  let value: String
  let mimeType: String
  let name: String?
  let size: Int?

  enum CodingKeys: String, CodingKey {
    case kind, value, name, size
    case mimeType = "mime_type"
  }
}

enum ShareType: String, Codable {
  case text
  case url
  case audio
  case image
  case video
  case file
}
