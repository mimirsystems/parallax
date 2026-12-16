// Ported from 0xtlt/prismsdk crates/prism-cli/src/privacy.rs @ d8dad48. Copyright (c) 2026 Prism contributors. MIT OR
// Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger: third_party/prism/PORTED.md. Parallax changes: no
// `[permissions]` (plugins declare their Info.plist keys), no merged `manifest` file, a plist written here instead of by
// scripts/apple-privacy.py, which also scanned the binary for APIs (not ported).
//! What the App Store wants to know about an app's privacy, from `parallax.toml`'s `[privacy]`: the privacy manifest
//! (`PrivacyInfo.xcprivacy`, ITMS-91053) cargo parallax writes into the iPhone project and the Mac bundle.
//!
//! ```toml
//! [privacy]
//! tracking = false                         # NSPrivacyTracking
//! tracking_domains = ["ads.example.com"]   # needed when tracking = true
//!
//! [privacy.apis]                           # required-reason APIs of the app's own code
//! user_defaults = ["CA92.1"]
//!
//! [privacy.collected]                      # data the app (or its server) collects
//! email_address = ["app_functionality", "linked"]
//! crash_data = ["analytics"]
//! ```
//!
//! The binary is not scanned for the APIs it references (Prism's bundler does): the app lists them under
//! `[privacy.apis]`.

use std::collections::HashMap;

use crate::template::xml_escape;

/// A required-reason API category: `[privacy.apis]`'s name, Apple's, and
/// the reasons Apple approves for it.
const API_CATEGORIES: [(&str, &str, &[&str]); 5] = [
    (
        "file_timestamp",
        "NSPrivacyAccessedAPICategoryFileTimestamp",
        &["DDA9.1", "C617.1", "3B52.1", "0A2A.1"],
    ),
    (
        "system_boot_time",
        "NSPrivacyAccessedAPICategorySystemBootTime",
        &["35F9.1", "8FFB.1", "3D61.1"],
    ),
    (
        "disk_space",
        "NSPrivacyAccessedAPICategoryDiskSpace",
        &["85F4.1", "E174.1", "7D9E.1", "B728.1"],
    ),
    (
        "active_keyboards",
        "NSPrivacyAccessedAPICategoryActiveKeyboards",
        &["3EC4.1", "54BD.1"],
    ),
    (
        "user_defaults",
        "NSPrivacyAccessedAPICategoryUserDefaults",
        &["CA92.1", "1C8F.1", "C56D.1", "AC6B.1"],
    ),
];

/// `[privacy.collected]`'s names for Apple's collected data types
/// (`NSPrivacyCollectedDataType…`).
const DATA_TYPES: [(&str, &str); 35] = [
    ("name", "Name"),
    ("email_address", "EmailAddress"),
    ("phone_number", "PhoneNumber"),
    ("physical_address", "PhysicalAddress"),
    ("other_contact_info", "OtherUserContactInfo"),
    ("health", "Health"),
    ("fitness", "Fitness"),
    ("payment_info", "PaymentInfo"),
    ("credit_info", "CreditInfo"),
    ("other_financial_info", "OtherFinancialInfo"),
    ("precise_location", "PreciseLocation"),
    ("coarse_location", "CoarseLocation"),
    ("sensitive_info", "SensitiveInfo"),
    ("contacts", "Contacts"),
    ("emails_or_text_messages", "EmailsOrTextMessages"),
    // Apple's spelling.
    ("photos_or_videos", "PhotosorVideos"),
    ("audio_data", "AudioData"),
    ("gameplay_content", "GameplayContent"),
    ("customer_support", "CustomerSupport"),
    ("other_user_content", "OtherUserContent"),
    ("browsing_history", "BrowsingHistory"),
    ("search_history", "SearchHistory"),
    ("user_id", "UserID"),
    ("device_id", "DeviceID"),
    ("purchase_history", "PurchaseHistory"),
    ("product_interaction", "ProductInteraction"),
    ("advertising_data", "AdvertisingData"),
    ("other_usage_data", "OtherUsageData"),
    ("crash_data", "CrashData"),
    ("performance_data", "PerformanceData"),
    ("other_diagnostic_data", "OtherDiagnosticData"),
    ("environment_scanning", "EnvironmentScanning"),
    ("hands", "Hands"),
    ("head", "Head"),
    ("other_data_types", "OtherDataTypes"),
];

