//! A BCP 47 language tag, held inline.
//!
//! Ported from longbridge/nsh crates/nsh-core/src/platform.rs @ e7587d98 (`Locale`; the right to left test
//! and the region settings left out). Copyright Longbridge. Apache-2.0, see third_party/nsh/LICENSE.

/// A BCP 47 language tag (`en-US`, `zh-Hans-CN`), held inline so that the
/// environment stays `Copy`: the language, script and region subtags fit;
/// variants and extensions are dropped.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tag {
    bytes: [u8; Tag::CAPACITY],
    len: u8,
}

impl Tag {
    const CAPACITY: usize = 15;

    /// `en-US`, the default when a platform reports none.
    pub const EN_US: Tag = Tag {
        bytes: *b"en-US\0\0\0\0\0\0\0\0\0\0",
        len: 5,
    };

    /// The tag of a platform locale identifier: `en_US`, `en-US`,
    /// `de_DE@calendar=gregorian`, `pt_BR.UTF-8` (POSIX) and `zh-Hans_CN`
    /// all work. Subtags are cased as BCP 47 writes them (`zh-Hans-CN`);
    /// `None` without a language.
    pub fn parse(identifier: &str) -> Option<Tag> {
        let identifier = identifier.split(['@', '.']).next().unwrap_or_default();
        let mut bytes = [0u8; Self::CAPACITY];
        let mut len = 0;
        for (i, part) in identifier.split(['-', '_']).enumerate() {
            let keep = if i == 0 {
                (2..=3).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphabetic())
            } else {
                // A script (4 letters) or a region (2 letters, 3 digits).
                (part.len() == 4 && part.bytes().all(|b| b.is_ascii_alphabetic()))
                    || (part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
                    || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
            };
            if !keep {
                if i == 0 {
                    return None;
                }
                // A variant or an extension: dropped with what follows.
                break;
            }
            if len + part.len() + usize::from(i > 0) > Self::CAPACITY {
                break;
            }
            if i > 0 {
                bytes[len] = b'-';
                len += 1;
            }
            for (j, b) in part.bytes().enumerate() {
                bytes[len] = match (i, part.len()) {
                    (0, _) => b.to_ascii_lowercase(),
                    (_, 4) if j == 0 => b.to_ascii_uppercase(),
                    (_, 4) => b.to_ascii_lowercase(),
                    _ => b.to_ascii_uppercase(),
                };
                len += 1;
            }
        }
        Some(Tag {
            bytes,
            len: len as u8,
        })
    }

    /// The tag (`en-US`).
    pub fn as_str(&self) -> &str {
        // ASCII, as parsed.
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or("en-US")
    }

    /// The language subtag (`en`).
    pub fn language(&self) -> &str {
        self.as_str().split('-').next().unwrap_or_default()
    }

    /// The region subtag (`US`, `419`), if the tag has one.
    pub fn region(&self) -> Option<&str> {
        // What follows the language is a script (4 letters) or a region.
        self.as_str().split('-').skip(1).find(|s| s.len() != 4)
    }
}

impl Default for Tag {
    fn default() -> Self {
        Self::EN_US
    }
}

impl std::fmt::Debug for Tag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tag({})", self.as_str())
    }
}

impl std::fmt::Display for Tag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}
