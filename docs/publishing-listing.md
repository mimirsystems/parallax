# The store listing

Up: [publishing.md](publishing.md)

The texts and pictures of a store page come from a `store/` folder beside `parallax.toml`
([listing.rs](../crates/cli/src/publish/listing.rs)). `publish app-store --public` writes them to the App Store
version it submits; `publish play` writes them in the same edit as the release. No folder, nothing written; a file that
is not there leaves that text as the store has it. `--dry-run` lists what each locale would send.

```text
store/<locale>/name.txt  subtitle.txt  short_description.txt  description.txt  keywords.txt
               promotional_text.txt  release_notes.txt  support_url.txt  marketing_url.txt  privacy_policy_url.txt
               screenshots/phone/01.png  screenshots/tablet/01.png
```

Locales are BCP 47 tags (`en-US`, `zh-Hans`). Screenshots go in name order; each store takes the sizes it wants (the
phone folder is App Store 6.7-inch and Play's phone screenshots, the tablet one 12.9-inch and Play's 10-inch).

| File | App Store Connect | Google Play |
|---|---|---|
| `name` | app name | title |
| `subtitle`, `keywords`, `promotional_text`, URLs | the same | |
| `short_description` | | short description |
| `description` | description | full description |
| `release_notes` | what's new (not on an app's first version) | the release's notes are `--notes` |

When a version is in review or on sale the app info is locked: the name, subtitle and privacy policy URL then stay as
they are and the rest goes through. Pictures already there, in the same order, are not uploaded again. Other
platforms' image types (feature graphic, icons) are not read yet. Ported from [nsh](../third_party/nsh/PORTED.md), not
tried against a real store.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