/// Why the data is collected (`NSPrivacyCollectedDataTypePurpose…`).
const PURPOSES: [(&str, &str); 6] = [
    ("third_party_advertising", "ThirdPartyAdvertising"),
    ("developer_advertising", "DeveloperAdvertising"),
    ("analytics", "Analytics"),
    ("product_personalization", "ProductPersonalization"),
    ("app_functionality", "AppFunctionality"),
    ("other", "Other"),
];

/// One `[privacy.collected]` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collected {
    /// `NSPrivacyCollectedDataType…`.
    pub kind: String,
    /// Linked to the user's identity.
    pub linked: bool,
    /// Used to track the user.
    pub tracking: bool,
    /// `NSPrivacyCollectedDataTypePurpose…`.
    pub purposes: Vec<String>,
}

/// The app's part of its privacy manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Privacy {
    /// `NSPrivacyTracking`.
    pub tracking: bool,
    /// `NSPrivacyTrackingDomains`.
    pub tracking_domains: Vec<String>,
    /// Required-reason categories of the app's own code, with their
    /// reasons (`NSPrivacyAccessedAPIType…`).
    pub apis: Vec<(String, Vec<String>)>,
    /// `NSPrivacyCollectedDataTypes`.
    pub collected: Vec<Collected>,
}

impl Privacy {
    /// Reads `[privacy]`, `[privacy.apis]` and `[privacy.collected]` from
    /// the parsed parallax.toml (`section.key` → value).
    pub fn load(config: &HashMap<String, String>, has_tracking_text: bool) -> Result<Self, String> {
        let get = |k: &str| config.get(k).filter(|v| !v.is_empty()).cloned();
        let tracking = match get("privacy.tracking").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(v) => {
                return Err(format!(
                    "parallax.toml [privacy] tracking: true or false, not {v:?}"
                ));
            }
        };
        let tracking_domains = get("privacy.tracking_domains")
            .map(|v| parse_list(&v))
            .unwrap_or_default()
            .into_iter()
            .map(|d| domain(&d))
            .collect::<Result<Vec<_>, _>>()?;
        if tracking && tracking_domains.is_empty() {
            return Err("parallax.toml [privacy] tracking = true: list the domains that track in tracking_domains (Apple requires at least one)".into());
        }
        if tracking && !has_tracking_text {
            return Err("parallax.toml [privacy] tracking = true: add `tracking = \"why\"` under [permissions] (NSUserTrackingUsageDescription, the App Tracking Transparency prompt)".into());
        }
        let mut keys: Vec<&String> = config.keys().collect();
        keys.sort();
        let mut apis = Vec::new();
        let mut collected = Vec::new();
        for key in keys {
            let value = &config[key];
            if let Some(name) = key.strip_prefix("privacy.apis.") {
                let (_, apple, approved) = API_CATEGORIES
                    .iter()
                    .find(|(n, ..)| *n == name)
                    .ok_or_else(|| {
                        format!(
                            "parallax.toml [privacy.apis] {name}: not a required-reason API category ({})",
                            API_CATEGORIES.map(|c| c.0).join(", ")
                        )
                    })?;
                let reasons = parse_list(value);
                if reasons.is_empty() {
                    return Err(format!(
                        "parallax.toml [privacy.apis] {name}: give at least one reason ({})",
                        approved.join(", ")
                    ));
                }
                if let Some(bad) = reasons.iter().find(|r| !approved.contains(&r.as_str())) {
                    return Err(format!(
                        "parallax.toml [privacy.apis] {name}: {bad:?} is not one of Apple's reasons for it ({}); a newer reason is not accepted here yet",
                        approved.join(", ")
                    ));
                }
                apis.push((apple.to_string(), reasons));
            } else if let Some(name) = key.strip_prefix("privacy.collected.") {
                collected.push(collected_entry(name, value)?);
            } else if let Some(name) = key.strip_prefix("privacy.")
                && !matches!(name, "tracking" | "tracking_domains")
            {
                return Err(format!(
                    "parallax.toml [privacy] {name}: unknown (tracking, tracking_domains; [privacy.apis], [privacy.collected])"
                ));
            }
        }
        Ok(Privacy {
            tracking,
            tracking_domains,
            apis,
            collected,
        })
    }

    /// `PrivacyInfo.xcprivacy`: an XML property list.
    pub fn plist(&self) -> String {
        let strings = |items: &[String]| -> String {
            items
                .iter()
                .map(|item| format!("\t\t\t\t<string>{}</string>\n", xml_escape(item)))
                .collect()
        };
        let flag = |on: bool| if on { "<true/>" } else { "<false/>" };
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- Generated by cargo-parallax from parallax.toml's [privacy]. Rewritten every run. -->\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n",
        );
        out += &format!(
            "\t<key>NSPrivacyTracking</key>\n\t{}\n",
            flag(self.tracking)
        );
        out += &format!(
            "\t<key>NSPrivacyTrackingDomains</key>\n\t<array>\n{}\t</array>\n",
            self.tracking_domains
                .iter()
                .map(|d| format!("\t\t<string>{}</string>\n", xml_escape(d)))
                .collect::<String>()
        );
        out += "\t<key>NSPrivacyCollectedDataTypes</key>\n\t<array>\n";
        for c in &self.collected {
            out += &format!(
                "\t\t<dict>\n\t\t\t<key>NSPrivacyCollectedDataType</key>\n\t\t\t<string>{}</string>\n\t\t\t<key>NSPrivacyCollectedDataTypeLinked</key>\n\t\t\t{}\n\t\t\t<key>NSPrivacyCollectedDataTypeTracking</key>\n\t\t\t{}\n\t\t\t<key>NSPrivacyCollectedDataTypePurposes</key>\n\t\t\t<array>\n{}\t\t\t</array>\n\t\t</dict>\n",
                xml_escape(&c.kind),
                flag(c.linked),
                flag(c.tracking),
                strings(&c.purposes)
            );
        }
        out += "\t</array>\n\t<key>NSPrivacyAccessedAPITypes</key>\n\t<array>\n";
        for (category, reasons) in &self.apis {
            out += &format!(
                "\t\t<dict>\n\t\t\t<key>NSPrivacyAccessedAPIType</key>\n\t\t\t<string>{}</string>\n\t\t\t<key>NSPrivacyAccessedAPITypeReasons</key>\n\t\t\t<array>\n{}\t\t\t</array>\n\t\t</dict>\n",
                xml_escape(category),
                strings(reasons)
            );
        }
        out += "\t</array>\n</dict>\n</plist>\n";
        out
    }
}

