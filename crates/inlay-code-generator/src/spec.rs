//! The spec files as one checked [`Model`]: serde reads the keys (an unknown one is an error), `Model::read` then
//! resolves every name and refuses what would not compile, so an emitter never meets a broken spec.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::Deserialize;
use toml_edit::DocumentMut;

use crate::Error;
use crate::names::{
    TAKEN_COMMANDS, TAKEN_EVENTS, TAKEN_PROPS, TAKEN_VIEW_PROPS, is_snake, is_type, upper_camel,
};
use crate::types::{Literal, SCALARS, Type};

/// Types several kinds use; not a kind.
const SHARED: &str = "_shared.toml";

/// `changed_props_mask` has one bit per prop.
const MAX_PROPS: usize = 64;

/// A plugin's kinds and the types they use, which are one module in every language, so a kind may use the types of
/// another's file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub enums: IndexMap<String, Enum>,
    pub records: IndexMap<String, Record>,
    /// By file name.
    pub kinds: Vec<Kind>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Enum {
    pub doc: String,
    /// At least one; the first is the type's default.
    pub variants: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub doc: String,
    pub fields: Vec<Field>,
    /// An app makes them, for a prop or a command; the others only come in events.
    pub built: bool,
}

/// A prop or a record's field.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub doc: String,
    pub ty: Type,
    /// None when the constructor must take it.
    pub default: Option<Literal>,
}

/// An event or a command.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub name: String,
    pub doc: String,
    pub value: Option<Type>,
    /// The prop an event's value updates.
    pub updates_prop: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    pub name: String,
    pub doc: String,
    pub shape: Shape,
    /// The props the constructor takes, in order.
    pub constructor_props: Vec<String>,
    pub apple: Option<SwiftBaseClass>,
    pub android: bool,
    pub rust_targets: Vec<RustTarget>,
    pub props: Vec<Field>,
    pub events: Vec<Event>,
    pub commands: Vec<Event>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// OS state without a view.
    Object,
    View(View),
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub pointer_input: PointerInput,
    pub stacking: Stacking,
    pub sized_by_native_view: bool,
    pub off_screen_policy: OffScreenPolicy,
    pub reports_first_frame: bool,
    /// The plugin draws the kind itself (`crate::fallback::<kind>`) where the target has no view.
    pub parallax_fallback: bool,
    /// The corners Material's view draws itself, as big as it is.
    pub android_corner_radius: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PointerInput {
    PageOnly,
    SharedWithPage { drags_kept_by_view: Vec<Axis> },
    ViewOnly,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Stacking {
    #[default]
    BelowGpuiContent,
    AboveGpuiContent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OffScreenPolicy {
    ReturnToPool { views_made_ahead: usize },
    KeepState { max_live_views: usize },
}

/// The runtime class a kind's generated Swift base extends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SwiftBaseClass {
    /// `InlayView`, or an object's `InlayObject`.
    Plain,
    /// `SwiftUIInlayView`. (Compose needs no such choice: `ComposeInlayView` is a view a kind holds.)
    SwiftUi,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RustTarget {
    Windows,
    Linux,
    Web,
}

/// A kind's file. Its keys are docs/inlay-specs.md's.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindFile {
    kind: String,
    doc: String,
    #[serde(default)]
    native_object: bool,
    #[serde(default)]
    constructor_props: Vec<String>,
    pointer_input: Option<PointerInputKey>,
    drags_kept_by_view: Option<Vec<Axis>>,
    stacking: Option<Stacking>,
    sized_by_native_view: Option<bool>,
    pooled_views_made_ahead: Option<usize>,
    max_live_views: Option<usize>,
    reports_first_frame: Option<bool>,
    parallax_fallback: Option<bool>,
    android_corner_radius: Option<f32>,
    #[serde(default)]
    apple: AppleKey,
    #[serde(default)]
    android: bool,
    #[serde(default)]
    rust_targets: Vec<RustTarget>,
    #[serde(default)]
    props: IndexMap<String, PropKey>,
    #[serde(default)]
    enums: IndexMap<String, Vec<String>>,
    #[serde(default)]
    records: IndexMap<String, IndexMap<String, FieldKey>>,
    #[serde(default)]
    events: IndexMap<String, EventKey>,
    #[serde(default)]
    commands: IndexMap<String, CommandKey>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SharedFile {
    #[serde(default)]
    enums: IndexMap<String, Vec<String>>,
    #[serde(default)]
    records: IndexMap<String, IndexMap<String, FieldKey>>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PointerInputKey {
    PageOnly,
    SharedWithPage,
    ViewOnly,
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "expected true, false or \"swiftui\"")]
enum AppleKey {
    Class(bool),
    Named(SwiftUi),
}

#[derive(Deserialize)]
enum SwiftUi {
    #[serde(rename = "swiftui")]
    SwiftUi,
}

impl Default for AppleKey {
    fn default() -> Self {
        Self::Class(false)
    }
}

/// `"str"`, `"InlayIcon"`, `{ option = … }` or `{ array = … }`.
#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "expected a type: a name, { option = <type> } or { array = <type> }"
)]
enum TypeKey {
    Name(String),
    Of(TypeOf),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum TypeOf {
    Option(Box<TypeKey>),
    Array(Box<TypeKey>),
}

/// A record's field: a type its constructor takes, or as a prop.
#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "expected a type's name, or a field as a prop, e.g. { bool = true }"
)]
enum FieldKey {
    Type(String),
    Prop(Box<PropKey>),
}

