// Ported from longbridge/gpui-kit crates/component/src/input/mod.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: `gpui::` is `parallax::gpui::`, theme reads through `ui_glue` and `kit_glue` (docs/code-editor.md); tests stay beside the code, unbuilt.
pub(crate) mod clear_button;
mod content_type;
mod gutter_style;
mod input;
mod token;
pub use crate::input::{
    ActivateToken, InlineToken, InlineTokenClickEvent, InlineTokenContext, InlineTokenError,
    InlineTokenHoverEvent, InlineTokenSpan, InputContent,
};
pub use token::InputToken;
pub mod language_config;
pub(crate) mod overlay;
pub(crate) mod popovers;
mod search;
mod syntax_context;

pub(crate) use clear_button::*;
pub use content_type::*;
#[cfg(not(grammars))]
pub struct Tree;
pub use crate::input::CursorBlink;
/// The shared editing engine. Internal to the framework: components reach it
/// through the concrete state of their control, never across the public API.
pub(crate) use crate::input::InputBaseState;
pub use crate::input::{
    Backspace, BufferPoint, CodeActionItem, CodeActionProvider, CompletionHighlighter,
    CompletionMenuOptions, CompletionProvider, Copy, Cut, DefinitionProvider, Delete,
    DeleteToBeginningOfLine, DeleteToEndOfLine, DeleteToNextWordEnd, DeleteToPreviousWordStart,
    DisplayMap, DisplayPoint, DocumentColorProvider, DocumentRangeSemanticTokensProvider,
    EditorState, Enter, Escape, FoldRange, GoToDefinition, GutterColumn, GutterDecoration,
    GutterDecorationCollection, HighlightStyleResolver, HoverPopoverState, HoverProvider, Indent,
    IndentInline, InlayHintProvider, InputEdit, InputEditsEvent, InputEvent, InputHighlighter,
    InputHighlighterFactory, InputHit, InputHitArea, InputState, LineDecoration,
    LineDecorationCollection, LineDecorationProvider, Lsp, MaskPattern, MoveDown, MoveEnd,
    MoveHome, MoveLeft, MovePageDown, MovePageUp, MoveRight, MoveToEnd, MoveToEndOfLine,
    MoveToNextWord, MoveToPreviousWord, MoveToStart, MoveToStartOfLine, MoveUp, Outdent,
    OutdentInline, OverviewRulerDecoration, OverviewRulerDecorationCollection, OverviewRulerLane,
    Paste, Point, PrepaintCaretGeometry, RangeDecoration, RangeDecorationCollection,
    RangeDecorationStyle, Redo, Replace, Rope, RopeExt, RopeLines, Search, SelectAll, SelectToEnd,
    SelectToEndOfLine, SelectToNextWordEnd, SelectToPreviousWordStart, SelectToStart,
    SelectToStartOfLine, Selection, ShowCharacterPalette, ShowCompletions, ShowDocumentHandler,
    ShowHover, Spacer, SpacerProvider, TabSize, TextDecoration, TextDecorationCollection,
    TextareaState, ToggleCodeActions, Undo, WrappingIndent, highlight_characters,
    highlight_contains, highlight_prefix,
};
pub use crate::input::{CorrectSpelling, LearnSpelling, Misspelling, SpellChecker};
pub use crate::input::{EditorMode, InputMode, InputModeKind, TextareaMode};
pub use gutter_style::GutterStyle;
#[doc(hidden)]
mod editor;
mod state;
mod textarea;
pub use crate::input::{
    AutoClosingPair, BracketPair, IndentationRules, LanguageProvider, SyntaxContext,
    SyntaxContextProvider, set_language_config, set_language_provider,
};
pub use crate::{NumberStep, StepAction};
pub use editor::Editor;
pub use input::*;
pub use lsp_types::Position;
pub use search::{ReplaceAll, ReplaceNext};
pub use state::AnyInputState;
pub use textarea::Textarea;

pub(crate) fn init(cx: &mut parallax::gpui::App) {
    language_config::init(cx);
}
