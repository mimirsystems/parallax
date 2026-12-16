//! `[[app.file_types]]`: the files the app opens, written for each target (docs/cli-file-types.md). iPhone and Mac: a
//! `CFBundleDocumentTypes` entry and the `UTExportedTypeDeclarations` entry it names, one type id for the whole kind
//! (`<app id>.filetype.<name>`). Android: `VIEW` intent filters on the Activity, by MIME type and by file name ending.
//! Opened files arrive as `AppOpened { by: File }` (docs/app-opened.md).

use std::collections::BTreeMap;

use crate::error::CliError;
use crate::plugin::PlistValue;
use crate::template::xml_escape;

/// A kind of file the app opens.
#[derive(Debug, PartialEq, Clone)]
pub struct FileType {
    /// Shown to the person ("Note").
    pub name: String,
    /// Without the dot; lower case.
    pub extensions: Vec<String>,
    pub mime_types: Vec<String>,
    /// Whether the app also changes the file (the document role): `Editor`, else `Viewer`.
    pub editor: bool,
}

impl FileType {
    pub fn new(
        name: String,
        extensions: Vec<String>,
        mime_types: Vec<String>,
        editor: bool,
    ) -> Result<Self, CliError> {
        let bad = |why: &str| Err(CliError::BadFileType(format!("{name:?}: {why}")));
        if name.trim().is_empty() {
            return bad("needs a name");
        }
        // The type id is built from the name's letters and digits alone.
        if !name.chars().any(|c| c.is_ascii_alphanumeric()) {
            return bad("needs a letter or digit in its name");
        }
        if extensions.is_empty() && mime_types.is_empty() {
            return bad("needs extensions or mime_types");
        }
        if let Some(extension) = extensions
            .iter()
            .find(|e| e.is_empty() || !e.chars().all(|c| c.is_ascii_alphanumeric()))
        {
            return bad(&format!(
                "extension {extension:?} is letters and digits, with no dot"
            ));
        }
        if let Some(mime) = mime_types.iter().find(|m| m.split('/').count() != 2) {
            return bad(&format!("mime type {mime:?} is not type/subtype"));
        }
        Ok(Self {
            extensions: extensions.iter().map(|e| e.to_ascii_lowercase()).collect(),
            name,
            mime_types,
            editor,
        })
    }

    /// The name's letters and digits: what the type id is built from.
    pub(crate) fn slug(&self) -> String {
        self.name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect()
    }

    /// The type id of this kind: the app id and the name's letters and digits.
    fn type_id(&self, app_id: &str) -> String {
        format!("{app_id}.filetype.{}", self.slug())
    }
}

fn strings(list: &[String]) -> PlistValue {
    PlistValue::Array(list.iter().cloned().map(PlistValue::String).collect())
}

fn dict<const N: usize>(entries: [(&str, PlistValue); N]) -> PlistValue {
    PlistValue::Dict(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// The Info.plist keys of iPhone and Mac for `types`; none without any.
pub fn plist(types: &[FileType], app_id: &str) -> Vec<(&'static str, PlistValue)> {
    if types.is_empty() {
        return Vec::new();
    }
    let documents = types.iter().map(|t| {
        dict([
            ("CFBundleTypeName", PlistValue::String(t.name.clone())),
            (
                "CFBundleTypeRole",
                PlistValue::String(if t.editor { "Editor" } else { "Viewer" }.into()),
            ),
            ("LSHandlerRank", PlistValue::String("Owner".into())),
            ("LSItemContentTypes", strings(&[t.type_id(app_id)])),
        ])
    });
    let declarations = types.iter().map(|t| {
        dict([
            ("UTTypeIdentifier", PlistValue::String(t.type_id(app_id))),
            ("UTTypeDescription", PlistValue::String(t.name.clone())),
            ("UTTypeConformsTo", strings(&["public.data".into()])),
            (
                "UTTypeTagSpecification",
                dict([
                    ("public.filename-extension", strings(&t.extensions)),
                    ("public.mime-type", strings(&t.mime_types)),
                ]),
            ),
        ])
    });
    vec![
        (
            "CFBundleDocumentTypes",
            PlistValue::Array(documents.collect()),
        ),
        (
            "UTExportedTypeDeclarations",
            PlistValue::Array(declarations.collect()),
        ),
        // Xcode warns without it: the app takes a copy (iOS's `Inbox`), never the file where it lies.
        ("LSSupportsOpeningDocumentsInPlace", PlistValue::Bool(false)),
    ]
}

/// The Activity's intent filters for `types`, as manifest text; empty without any. A file manager says either a MIME type
/// or only a name, so each kind gets a filter for each.
pub fn android_filters(types: &[FileType]) -> String {
    let filter = |data: String| {
        format!(
            "            <intent-filter>\n                <action android:name=\"android.intent.action.VIEW\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <category android:name=\"android.intent.category.BROWSABLE\" />\n                <data android:scheme=\"content\" />\n                <data android:scheme=\"file\" />\n{data}            </intent-filter>\n"
        )
    };
    let mut out = String::new();
    for kind in types {
        if !kind.mime_types.is_empty() {
            out += &filter(
                kind.mime_types
                    .iter()
                    .map(|m| {
                        format!(
                            "                <data android:mimeType=\"{}\" />\n",
                            xml_escape(m)
                        )
                    })
                    .collect(),
            );
        }
        if !kind.extensions.is_empty() {
            // `.*\.ext`, as a path pattern writes it; any type, since a file manager often says only octet-stream.
            let mut data = String::from(
                "                <data android:mimeType=\"*/*\" />\n                <data android:host=\"*\" />\n",
            );
            for extension in &kind.extensions {
                data += &format!(
                    "                <data android:pathPattern=\".*\\\\.{extension}\" />\n"
                );
            }
            out += &filter(data);
        }
    }
    out
}