/// `{ <type> = <default> }`, one type; `default` goes with `enum`, and with a record's `array`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, expecting = "a prop, e.g. { bool = false }")]
struct PropKey {
    bool: Option<bool>,
    i32: Option<i32>,
    f64: Option<f64>,
    str: Option<String>,
    color: Option<String>,
    insets: Option<[f64; 4]>,
    r#enum: Option<String>,
    default: Option<DefaultKey>,
    record: Option<String>,
    native_object: Option<String>,
    option: Option<TypeKey>,
    array: Option<TypeKey>,
}

#[derive(Deserialize)]
#[serde(
    deny_unknown_fields,
    expecting = "an event, {} or { value = <type>, updates_prop = <prop> }"
)]
struct EventKey {
    value: Option<TypeKey>,
    updates_prop: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, expecting = "a command, {} or { value = <type> }")]
struct CommandKey {
    value: Option<TypeKey>,
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "expected a variant, or [] for an array")]
enum DefaultKey {
    Variant(String),
    Empty([(); 0]),
}

/// One file being read: where its errors point, and its comments.
struct Source {
    file: PathBuf,
    document: DocumentMut,
}

impl Source {
    fn read(file: PathBuf) -> Result<(Self, String), Error> {
        let text = std::fs::read_to_string(&file).map_err(|source| Error::CannotReadSpecs {
            path: file.clone(),
            source,
        })?;
        let document =
            text.parse()
                .map_err(|e: toml_edit::TomlError| Error::InvalidSpecSyntax {
                    file: file.clone(),
                    reason: e.to_string().trim_end().to_owned(),
                })?;
        Ok((Self { file, document }, text))
    }

    fn keys<T: for<'de> Deserialize<'de>>(&self, text: &str) -> Result<T, Error> {
        toml_edit::de::from_str(text).map_err(|e| Error::InvalidSpecSyntax {
            file: self.file.clone(),
            reason: e.to_string().trim_end().to_owned(),
        })
    }

    fn error(&self, key: impl Into<String>, reason: impl Into<String>) -> Error {
        Error::InvalidSpecValue {
            file: self.file.clone(),
            key: key.into(),
            reason: reason.into(),
        }
    }

    /// The comment lines right above a key or a `[table]` header.
    fn doc(&self, path: &[&str]) -> String {
        let mut table: &dyn toml_edit::TableLike = self.document.as_table();
        let mut above = None;
        for name in path {
            let Some((key, item)) = table.get_key_value(name) else {
                return String::new();
            };
            above = match item.as_table() {
                Some(header) if !header.is_dotted() => header.decor().prefix(),
                _ => key.leaf_decor().prefix(),
            };
            match item.as_table_like() {
                Some(inner) => table = inner,
                None => break,
            }
        }
        let above = above.and_then(|raw| raw.as_str()).unwrap_or_default();
        let mut lines: Vec<&str> = above
            .trim_end_matches([' ', '\t'])
            .lines()
            .rev()
            .map_while(|line| line.trim().strip_prefix('#'))
            .map(|line| line.strip_prefix(' ').unwrap_or(line))
            .collect();
        lines.reverse();
        lines.join("\n")
    }

