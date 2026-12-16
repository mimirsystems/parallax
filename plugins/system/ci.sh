#!/usr/bin/env bash
# parallax-system's native checks, run by CI's plugin job after its cargo steps (docs/ci-tiers.md#plugins): the
# iOS Swift parses (`swiftc -parse` needs no SDK; the Objective-C and the link are the system-ios device job's, on
# macOS) and the Android Java's Robolectric tests (docs/system-android.md; Java 17+ and ANDROID_HOME, as
# scripts/java-test.sh). To add a check: a line. Extra args go to Gradle.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
swiftc -parse "$root"/plugins/system/ios/*.swift
# Maven Central answers 429 to some of Robolectric's android-all downloads (docs/known-flaky.md). Each jar that arrives
# stays in ~/.m2, so a retry only fetches what is missing.
for attempt in 1 2 3; do
    "$root/scripts/java-test.sh" --project "$root/plugins/system/android/java-tests" "${@:-test}" && exit 0
    sleep $((attempt * 30))
done
exit 1
