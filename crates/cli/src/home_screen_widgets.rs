//! Home-screen widgets and controls: the app's `[[widgets]]` kinds of parallax.toml, written at build time into what each OS reads
//! (plugins/home-screen-widgets/README.md). On iPhone, the `@main` WidgetBundle of the extension whose `widget_bundle` asks for
//! it, and the App Group the app shares with it; on Android, one `AppWidgetProvider` subclass per kind, its
//! `appwidget-provider` XML and its manifest receiver. `[[controls]]` are one Control Center button (iOS 18) and one quick-settings tile (Android)
//! each, running an `AppAction` in the app.
//!
//! The Android side follows Prism's android-run.sh (0xtlt/prismsdk crates/prism-cli/platform/scripts/android-run.sh @
//! d8dad48, its widget loop; Copyright (c) 2026 Prism contributors, MIT OR Apache-2.0, third_party/prism/): the sizes
//! and cells per family, the subclass, the provider XML and the receiver. The iPhone side is ours.

use std::path::Path;

use serde::Deserialize;

use crate::error::CliError;
use crate::plugin::{Extension, PlistValue};
use crate::template::xml_escape;

/// A family: WidgetKit's name, and on Android its size in dp and launcher cells (Prism's `sizes`), none for the lock
/// screen's. To add one: a row, and one in parallax-home-screen-widgets' `WidgetFamily::ALL`.
const FAMILIES: [(&str, Option<[u32; 4]>); 7] = [
    ("systemSmall", Some([110, 110, 2, 2])),
    ("systemMedium", Some([250, 110, 4, 2])),
    ("systemLarge", Some([250, 250, 4, 4])),
    ("systemExtraLarge", Some([500, 250, 6, 4])),
    ("accessoryCircular", None),
    ("accessoryRectangular", None),
    ("accessoryInline", None),
];

/// `android_resize` → `android:resizeMode`.
const RESIZE: [(&str, &str); 4] = [
    ("none", "none"),
    ("horizontal", "horizontal"),
    ("vertical", "vertical"),
    ("both", "horizontal|vertical"),
];

/// Where the generated subclasses go, under the Gradle project: a Java source directory of its own (build.gradle names
/// every one; `src/main/java` is not among them).
pub const JAVA_DIR: &str = "src/generated/java";

/// The App Group the app and the extension share; `PARALLAX_APP_ID` is the app's id (Generated.xcconfig).
const APP_GROUP: &str = "group.$(PARALLAX_APP_ID)";

/// One `[[widgets]]` table as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeScreenWidgetToml {
    id: String,
    title: String,
    description: Option<String>,
    ios_families: Option<Vec<String>>,
    android_min_size: Option<[u32; 2]>,
    android_resize: Option<String>,
}

/// One widget kind, checked.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeScreenWidget {
    /// Letters, digits, `_` and `-`: the kind WidgetKit and the Rust side know it by.
    pub id: String,
    pub title: String,
    pub description: String,
    /// WidgetKit family names (`FAMILIES`); default `systemSmall`.
    pub ios_families: Vec<String>,
    /// dp; default: the smallest Android family's size among `ios_families`.
    pub android_min_size: [u32; 2],
    /// The launcher cells it takes at first.
    pub android_cells: [u32; 2],
    /// `android:resizeMode`; default `both`.
    pub android_resize: &'static str,
}

impl HomeScreenWidgetToml {
    pub fn check(self) -> Result<HomeScreenWidget, CliError> {
        let bad = |reason: String| CliError::BadWidget {
            id: self.id.clone(),
            reason,
        };
        let id_ok = !self.id.is_empty()
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !id_ok {
            return Err(bad("id: letters, digits, `_` and `-` only".into()));
        }
        if let Some(size) = self.android_min_size
            && size.contains(&0)
        {
            return Err(bad("android_min_size: both dimensions above 0".into()));
        }
        let ios_families = self
            .ios_families
            .clone()
            .unwrap_or_else(|| vec!["systemSmall".into()]);
        let mut android = None;
        for name in &ios_families {
            let row = FAMILIES.iter().find(|(family, _)| family == name);
            let Some((_, size)) = row else {
                return Err(bad(format!("ios_families: no family `{name}`")));
            };
            android = android.or(*size);
        }
        let [width, height, cells_x, cells_y] = android.unwrap_or([110, 110, 2, 2]);
        let resize = self.android_resize.as_deref().unwrap_or("both");
        let Some((_, android_resize)) = RESIZE.iter().find(|(name, _)| *name == resize) else {
            return Err(bad(format!(
                "android_resize: `{resize}` is not none, horizontal, vertical or both"
            )));
        };
        Ok(HomeScreenWidget {
            id: self.id,
            title: self.title,
            description: self.description.unwrap_or_default(),
            ios_families,
            android_min_size: self.android_min_size.unwrap_or([width, height]),
            android_cells: [cells_x, cells_y],
            android_resize,
        })
    }
}