    fn names<'a>(
        &self,
        table: &str,
        names: impl IntoIterator<Item = &'a String>,
        taken: &[&str],
    ) -> Result<(), Error> {
        for name in names {
            let key = format!("{table}.{name}");
            if !is_snake(name) {
                return Err(self.error(key, NOT_SNAKE));
            }
            if taken.contains(&name.as_str()) {
                return Err(self.error(key, "the generated code has its own; pick another name"));
            }
        }
        Ok(())
    }
}

const NOT_SNAKE: &str = "names are lower-case words joined by `_`, each starting with a letter (and not self, super or crate)";

impl Model {
    /// Every `.toml` in `specs`.
    pub fn read(specs: &Path) -> Result<Self, Error> {
        let unreadable = |source| Error::CannotReadSpecs {
            path: specs.to_owned(),
            source,
        };
        let mut files = std::fs::read_dir(specs)
            .map_err(unreadable)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<PathBuf>, _>>()
            .map_err(unreadable)?;
        files.retain(|file| file.extension().is_some_and(|e| e == "toml"));
        files.sort();
        if files.is_empty() {
            return Err(Error::NoSpecsInDirectory(specs.to_owned()));
        }

        let mut model = Self::default();
        let mut names = BTreeSet::new();
        let mut kinds = Vec::new();
        // Every file's types before any type is resolved: files use each other's.
        let mut records = Vec::new();
        for file in files {
            let (source, text) = Source::read(file)?;
            let (enums, own, kind) = if source.file.ends_with(SHARED) {
                let shared: SharedFile = source.keys(&text)?;
                (shared.enums, shared.records, None)
            } else {
                let mut kind: KindFile = source.keys(&text)?;
                let enums = std::mem::take(&mut kind.enums);
                let records = std::mem::take(&mut kind.records);
                (enums, records, Some(kind))
            };
            if let Some(kind) = &kind {
                claim_kind(&source, &kind.kind, &mut names)?;
            }
            for (name, variants) in enums {
                claim_type(&source, "enums", &name, &mut names)?;
                source.names(&format!("enums.{name}"), &variants, &[])?;
                let distinct: BTreeSet<&String> = variants.iter().collect();
                if variants.is_empty() || distinct.len() != variants.len() {
                    return Err(source.error(
                        format!("enums.{name}"),
                        "an enum needs at least one variant, each once",
                    ));
                }
                let doc = source.doc(&["enums", &name]);
                model.enums.insert(name, Enum { doc, variants });
            }
            for name in own.keys() {
                claim_type(&source, "records", name, &mut names)?;
                // Its fields follow once every record has a name.
                model.records.insert(
                    name.clone(),
                    Record {
                        doc: source.doc(&["records", name]),
                        fields: Vec::new(),
                        built: false,
                    },
                );
            }
            let source = std::rc::Rc::new(source);
            records.push((source.clone(), own));
            kinds.extend(kind.map(|kind| (source, kind)));
        }
        for (source, own) in &records {
            for (name, fields) in own {
                let table = format!("records.{name}");
                source.names(&table, fields.keys(), &[])?;
                if fields.is_empty() {
                    return Err(source.error(table, "a record needs at least one field"));
                }
                let fields = fields
                    .iter()
                    .map(|(field, given)| {
                        let key = format!("{table}.{field}");
                        let (ty, default) = match given {
                            FieldKey::Type(ty) => (model.named(source, &key, ty)?, None),
                            FieldKey::Prop(prop) => model.prop(source, &key, prop)?,
                        };
                        // Records are written by value on every side; an object handle has no
                        // writer or default there (its row's are empty), so it cannot be one.
                        if holds_object(&ty) {
                            return Err(
                                source.error(&key, "a record field cannot be a native object")
                            );
                        }
                        Ok(Field {
                            name: field.clone(),
                            doc: source.doc(&["records", name, field]),
                            ty,
                            default,
                        })
                    })
                    .collect::<Result<_, Error>>()?;
                model.records[name].fields = fields;
            }
        }
        for (source, own) in &records {
            for name in own.keys() {
                if model.holds(name, name, &mut BTreeSet::new()) {
                    return Err(source.error(
                        format!("records.{name}"),
                        "a record can hold itself only in an array",
                    ));
                }
            }
        }
        for (source, file) in &kinds {
            let kind = model.kind(source, file)?;
            model.kinds.push(kind);
        }
        for ((source, _), kind) in kinds.iter().zip(&model.kinds) {
            model.check_objects(source, kind)?;
        }
        model.mark_built();
        Ok(model)
    }