/// `[privacy]` of a parsed parallax.toml as `section.key` → value, a list as `["a", "b"]`.
pub fn flatten(table: &toml::Table) -> HashMap<String, String> {
    fn walk(prefix: &str, table: &toml::Table, out: &mut HashMap<String, String>) {
        for (key, value) in table {
            let name = format!("{prefix}.{key}");
            match value {
                toml::Value::Table(inner) => walk(&name, inner, out),
                toml::Value::String(text) => {
                    out.insert(name, text.clone());
                }
                toml::Value::Array(items) => {
                    let items: Vec<String> = items
                        .iter()
                        .map(|item| format!("{:?}", item.as_str().unwrap_or_default()))
                        .collect();
                    out.insert(name, format!("[{}]", items.join(", ")));
                }
                other => {
                    out.insert(name, other.to_string());
                }
            }
        }
    }
    let mut out = HashMap::new();
    walk("privacy", table, &mut out);
    out
}

/// A list as written in a toml value: `["a", "b"]` or `a, b`.
fn parse_list(raw: &str) -> Vec<String> {
    let inner = raw.trim().trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// `email_address = ["app_functionality", "linked"]`: a data type, its
/// purposes, and the flags `linked` and `tracking`.
fn collected_entry(name: &str, value: &str) -> Result<Collected, String> {
    let (_, suffix) = DATA_TYPES.iter().find(|(n, _)| *n == name).ok_or_else(|| {
        format!(
            "parallax.toml [privacy.collected] {name}: not one of Apple's data types ({})",
            DATA_TYPES.map(|d| d.0).join(", ")
        )
    })?;
    let mut entry = Collected {
        kind: format!("NSPrivacyCollectedDataType{suffix}"),
        linked: false,
        tracking: false,
        purposes: Vec::new(),
    };
    for word in parse_list(value) {
        match word.as_str() {
            "linked" => entry.linked = true,
            "tracking" => entry.tracking = true,
            w => {
                let (_, p) = PURPOSES.iter().find(|(n, _)| *n == w).ok_or_else(|| {
                    format!(
                        "parallax.toml [privacy.collected] {name}: {w:?} is neither a purpose ({}) nor linked / tracking",
                        PURPOSES.map(|p| p.0).join(", ")
                    )
                })?;
                entry
                    .purposes
                    .push(format!("NSPrivacyCollectedDataTypePurpose{p}"));
            }
        }
    }
    if entry.purposes.is_empty() {
        return Err(format!(
            "parallax.toml [privacy.collected] {name}: say why it is collected ({})",
            PURPOSES.map(|p| p.0).join(", ")
        ));
    }
    Ok(entry)
}

/// A tracking domain: a host name, lower case.
fn domain(raw: &str) -> Result<String, String> {
    let host = raw.trim().to_ascii_lowercase();
    let ok = host.contains('.')
        && !host.starts_with(['.', '-'])
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if ok {
        Ok(host)
    } else {
        Err(format!(
            "parallax.toml [privacy] tracking_domains: {raw:?} is not a domain (\"ads.example.com\")"
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn load(text: &str, tracking_text: bool) -> Result<Privacy, String> {
        let table: toml::Table = toml::from_str(text).unwrap();
        let section = table.get("privacy").and_then(|v| v.as_table()).cloned();
        let config = section.map(|t| flatten(&t)).unwrap_or_default();
        Privacy::load(&config, tracking_text)
    }

    #[test]
    fn reads_the_privacy_sections() {
        let p = load(
            "[privacy]\ntracking = true\ntracking_domains = [\"Ads.Example.com\"]\n\
             [privacy.apis]\nuser_defaults = [\"CA92.1\", \"1C8F.1\"]\n\
             [privacy.collected]\nemail_address = [\"app_functionality\", \"linked\"]\n\
             crash_data = [\"analytics\", \"tracking\"]\n",
            true,
        )
        .unwrap();
        assert!(p.tracking);
        assert_eq!(p.tracking_domains, ["ads.example.com"]);
        assert_eq!(
            p.apis,
            [(
                "NSPrivacyAccessedAPICategoryUserDefaults".to_string(),
                vec!["CA92.1".to_string(), "1C8F.1".to_string()]
            )]
        );
        assert_eq!(
            p.collected,
            [
                Collected {
                    kind: "NSPrivacyCollectedDataTypeCrashData".into(),
                    linked: false,
                    tracking: true,
                    purposes: vec!["NSPrivacyCollectedDataTypePurposeAnalytics".into()],
                },
                Collected {
                    kind: "NSPrivacyCollectedDataTypeEmailAddress".into(),
                    linked: true,
                    tracking: false,
                    purposes: vec!["NSPrivacyCollectedDataTypePurposeAppFunctionality".into()],
                },
            ]
        );
        let plist = p.plist();
        assert!(plist.contains("<string>ads.example.com</string>"));
        assert!(plist.contains("<string>1C8F.1</string>"));
        assert!(plist.contains("<key>NSPrivacyTracking</key>\n\t<true/>"));
    }

    #[test]
    fn nothing_declared_is_no_tracking() {
        assert_eq!(
            load("[app]\nname = \"x\"\n", false).unwrap(),
            Privacy::default()
        );
    }

    #[test]
    fn refuses_what_apple_would() {
        for (toml, says) in [
            ("[privacy]\ntracking = \"yes\"\n", "true or false"),
            ("[privacy]\ntracking = true\n", "tracking_domains"),
            (
                "[privacy]\ntracking = true\ntracking_domains = [\"a.com\"]\n",
                "NSUserTrackingUsageDescription",
            ),
            (
                "[privacy]\ntracking_domains = [\"https://a.com\"]\n",
                "not a domain",
            ),
            (
                "[privacy.apis]\nuser_defaults = [\"CA92.2\"]\n",
                "not one of Apple's reasons",
            ),
            (
                "[privacy.apis]\nfile_timestamp = [\"CA92.1\"]\n",
                "not one of Apple's reasons",
            ),
            (
                "[privacy.apis]\nclipboard = [\"CA92.1\"]\n",
                "not a required-reason API category",
            ),
            ("[privacy.apis]\ndisk_space = []\n", "at least one reason"),
            (
                "[privacy.collected]\nemail = [\"analytics\"]\n",
                "not one of Apple's data types",
            ),
            (
                "[privacy.collected]\nemail_address = [\"linked\"]\n",
                "say why",
            ),
            (
                "[privacy.collected]\nemail_address = [\"marketing\"]\n",
                "neither a purpose",
            ),
            ("[privacy]\ntracker = true\n", "unknown"),
        ] {
            let err = load(toml, false).unwrap_err();
            assert!(err.contains(says), "{toml:?}: {err}");
        }
    }
}