/// One `[[controls]]` table as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlToml {
    id: String,
    title: String,
    /// The `AppAction`'s name, as `cx.build_action` knows it.
    action: String,
    /// An SF Symbol (iPhone).
    symbol: Option<String>,
    /// A drawable of the app's resources (Android); default one the plugin ships.
    android_icon: Option<String>,
    opens_app: Option<bool>,
}

/// One control, checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// Letters, digits, `_` and `-`.
    pub id: String,
    pub title: String,
    pub action: String,
    pub symbol: String,
    pub android_icon: String,
    /// The press also brings the app to the front (default: no, the action runs in the app without a window).
    pub opens_app: bool,
}

impl ControlToml {
    pub fn check(self) -> Result<Control, CliError> {
        let id_ok = !self.id.is_empty()
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        // A drawable resource name is emitted into the manifest verbatim: lowercase
        // letters, digits and `_`, starting with a letter (never a quote or space).
        let icon_ok = self.android_icon.as_ref().is_none_or(|icon| {
            icon.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && icon
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        });
        let reason = match (id_ok, self.action.is_empty(), icon_ok) {
            (false, _, _) => "id: letters, digits, `_` and `-` only",
            (_, true, _) => "action: the AppAction's name",
            (_, _, false) => "android_icon: a drawable name (lowercase letters, digits, `_`)",
            _ => "",
        };
        if !reason.is_empty() {
            return Err(CliError::BadControl {
                id: self.id,
                reason: reason.into(),
            });
        }
        Ok(Control {
            id: self.id,
            title: self.title,
            action: self.action,
            symbol: self.symbol.unwrap_or_else(|| "circle.fill".into()),
            android_icon: self
                .android_icon
                .unwrap_or_else(|| "parallax_control_tile".into()),
            opens_app: self.opens_app.unwrap_or(false),
        })
    }
}

/// A Swift string literal.
fn swift_string(text: &str) -> String {
    format!("{:?}", text)
}

/// The iPhone side: each `widget_bundle` extension's `@main` file (added to its files, under `project`), and for an
/// app with widgets the App Group in the extension that draws them. Returns the files to write, relative to `project`.
pub fn ios(
    widgets: &[HomeScreenWidget],
    controls: &[Control],
    extensions: &mut [Extension],
    project: &Path,
) -> Result<Vec<(String, String)>, CliError> {
    let drawn = extensions.iter().any(|extension| {
        extension
            .widget_bundle
            .as_ref()
            .is_some_and(|bundle| bundle.app_widget.is_some())
    });
    if !widgets.is_empty() && !drawn {
        return Err(CliError::WidgetsWithoutRenderer);
    }
    let controlled = extensions.iter().any(|extension| {
        extension
            .widget_bundle
            .as_ref()
            .is_some_and(|bundle| bundle.app_control.is_some())
    });
    if !controls.is_empty() && !controlled {
        return Err(CliError::ControlsWithoutRenderer);
    }
    let mut files = Vec::new();
    for extension in extensions.iter_mut() {
        let Some(bundle) = extension.widget_bundle.clone() else {
            continue;
        };
        let mut lines = bundle.widgets.clone();
        // A `Widget` per kind (WidgetKit makes each with `init()`), whose body is `app_widget`'s.
        let mut kinds = String::new();
        if let Some(app_widget) = &bundle.app_widget {
            for (number, widget) in widgets.iter().enumerate() {
                let families: Vec<String> = widget
                    .ios_families
                    .iter()
                    .map(|family| format!(".{family}"))
                    .collect();
                kinds += &format!(
                    "\n/// [[widgets]] {}\nstruct {app_widget}{number}: Widget {{\n    var body: some WidgetConfiguration {{\n        {app_widget}(kind: {}, title: {}, description: {}, families: [{}]).body\n    }}\n}}\n",
                    widget.id,
                    swift_string(&widget.id),
                    swift_string(&widget.title),
                    swift_string(&widget.description),
                    families.join(", ")
                );
                lines.push(format!("{app_widget}{number}()"));
            }
            if !widgets.is_empty() || !controls.is_empty() {
                let group = PlistValue::String(APP_GROUP.into());
                extension.entitlements.insert(
                    "com.apple.security.application-groups".into(),
                    PlistValue::Array(vec![group.clone()]),
                );
                extension
                    .info_plist
                    .insert("ParallaxAppGroup".into(), group);
            }
        }
        // A `ControlWidget` per control (iOS 18), listed under an availability check. `app_control` is the type for a
        // button that runs its action in the app; `<app_control>Opening` brings the app to the front too.
        if let Some(app_control) = &bundle.app_control {
            for (number, control) in controls.iter().enumerate() {
                let opening = if control.opens_app { "Opening" } else { "" };
                kinds += &format!(
                    "\n/// [[controls]] {}\n@available(iOS 18.0, *)\nstruct {app_control}Widget{number}: ControlWidget {{\n    var body: some ControlWidgetConfiguration {{\n        {app_control}{opening}(kind: {}, title: {}, symbol: {}, action: {}).body\n    }}\n}}\n",
                    control.id,
                    swift_string(&control.id),
                    swift_string(&control.title),
                    swift_string(&control.symbol),
                    swift_string(&control.action)
                );
                lines.push(format!(
                    "if #available(iOS 18.0, *) {{\n            {app_control}Widget{number}()\n        }}"
                ));
            }
        }
        if lines.is_empty() {
            return Err(CliError::EmptyWidgetBundle(extension.name.clone()));
        }
        let path = format!("Extensions/{0}/{0}Bundle.swift", extension.name);
        extension.files.push(project.join(&path));
        files.push((path, bundle_swift(&extension.name, &lines) + &kinds));
    }
    Ok(files)
}