    fn mark_built(&mut self) {
        let props = self.kinds.iter().flat_map(|kind| &kind.props);
        let commands = self.kinds.iter().flat_map(|kind| &kind.commands);
        let mut given: Vec<Type> = props
            .map(|prop| prop.ty.clone())
            .chain(commands.filter_map(|command| command.value.clone()))
            .collect();
        while let Some(ty) = given.pop() {
            given.extend(ty.inner().cloned());
            if let Type::Record(name) = ty {
                let record = &mut self.records[&name];
                if !std::mem::replace(&mut record.built, true) {
                    given.extend(record.fields.iter().map(|field| field.ty.clone()));
                }
            }
        }
    }

    /// The value of a type with no default given: the first variant, zero, empty.
    pub fn zero(&self, ty: &Type) -> Literal {
        match ty {
            Type::Bool => Literal::Bool(false),
            Type::I32 => Literal::I32(0),
            Type::F64 => Literal::F64(0.),
            Type::Str => Literal::Str(String::new()),
            Type::Color => Literal::Color([0; 4]),
            Type::Insets => Literal::Floats(vec![0.; 4]),
            Type::Enum(name) => Literal::Variant(self.enums[name].variants[0].clone()),
            Type::Icon | Type::Record(_) | Type::Object(_) | Type::Option(_) | Type::Array(_) => {
                Literal::Empty
            }
        }
    }

    fn resolve(&self, source: &Source, key: &str, ty: &TypeKey) -> Result<Type, Error> {
        match ty {
            TypeKey::Name(name) => self.named(source, key, name),
            TypeKey::Of(TypeOf::Option(inner)) => self.option_of(source, key, inner),
            TypeKey::Of(TypeOf::Array(inner)) => {
                Ok(Type::Array(Box::new(self.resolve(source, key, inner)?)))
            }
        }
    }

    /// The type a word names.
    fn named(&self, source: &Source, key: &str, name: &str) -> Result<Type, Error> {
        let scalar = SCALARS
            .iter()
            .find(|(scalar, _)| *scalar == name)
            .map(|(_, ty)| ty.clone());
        scalar
            .or_else(|| {
                let named = self.enums.contains_key(name);
                named.then(|| Type::Enum(name.to_owned()))
            })
            .or_else(|| {
                let named = self.records.contains_key(name);
                named.then(|| Type::Record(name.to_owned()))
            })
            .ok_or_else(|| {
                let scalars = SCALARS.map(|(name, _)| name).join(", ");
                source.error(
                    key,
                    format!("no type `{name}`: {scalars}, or an enum or a record of these specs"),
                )
            })
    }

    fn option_of(&self, source: &Source, key: &str, inner: &TypeKey) -> Result<Type, Error> {
        match self.resolve(source, key, inner)? {
            Type::Option(_) => {
                Err(source.error(key, "Kotlin cannot tell an option of an option apart"))
            }
            inner => Ok(Type::Option(Box::new(inner))),
        }
    }

    /// Whether a record is a part of `name`, arrays (which put their items elsewhere) aside.
    fn holds(&self, record: &str, name: &str, seen: &mut BTreeSet<String>) -> bool {
        seen.insert(record.to_owned())
            && self.records[record].fields.iter().any(|field| {
                let mut ty = &field.ty;
                while let Type::Option(inner) = ty {
                    ty = inner;
                }
                match ty {
                    Type::Record(part) => part == name || self.holds(part, name, seen),
                    _ => false,
                }
            })
    }

