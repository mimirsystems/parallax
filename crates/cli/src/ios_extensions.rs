//! iPhone extensions: second programs in the app's bundle (a widget, a notification service), each declared by a crate
//! as `[package.metadata.parallax.ios.extensions.<name>]` and built from that crate's Swift by Xcode. cargo parallax
//! writes each as a target of the generated Runner project, embedded in the app (docs/ios-extensions.md).
//!
//! `KINDS` and the extension's Info.plist shape are ported from expo/expo-apple-targets
//! packages/apple-targets/src/target.ts (`TARGET_REGISTRY`, `getTargetInfoPlistForType`), its build settings from
//! configuration-list.ts (`createDefaultConfigurationList`), @ 8aa4c95. Copyright (c) 2025 Evan Bacon. MIT, see
//! third_party/apple-targets/LICENSE. Writing the targets into the project is ours.

use std::hash::{Hash, Hasher};

use crate::plugin::{Extension, PlistValue, plist_value};
use crate::template::xml_escape;

/// One kind of extension: what iOS knows it by. To add one: a row from apple-targets' `TARGET_REGISTRY`.
#[derive(Debug, PartialEq)]
pub struct Kind {
    /// Its name in `kind = "…"`.
    pub name: &'static str,
    /// `NSExtensionPointIdentifier`.
    point: &'static str,
    /// `NSExtensionPrincipalClass`, for kinds iOS starts through a class rather than `@main`.
    principal_class: Option<&'static str>,
}

pub const KINDS: [Kind; 4] = [
    Kind {
        name: "widget",
        point: "com.apple.widgetkit-extension",
        principal_class: None,
    },
    Kind {
        name: "notification-service",
        point: "com.apple.usernotifications.service",
        principal_class: Some("$(PRODUCT_MODULE_NAME).NotificationService"),
    },
    Kind {
        name: "notification-content",
        point: "com.apple.usernotifications.content-extension",
        principal_class: Some("$(PRODUCT_MODULE_NAME).NotificationViewController"),
    },
    Kind {
        name: "share",
        point: "com.apple.share-services",
        principal_class: Some("$(PRODUCT_MODULE_NAME).ShareViewController"),
    },
];

/// The Runner project's own objects the extensions hook into (crates/cli/templates/ios/Runner.xcodeproj).
const PROJECT: &str = "97C146E61CF9000F007C117D";
const DEBUG_XCCONFIG: &str = "9740EEB21CF90195004384FC";
const RELEASE_XCCONFIG: &str = "7AFA3C8E1D35360C0083082E";
const EMBED_PHASE: &str = "50A11A0E0000000000000001";

/// Letters, digits and `-`: a target name that is also a bundle id's last part.
pub fn is_target_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Where an extension's generated files go, relative to the project.
fn dir(extension: &Extension) -> String {
    format!("Extensions/{}", extension.name)
}

/// The extension's entitlements file, relative to the project (written when it has any).
pub fn entitlements_path(extension: &Extension) -> String {
    format!("{}/{}.entitlements", dir(extension), extension.name)
}

/// A stable 24-digit object id for `role` of `extension` (`role` numbers a file too).
fn id(extension: &Extension, role: &str, number: usize) -> String {
    let mut hasher = std::hash::DefaultHasher::new();
    (&extension.name, role, number).hash(&mut hasher);
    format!("{:016X}{:08X}", hasher.finish(), number)
}

/// A pbxproj string, always quoted.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The files cargo parallax writes for each extension: its Info.plist and, with any, its entitlements.
pub fn files(extensions: &[Extension], name: &str) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for extension in extensions {
        let mut ns_extension = vec![(
            "NSExtensionPointIdentifier".to_string(),
            PlistValue::String(extension.kind.point.into()),
        )];
        if let Some(class) = extension.kind.principal_class {
            ns_extension.push((
                "NSExtensionPrincipalClass".into(),
                PlistValue::String(class.into()),
            ));
        }
        if !extension.attributes.is_empty() {
            ns_extension.push((
                "NSExtensionAttributes".into(),
                PlistValue::Dict(extension.attributes.clone()),
            ));
        }
        // The app's version, from Generated.xcconfig through the base configuration, as the app's Info.plist has it.
        let mut keys: Vec<(String, PlistValue)> = [
            ("CFBundleDevelopmentRegion", "$(DEVELOPMENT_LANGUAGE)"),
            ("CFBundleDisplayName", name),
            ("CFBundleExecutable", "$(EXECUTABLE_NAME)"),
            ("CFBundleIdentifier", "$(PRODUCT_BUNDLE_IDENTIFIER)"),
            ("CFBundleInfoDictionaryVersion", "6.0"),
            ("CFBundleName", "$(PRODUCT_NAME)"),
            ("CFBundlePackageType", "$(PRODUCT_BUNDLE_PACKAGE_TYPE)"),
            ("CFBundleShortVersionString", "$(PARALLAX_BUILD_NAME)"),
            ("CFBundleVersion", "$(PARALLAX_BUILD_NUMBER)"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_string(), PlistValue::String(value.into())))
        .collect();
        keys.push((
            "NSExtension".into(),
            PlistValue::Dict(ns_extension.into_iter().collect()),
        ));
        keys.extend(extension.info_plist.clone());
        files.push((format!("{}/Info.plist", dir(extension)), plist(&keys)));
        if !extension.entitlements.is_empty() {
            let entitlements: Vec<(String, PlistValue)> =
                extension.entitlements.clone().into_iter().collect();
            files.push((
                format!("{}/{}.entitlements", dir(extension), extension.name),
                plist(&entitlements),
            ));
        }
    }
    files
}