/// An extension name as a Swift type name: target names may hold `-` and start with a
/// digit, neither of which a type name may. Paths and bundle ids keep the raw name.
fn swift_type_name(name: &str) -> String {
    let mut out = String::new();
    let mut capitalize = true;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if capitalize {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
            capitalize = false;
        } else {
            capitalize = true;
        }
    }
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        out.insert(0, 'X');
    }
    out
}

/// WidgetBundleBuilder takes at most 10 widgets in one block: more go into nested bundles of 10.
fn bundle_swift(name: &str, lines: &[String]) -> String {
    let name = swift_type_name(name);
    let body = |widgets: &[String]| -> String {
        widgets
            .iter()
            .map(|widget| format!("        {widget}\n"))
            .collect()
    };
    let mut text = String::from(
        "// Generated by cargo-parallax from the plugins' widget_bundle and parallax.toml's [[widgets]]. Rewritten every run.\nimport SwiftUI\nimport WidgetKit\n\n",
    );
    let chunks: Vec<&[String]> = lines.chunks(10).collect();
    match chunks.as_slice() {
        [one] => {
            text += &format!(
                "@main\nstruct {name}Bundle: WidgetBundle {{\n    var body: some Widget {{\n{}    }}\n}}\n",
                body(one)
            );
        }
        _ => {
            let parts: Vec<String> = (0..chunks.len())
                .map(|number| format!("{name}Bundle{number}().body"))
                .collect();
            text += &format!(
                "@main\nstruct {name}Bundle: WidgetBundle {{\n    var body: some Widget {{\n{}    }}\n}}\n",
                body(&parts)
            );
            for (number, chunk) in chunks.iter().enumerate() {
                text += &format!(
                    "\nstruct {name}Bundle{number}: WidgetBundle {{\n    var body: some Widget {{\n{}    }}\n}}\n",
                    body(chunk)
                );
            }
        }
    }
    text
}

