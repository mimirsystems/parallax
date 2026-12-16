#!/usr/bin/env bash
# Fails when one of the 0.10 service crates depends on another that asks the person, a store or Apple for more than it
# does (drafts/plans/0-10-crates.md, rule 4): a crate is added to an app only for what it does, so no service may drag
# another one in. The only arrows are the ones in `allowed` below. Reads `cargo metadata`; every dependency kind counts.
# Usage: scripts/check-service-arrows.sh [--manifest-path PATH/Cargo.toml]   (default: this workspace)
#        scripts/check-service-arrows.sh --test                               run the rows of `tests` below
# Services not in the workspace yet are skipped, so the check grows as the crates arrive. Needs jq.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Every service crate (the 27 of 0.10.0, and parallax-os-surfaces, which two of them share) and the services it may
# depend on. To allow an arrow, add the name to its row.
allowed='{
  "parallax-permissions": [],
  "parallax-notifications": ["parallax-permissions"],
  "parallax-push-notifications": ["parallax-notifications", "parallax-permissions"],
  "parallax-os-surfaces": [],
  "parallax-live-activities": ["parallax-os-surfaces", "parallax-notifications", "parallax-permissions"],
  "parallax-background-tasks": [],
  "parallax-long-running-tasks": [],
  "parallax-location": ["parallax-permissions"],
  "parallax-background-location": ["parallax-location", "parallax-permissions"],
  "parallax-app-icon": [],
  "parallax-home-screen-widgets": ["parallax-os-surfaces"],
  "parallax-receive-shared-content": [],
  "parallax-voice-assistant-actions": [],
  "parallax-system-search": [],
  "parallax-tray-icon": [],
  "parallax-desktop-app-lifecycle": [],
  "parallax-desktop-app-updater": [],
  "parallax-global-keyboard-shortcuts": [],
  "parallax-app-storage": [],
  "parallax-device-and-network-info": [],
  "parallax-web-sign-in": [],
  "parallax-device-account-sign-in": [],
  "parallax-biometric-unlock": [],
  "parallax-in-app-purchases": [],
  "parallax-store-review": [],
  "parallax-screen-control": [],
  "parallax-media-keys": [],
  "parallax-print": []
}'

# cargo metadata on stdin → one line per forbidden arrow: "<service> -> <service> (<kind>)".
violations() {
    jq -r --argjson allowed "$allowed" '
        .workspace_members as $members
        | .packages[]
        | select(.id as $id | $members | index($id))
        | select($allowed[.name] != null)
        | .name as $service
        | .dependencies[]
        | select($allowed[.name] != null)
        | select(.name as $dep | $allowed[$service] | index($dep) | not)
        | "\($service) -> \(.name) (\(.kind // "normal"))"
    '
}

# Metadata of a workspace with one service depending on $2.
fixture() {
    jq -n --arg service "$1" --arg dep "$2" '{
        workspace_members: ["member"],
        packages: [{id: "member", name: $service, dependencies: [{name: $dep, kind: null}]}]
    }'
}

if [[ ${1:-} == --test ]]; then
    # (name | service | its dependency | expected violations)
    tests=(
        "push on notifications|parallax-push-notifications|parallax-notifications|"
        "notifications on permissions|parallax-notifications|parallax-permissions|"
        "live activities on notifications|parallax-live-activities|parallax-notifications|"
        "live activities on os surfaces|parallax-live-activities|parallax-os-surfaces|"
        "widgets on os surfaces|parallax-home-screen-widgets|parallax-os-surfaces|"
        "widgets on live activities|parallax-home-screen-widgets|parallax-live-activities|parallax-home-screen-widgets -> parallax-live-activities (normal)"
        "live activities on widgets|parallax-live-activities|parallax-home-screen-widgets|parallax-live-activities -> parallax-home-screen-widgets (normal)"
        "background location on location|parallax-background-location|parallax-location|"
        "location on permissions|parallax-location|parallax-permissions|"
        "notifications on push|parallax-notifications|parallax-push-notifications|parallax-notifications -> parallax-push-notifications (normal)"
        "location on background location|parallax-location|parallax-background-location|parallax-location -> parallax-background-location (normal)"
        "tray on updater|parallax-tray-icon|parallax-desktop-app-updater|parallax-tray-icon -> parallax-desktop-app-updater (normal)"
        "a service on a crate that is no service|parallax-tray-icon|serde|"
        "a crate that is no service on a service|something-else|parallax-notifications|"
    )
    failed=0
    for row in "${tests[@]}"; do
        IFS='|' read -r name service dep want <<<"$row"
        got="$(fixture "$service" "$dep" | violations)"
        [[ $got == "$want" ]] || { echo "FAIL $name: got '$got', want '$want'"; failed=$((failed + 1)); }
    done
    echo "check-service-arrows: $((${#tests[@]} - failed))/${#tests[@]} rows pass"
    exit $((failed > 0))
fi

manifest=("--manifest-path" "$root/Cargo.toml")
[[ ${1:-} == --manifest-path ]] && manifest=("--manifest-path" "${2:?usage: $0 [--manifest-path PATH/Cargo.toml]}")

found="$(cargo metadata --format-version 1 --no-deps "${manifest[@]}" | violations)"
if [[ -n $found ]]; then
    echo "check-service-arrows: a service crate must not depend on one that asks for more (0-10-crates.md, rule 4); found:" >&2
    echo "$found" >&2
    exit 1
fi
echo "check-service-arrows: every service crate depends only on the services it may"