fn plist(keys: &[(String, PlistValue)]) -> String {
    let entries: String = keys
        .iter()
        .map(|(key, value)| {
            format!(
                "\t<key>{}</key>\n\t{}\n",
                xml_escape(key),
                plist_value(value)
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<!-- Generated by cargo-parallax. Rewritten every run. -->\n<plist version=\"1.0\">\n<dict>\n{entries}</dict>\n</plist>\n"
    )
}

/// `{{key}}` values for project.pbxproj: every extension's objects, and the lines that hook them into the Runner
/// project. All empty without extensions, so the project is as before.
pub fn project_vars(
    extensions: &[Extension],
    app_id: &str,
    min_ios: &str,
) -> Vec<(&'static str, String)> {
    let mut objects = String::new();
    let mut groups = String::new();
    let mut products = String::new();
    let mut dependencies = String::new();
    let mut targets = String::new();
    let mut embedded = String::new();
    for extension in extensions {
        let name = &extension.name;
        let [
            group,
            product,
            target,
            sources,
            list,
            debug,
            release,
            proxy,
            dependency,
            embed,
        ] = [
            "group",
            "product",
            "target",
            "sources",
            "list",
            "debug",
            "release",
            "proxy",
            "dependency",
            "embed",
        ]
        .map(|role| id(extension, role, 0));
        let appex = format!("{name}.appex");
        let mut children = String::new();
        let mut compiled = String::new();
        for (number, file) in extension.files.iter().enumerate() {
            let (reference, build) = (
                id(extension, "file", number),
                id(extension, "build", number),
            );
            let file_name = file.file_name().unwrap_or_default().to_string_lossy();
            objects += &format!(
                "\t\t{reference} /* {file_name} */ = {{isa = PBXFileReference; lastKnownFileType = sourcecode.swift; path = {}; sourceTree = \"<absolute>\"; }};\n\t\t{build} /* {file_name} in Sources */ = {{isa = PBXBuildFile; fileRef = {reference}; }};\n",
                quoted(&file.to_string_lossy())
            );
            children += &format!("\t\t\t\t{reference},\n");
            compiled += &format!("\t\t\t\t{build},\n");
        }
        for (role, path) in [
            ("info", format!("{}/Info.plist", dir(extension))),
            (
                "entitlements",
                format!("{}/{name}.entitlements", dir(extension)),
            ),
        ] {
            if role == "entitlements" && extension.entitlements.is_empty() {
                continue;
            }
            let reference = id(extension, role, 0);
            objects += &format!(
                "\t\t{reference} = {{isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = {}; sourceTree = SOURCE_ROOT; }};\n",
                quoted(&path)
            );
            children += &format!("\t\t\t\t{reference},\n");
        }
        let entitlements = match extension.entitlements.is_empty() {
            true => String::new(),
            false => format!("{}/{name}.entitlements", dir(extension)),
        };
        let settings = |optimization: &str| {
            format!(
                "\t\t\t\tAPPLICATION_EXTENSION_API_ONLY = YES;\n\t\t\t\tCODE_SIGN_ENTITLEMENTS = {};\n\t\t\t\tCODE_SIGN_STYLE = Automatic;\n\t\t\t\tINFOPLIST_FILE = {};\n\t\t\t\tIPHONEOS_DEPLOYMENT_TARGET = {min_ios};\n\t\t\t\tLD_RUNPATH_SEARCH_PATHS = \"$(inherited) @executable_path/Frameworks @executable_path/../../Frameworks\";\n\t\t\t\tPRODUCT_BUNDLE_IDENTIFIER = {};\n\t\t\t\tPRODUCT_NAME = \"$(TARGET_NAME)\";\n\t\t\t\tSKIP_INSTALL = YES;\n\t\t\t\tSWIFT_COMPILATION_MODE = wholemodule;\n\t\t\t\tSWIFT_OPTIMIZATION_LEVEL = \"{optimization}\";\n\t\t\t\tSWIFT_VERSION = 5.0;\n\t\t\t\tTARGETED_DEVICE_FAMILY = \"1,2\";\n",
                quoted(&entitlements),
                quoted(&format!("{}/Info.plist", dir(extension))),
                quoted(&format!("{app_id}.{name}")),
            )
        };
        objects += &format!(
            "\t\t{product} /* {appex} */ = {{isa = PBXFileReference; explicitFileType = \"wrapper.app-extension\"; includeInIndex = 0; path = {appex}; sourceTree = BUILT_PRODUCTS_DIR; }};
\t\t{embed} /* {appex} in Embed Foundation Extensions */ = {{isa = PBXBuildFile; fileRef = {product}; settings = {{ATTRIBUTES = (RemoveHeadersOnCopy, ); }}; }};
\t\t{group} /* {name} */ = {{
\t\t\tisa = PBXGroup;
\t\t\tchildren = (
{children}\t\t\t);
\t\t\tname = {name};
\t\t\tsourceTree = \"<group>\";
\t\t}};
\t\t{sources} /* Sources */ = {{
\t\t\tisa = PBXSourcesBuildPhase;
\t\t\tbuildActionMask = 2147483647;
\t\t\tfiles = (
{compiled}\t\t\t);
\t\t\trunOnlyForDeploymentPostprocessing = 0;
\t\t}};
\t\t{target} /* {name} */ = {{
\t\t\tisa = PBXNativeTarget;
\t\t\tbuildConfigurationList = {list};
\t\t\tbuildPhases = (
\t\t\t\t{sources},
\t\t\t);
\t\t\tbuildRules = (
\t\t\t);
\t\t\tdependencies = (
\t\t\t);
\t\t\tname = {name};
\t\t\tproductName = {name};
\t\t\tproductReference = {product};
\t\t\tproductType = \"com.apple.product-type.app-extension\";
\t\t}};
\t\t{proxy} = {{isa = PBXContainerItemProxy; containerPortal = {PROJECT}; proxyType = 1; remoteGlobalIDString = {target}; remoteInfo = {name}; }};
\t\t{dependency} = {{isa = PBXTargetDependency; target = {target}; targetProxy = {proxy}; }};
\t\t{list} = {{
\t\t\tisa = XCConfigurationList;
\t\t\tbuildConfigurations = (
\t\t\t\t{debug},
\t\t\t\t{release},
\t\t\t);
\t\t\tdefaultConfigurationIsVisible = 0;
\t\t\tdefaultConfigurationName = Release;
\t\t}};
\t\t{debug} /* Debug */ = {{
\t\t\tisa = XCBuildConfiguration;
\t\t\tbaseConfigurationReference = {DEBUG_XCCONFIG};
\t\t\tbuildSettings = {{
{}\t\t\t}};
\t\t\tname = Debug;
\t\t}};
\t\t{release} /* Release */ = {{
\t\t\tisa = XCBuildConfiguration;
\t\t\tbaseConfigurationReference = {RELEASE_XCCONFIG};
\t\t\tbuildSettings = {{
{}\t\t\t}};
\t\t\tname = Release;
\t\t}};
",
            settings("-Onone"),
            settings("-O"),
        );
        groups += &format!("\t\t\t\t{group} /* {name} */,\n");
        products += &format!("\t\t\t\t{product} /* {appex} */,\n");
        dependencies += &format!("\t\t\t\t{dependency},\n");
        targets += &format!("\t\t\t\t{target} /* {name} */,\n");
        embedded += &format!("\t\t\t\t{embed},\n");
    }
    let phase = match extensions.is_empty() {
        true => String::new(),
        false => {
            objects += &format!(
                "\t\t{EMBED_PHASE} /* Embed Foundation Extensions */ = {{
\t\t\tisa = PBXCopyFilesBuildPhase;
\t\t\tbuildActionMask = 2147483647;
\t\t\tdstPath = \"\";
\t\t\tdstSubfolderSpec = 13;
\t\t\tfiles = (
{embedded}\t\t\t);
\t\t\tname = \"Embed Foundation Extensions\";
\t\t\trunOnlyForDeploymentPostprocessing = 0;
\t\t}};
"
            );
            format!("\t\t\t\t{EMBED_PHASE} /* Embed Foundation Extensions */,\n")
        }
    };
    vec![
        ("extension_objects", objects),
        ("extension_groups", groups),
        ("extension_products", products),
        ("extension_phase", phase),
        ("extension_dependencies", dependencies),
        ("extension_targets", targets),
    ]
}