/// The Android side, for an app with widgets: (files to write under the Gradle project, the manifest receivers).
/// `provider`: the plugins' `app_widget_provider`; widgets without one fail.
pub fn android(
    widgets: &[HomeScreenWidget],
    provider: Option<&str>,
    app_id: &str,
) -> Result<(Vec<(String, String)>, String), CliError> {
    if widgets.is_empty() {
        return Ok((Vec::new(), String::new()));
    }
    let provider = provider.ok_or(CliError::WidgetsWithoutRenderer)?;
    let package = format!("{app_id}.widgets");
    let package_dir = package.replace('.', "/");
    let mut files = Vec::new();
    let mut strings = String::new();
    let mut receivers = String::new();
    for widget in widgets {
        let name = widget.id.replace('-', "_");
        let resource = format!("parallax_widget_{}", name.to_lowercase());
        let [width, height] = widget.android_min_size;
        let [cells_x, cells_y] = widget.android_cells;
        files.push((
            format!("{JAVA_DIR}/{package_dir}/Widget_{name}.java"),
            format!(
                "// Generated by cargo-parallax from parallax.toml's [[widgets]]. Rewritten every run.\npackage {package};\n\n/** The {} widget. */\npublic final class Widget_{name} extends {provider} {{}}\n",
                widget.id
            ),
        ));
        files.push((
            format!("src/main/res/xml/{resource}.xml"),
            format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- Generated by cargo-parallax from parallax.toml's [[widgets]]. Rewritten every run. -->\n<appwidget-provider xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:minWidth=\"{width}dp\" android:minHeight=\"{height}dp\"\n    android:targetCellWidth=\"{cells_x}\" android:targetCellHeight=\"{cells_y}\"\n    android:resizeMode=\"{}\" android:widgetCategory=\"home_screen\"\n    android:initialLayout=\"@layout/parallax_surface_col_both\"\n    android:description=\"@string/{resource}\" android:updatePeriodMillis=\"0\" />\n",
                widget.android_resize
            ),
        ));
        strings += &format!(
            "    <string name=\"{resource}\">{}</string>\n",
            // aapt reads a backslash, a quote or an apostrophe as its own syntax.
            xml_escape(
                &widget
                    .description
                    .replace('\\', "\\\\")
                    .replace('\'', "\\'")
                    .replace('"', "\\\"")
            )
        );
        receivers += &format!(
            "        <receiver android:name=\"{package}.Widget_{name}\" android:exported=\"false\" android:label=\"{}\">\n            <intent-filter><action android:name=\"android.appwidget.action.APPWIDGET_UPDATE\" /></intent-filter>\n            <meta-data android:name=\"android.appwidget.provider\" android:resource=\"@xml/{resource}\" />\n        </receiver>\n",
            xml_escape(&widget.title)
        );
    }
    files.push((
        "src/main/res/values/parallax_widgets.xml".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- Generated by cargo-parallax from parallax.toml's [[widgets]]. Rewritten every run. -->\n<resources>\n{strings}</resources>\n"
        ),
    ));
    Ok((
        files,
        format!("        <!-- parallax.toml: [[widgets]] -->\n{receivers}"),
    ))
}

/// The Android side of `[[controls]]`: (files under the Gradle project, the manifest services), one `TileService`
/// subclass per control. `tile`: the plugins' `tile_service`; controls without one fail.
pub fn android_controls(
    controls: &[Control],
    tile: Option<&str>,
    app_id: &str,
) -> Result<(Vec<(String, String)>, String), CliError> {
    if controls.is_empty() {
        return Ok((Vec::new(), String::new()));
    }
    let tile = tile.ok_or(CliError::ControlsWithoutRenderer)?;
    let package = format!("{app_id}.widgets");
    let package_dir = package.replace('.', "/");
    let mut files = Vec::new();
    let mut services = String::new();
    for control in controls {
        let name = control.id.replace('-', "_");
        files.push((
            format!("{JAVA_DIR}/{package_dir}/Control_{name}.java"),
            format!(
                "// Generated by cargo-parallax from parallax.toml's [[controls]]. Rewritten every run.\npackage {package};\n\n/** The {} control's quick-settings tile. */\npublic final class Control_{name} extends {tile} {{\n    @Override protected String id() {{ return {:?}; }}\n    @Override protected String action() {{ return {:?}; }}\n    @Override protected boolean opensApp() {{ return {}; }}\n}}\n",
                control.id, control.id, control.action, control.opens_app
            ),
        ));
        services += &format!(
            "        <service android:name=\"{package}.Control_{name}\" android:exported=\"true\" android:label=\"{}\" android:icon=\"@drawable/{}\" android:permission=\"android.permission.BIND_QUICK_SETTINGS_TILE\">\n            <intent-filter><action android:name=\"android.service.quicksettings.action.QS_TILE\" /></intent-filter>\n        </service>\n",
            xml_escape(&control.title),
            xml_escape(&control.android_icon)
        );
    }
    Ok((
        files,
        format!("        <!-- parallax.toml: [[controls]] -->\n{services}"),
    ))
}