    fn kind(&self, source: &Source, file: &KindFile) -> Result<Kind, Error> {
        source.names("props", file.props.keys(), TAKEN_PROPS)?;
        if !file.native_object {
            source.names("props", file.props.keys(), TAKEN_VIEW_PROPS)?;
        }
        source.names("events", file.events.keys(), TAKEN_EVENTS)?;
        source.names("commands", file.commands.keys(), TAKEN_COMMANDS)?;
        if file.props.len() > MAX_PROPS {
            return Err(source.error("props", format!("a kind has at most {MAX_PROPS} props")));
        }
        let props = file
            .props
            .iter()
            .map(|(name, prop)| {
                let (ty, default) = self.prop(source, &format!("props.{name}"), prop)?;
                // A list a kind shows is empty unless `new` takes it.
                let default =
                    default.or_else(|| matches!(ty, Type::Array(_)).then_some(Literal::Empty));
                Ok(Field {
                    name: name.clone(),
                    doc: source.doc(&["props", name]),
                    ty,
                    default,
                })
            })
            .collect::<Result<Vec<Field>, Error>>()?;
        let distinct: BTreeSet<&String> = file.constructor_props.iter().collect();
        if distinct.len() != file.constructor_props.len() {
            return Err(source.error("constructor_props", "names a prop twice"));
        }
        if let Some(name) = file
            .constructor_props
            .iter()
            .find(|n| !file.props.contains_key(*n))
        {
            return Err(source.error("constructor_props", format!("no prop `{name}`")));
        }
        if let Some(prop) = props
            .iter()
            .find(|prop| prop.default.is_none() && !file.constructor_props.contains(&prop.name))
        {
            return Err(source.error(
                format!("props.{}", prop.name),
                "has no default, so `constructor_props` must name it",
            ));
        }
        let value = |key: String, ty: &Option<TypeKey>| {
            ty.as_ref()
                .map(|ty| self.resolve(source, &format!("{key}.value"), ty))
                .transpose()
        };
        let events: Vec<Event> = file
            .events
            .iter()
            .map(|(name, event)| {
                let key = format!("events.{name}");
                let value = value(key.clone(), &event.value)?;
                if let Some(updates_prop) = &event.updates_prop {
                    let prop = props.iter().find(|prop| prop.name == *updates_prop);
                    if prop.map(|prop| &prop.ty) != value.as_ref() || prop.is_none() {
                        return Err(source.error(
                            format!("{key}.updates_prop"),
                            format!("`{updates_prop}` is not a prop of the event value's type"),
                        ));
                    }
                }
                Ok(Event {
                    name: name.clone(),
                    doc: source.doc(&["events", name]),
                    value,
                    updates_prop: event.updates_prop.clone(),
                })
            })
            .collect::<Result<_, Error>>()?;
        let commands: Vec<Event> = file
            .commands
            .iter()
            .map(|(name, command)| {
                Ok(Event {
                    name: name.clone(),
                    doc: source.doc(&["commands", name]),
                    value: value(format!("commands.{name}"), &command.value)?,
                    updates_prop: None,
                })
            })
            .collect::<Result<_, Error>>()?;
        // Swift/Kotlin send an event as `send{Name}Event`: a command so named would
        // declare the same signature twice in the generated file.
        if let Some(command) = commands.iter().find(|command| {
            events
                .iter()
                .any(|event| command.name == format!("send_{}_event", event.name))
        }) {
            return Err(source.error(
                format!("commands.{}", command.name),
                "collides with the `send…Event` an event generates",
            ));
        }
        let kind = Kind {
            name: file.kind.clone(),
            doc: file.doc.clone(),
            shape: shape(source, file)?,
            constructor_props: file.constructor_props.clone(),
            apple: match file.apple {
                AppleKey::Class(class) => class.then_some(SwiftBaseClass::Plain),
                AppleKey::Named(SwiftUi::SwiftUi) => Some(SwiftBaseClass::SwiftUi),
            },
            android: file.android,
            rust_targets: file.rust_targets.clone(),
            props,
            events,
            commands,
        };
        if kind.shape == Shape::Object && kind.apple == Some(SwiftBaseClass::SwiftUi) {
            return Err(source.error("apple", "an object has no view, so it is true or false"));
        }
        Ok(kind)
    }

    fn prop(
        &self,
        source: &Source,
        key: &str,
        prop: &PropKey,
    ) -> Result<(Type, Option<Literal>), Error> {
        let color = |text: &String| {
            color(text)
                .ok_or_else(|| source.error(key, format!("{text:?} is not #rrggbb or #rrggbbaa")))
        };
        // One entry per key a prop can have; the table must hold exactly one.
        let given = [
            prop.bool.map(|v| Ok((Type::Bool, Some(Literal::Bool(v))))),
            prop.i32.map(|v| Ok((Type::I32, Some(Literal::I32(v))))),
            prop.f64.map(|v| Ok((Type::F64, Some(Literal::F64(v))))),
            prop.str
                .as_ref()
                .map(|v| Ok((Type::Str, Some(Literal::Str(v.clone()))))),
            prop.color
                .as_ref()
                .map(|v| Ok((Type::Color, Some(Literal::Color(color(v)?))))),
            prop.insets
                .map(|v| Ok((Type::Insets, Some(Literal::Floats(v.to_vec()))))),
            prop.r#enum.as_ref().map(|name| {
                let ty @ Type::Enum(_) = self.named(source, key, name)? else {
                    return Err(source.error(key, format!("`{name}` is not an enum")));
                };
                match &prop.default {
                    Some(DefaultKey::Variant(default))
                        if !self.enums[name].variants.contains(default) =>
                    {
                        Err(source.error(key, format!("{name} has no `{default}`")))
                    }
                    Some(DefaultKey::Variant(default)) => {
                        Ok((ty, Some(Literal::Variant(default.clone()))))
                    }
                    Some(DefaultKey::Empty(_)) | None => Ok((ty, None)),
                }
            }),
            prop.record
                .as_ref()
                .map(|name| match self.named(source, key, name)? {
                    ty @ (Type::Record(_) | Type::Icon) => Ok((ty, Some(Literal::Empty))),
                    _ => Err(source.error(key, format!("`{name}` is not a record"))),
                }),
            prop.native_object
                .as_ref()
                .map(|name| Ok((Type::Object(name.clone()), None))),
            prop.option
                .as_ref()
                .map(|ty| Ok((self.option_of(source, key, ty)?, Some(Literal::Empty)))),
            prop.array.as_ref().map(|ty| {
                Ok((
                    Type::Array(Box::new(self.resolve(source, key, ty)?)),
                    prop.default.as_ref().map(|_| Literal::Empty),
                ))
            }),
        ];
        let fits = match prop.default {
            None => true,
            Some(DefaultKey::Variant(_)) => prop.r#enum.is_some(),
            Some(DefaultKey::Empty(_)) => prop.array.is_some(),
        };
        // An invalid entry is the error, even beside a valid one: flattening the
        // `Option<Result<_>>`s would silently drop it (and mask a lone bad value
        // behind the generic message below).
        let mut given = given
            .into_iter()
            .flatten()
            .collect::<Result<Vec<_>, Error>>()?;
        if given.len() == 1 && fits {
            Ok(given.remove(0))
        } else {
            Err(source.error(
                key,
                "it is one type and its default, e.g. { bool = false }, { option = \"color\" } or { enum = \"Size\", default = \"regular\" }",
            ))
        }
    }

    /// Every handle's kind is an object of these specs, on every side the kind with the handle is.
    fn check_objects(&self, source: &Source, kind: &Kind) -> Result<(), Error> {
        for prop in &kind.props {
            let Type::Object(name) = &prop.ty else {
                continue;
            };
            let found = self.kinds.iter().any(|object| {
                object.name == *name
                    && object.shape == Shape::Object
                    && (object.apple.is_some() || kind.apple.is_none())
                    && (object.android || !kind.android)
            });
            if !found {
                return Err(source.error(
                    format!("props.{}", prop.name),
                    format!(
                        "no kind `{name}` with `native_object = true` on every side this kind is on (apple, android)"
                    ),
                ));
            }
        }
        Ok(())
    }
}

/// Whether `ty` carries a native-object handle anywhere inside it.
fn holds_object(ty: &Type) -> bool {
    match ty {
        Type::Object(_) => true,
        Type::Option(inner) | Type::Array(inner) => holds_object(inner),
        _ => false,
    }
}

fn shape(source: &Source, file: &KindFile) -> Result<Shape, Error> {
    let view_keys = [
        ("pointer_input", file.pointer_input.is_some()),
        ("drags_kept_by_view", file.drags_kept_by_view.is_some()),
        ("stacking", file.stacking.is_some()),
        ("sized_by_native_view", file.sized_by_native_view.is_some()),
        (
            "pooled_views_made_ahead",
            file.pooled_views_made_ahead.is_some(),
        ),
        ("max_live_views", file.max_live_views.is_some()),
        ("reports_first_frame", file.reports_first_frame.is_some()),
        ("parallax_fallback", file.parallax_fallback.is_some()),
        (
            "android_corner_radius",
            file.android_corner_radius.is_some(),
        ),
    ];
    if file.native_object {
        return match view_keys.iter().find(|(_, given)| *given) {
            Some((key, _)) => Err(source.error(*key, "an object has no view to say this of")),
            None => Ok(Shape::Object),
        };
    }
    let pointer_input = match (file.pointer_input, &file.drags_kept_by_view) {
        (Some(PointerInputKey::PageOnly), None) => PointerInput::PageOnly,
        (Some(PointerInputKey::SharedWithPage), drags) => PointerInput::SharedWithPage {
            drags_kept_by_view: drags.clone().unwrap_or_default(),
        },
        (Some(PointerInputKey::ViewOnly), None) => PointerInput::ViewOnly,
        (Some(PointerInputKey::PageOnly | PointerInputKey::ViewOnly), Some(_)) => {
            return Err(source.error(
                "drags_kept_by_view",
                "goes with pointer_input = \"shared_with_page\"",
            ));
        }
        (None, _) => {
            return Err(source.error(
                "pointer_input",
                "a view needs \"page_only\", \"shared_with_page\" or \"view_only\"",
            ));
        }
    };
    let off_screen_policy = match (file.pooled_views_made_ahead, file.max_live_views) {
        (Some(views_made_ahead), None) => OffScreenPolicy::ReturnToPool { views_made_ahead },
        (None, Some(max_live_views)) => OffScreenPolicy::KeepState { max_live_views },
        (Some(_), Some(_)) | (None, None) => {
            return Err(source.error(
                "pooled_views_made_ahead",
                "a view needs one of `pooled_views_made_ahead` and `max_live_views`",
            ));
        }
    };
    // `inf`/`nan` are valid TOML floats but generate non-compiling Rust identifiers.
    if let Some(radius) = file.android_corner_radius
        && !(radius.is_finite() && radius >= 0.0)
    {
        return Err(source.error("android_corner_radius", "a finite, non-negative radius"));
    }
    Ok(Shape::View(View {
        pointer_input,
        stacking: file.stacking.unwrap_or_default(),
        sized_by_native_view: file.sized_by_native_view.unwrap_or(false),
        off_screen_policy,
        reports_first_frame: file.reports_first_frame.unwrap_or(false),
        parallax_fallback: file.parallax_fallback.unwrap_or(false),
        android_corner_radius: file.android_corner_radius,
    }))
}

/// `#rrggbb` (opaque) or `#rrggbbaa`.
fn color(text: &str) -> Option<[u8; 4]> {
    let digits = text.strip_prefix('#')?;
    let hex = digits.bytes().all(|b| b.is_ascii_hexdigit());
    match digits.len() {
        8 if hex => Some(u32::from_str_radix(digits, 16).ok()?.to_be_bytes()),
        6 if hex => Some((u32::from_str_radix(digits, 16).ok()? << 8 | 0xff).to_be_bytes()),
        _ => None,
    }
}

/// Takes a type's name for the module, where every name is declared once.
fn claim_type(
    source: &Source,
    table: &str,
    name: &str,
    names: &mut BTreeSet<String>,
) -> Result<(), Error> {
    let reason = if !is_type(name) {
        "a type's name is one camel-case word the generated code does not use itself"
    } else if !names.insert(name.to_owned()) {
        "declared twice, or a kind generates this name"
    } else {
        return Ok(());
    };
    Err(source.error(format!("{table}.{name}"), reason))
}

/// Takes every name a kind generates.
fn claim_kind(source: &Source, name: &str, names: &mut BTreeSet<String>) -> Result<(), Error> {
    if !is_snake(name) {
        return Err(source.error("kind", NOT_SNAKE));
    }
    let camel = upper_camel(name);
    for suffix in [
        "",
        "Event",
        "Command",
        "InlayExt",
        "Inlay",
        "InlayBase",
        "InlayFactory",
        "Props",
    ] {
        let name = format!("{camel}{suffix}");
        if !is_type(&name) || !names.insert(name.clone()) {
            return Err(source.error("kind", format!("the name `{name}` is taken")));
        }
    }
    Ok(())
}
