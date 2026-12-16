# Form and FormRow: labelled rows that fit their width

[layout/form.rs](../crates/widgets/src/layout/form.rs) in parallax-widgets: labelled rows that
lay themselves out for the width the form is given. App code never branches on width.

```rust
Form::new("sign-up")
    .row(FormRow::field("Email", generic::TextField::new("email", self.email.clone()).on_change(…))
        .required(true)
        .help("We send the confirmation here.")
        .error(self.email_error()))
    .row(FormRow::new("", generic::Checkbox::new("terms", self.terms).label("I accept the terms")))
    .footer(generic::Button::new("create", "Create account"))
```

`FormRow::field` takes a `FormControl`: the generic text field (and `ElasticField`). It carries the row's label,
message and state on its own node (`FormControl::form_link` gets a `FormLink`), turns red with the row's error
(`.invalid(bool)`: the look without a message of its own) and drops its empty helper room (`.reserve_helper(false)`;
the row draws the message). `FormRow::new` takes any element: the other [generic builders](widgets-generic.md) or
the app's own; a group node around it carries the link. An app control implements `FormControl` with
`FormLink::apply` on its focusable node.

## Layout

The form is a [`SizeClassLayout`](widgets-adaptive.md): it reads its own width, not the window's, so a form in a
pane collapses with the pane.

| Form's size class | Labels | Help, error, footer |
|---|---|---|
| Compact (under 600) | above the control, `part_gap` apart | under the control, full width |
| Medium, Expanded | in a shared column beside the controls, `column_gap` from them | under the control, in the control column |

- **Label column:** the widest label (and its `*`), measured in the font it is drawn in, at most `label_max_share`
  of the form, on whole device pixels. A longer label wraps. A row with an empty label keeps the indent.
- **Baseline:** a label beside its control is cap-trimmed (`Text::cap_trimmed`) and sits on the shared first
  baseline of the control's first row (`control_row`, T = 44; `capsize::first_baseline`, see
  [widgets-fluid.md](widgets-fluid.md)), so it lines up with a field's value, a select's value, a button's label and a
  check box's label. A control with a different first row takes
  `Form::tokens` with its own `control_row`. GPUI's `items_baseline` is not used: GPUI's text leaves report no
  baseline to Taffy, so it aligns bottoms.
- **Collapse rule:** gpui-component's `Form` (Apache-2.0) has the two layouts as a caller choice; SwiftUI's
  `LabeledContent` "automatically adapts to its container" and `ColumnsFormStyle` puts labels in a column beside the
  values ([Apple docs](https://developer.apple.com/documentation/swiftui/labeledcontent)). Change the collapse in
  `placement`, one match.

## Tokens (`theme.layout.form`, `FormTokens`; `Form::tokens` wins)

| Field | Default | Why |
|---|---|---|
| `row_gap` | `Space::Group` | a row is a group (label, control, help): one step above its parts |
| `column_gap` | `Space::Group` | a gutter as wide as the row gap, so the rows read as one grid |
| `part_gap` | `Space::Tight` | label → control above it, control → help line: parts of one item |
| `footer_gap` | `Space::Section` | the actions are their own group, a step above `row_gap` |
| `label_max_share` | 1/φ² (0.382) | the controls keep the larger golden part |
| `control_row` | T = 44 | the generic controls' height |
| `label_align` | `Start` | gpui-component, React Spectrum; `End` is SwiftUI's `.columns` (macOS) |

## Help, error, required

React Spectrum's rule (`HelpText.tsx`): while `error` is `Some`, it shows in place of the help line, in the
`danger` colour. `required(true)` adds a `*` after the label, kept out of the accessible name
(`includeNecessityIndicatorInAccessibilityName` false).

## Accessibility

React Aria's `useField`: the form is a `Role::Form` landmark; each row's visible label and shown line are `Label`
nodes with `accessibility_id`s `<form id>-label-<row>` / `<form id>-help-<row>` (give each form in a window its own
id). The control (or the group around a `FormRow::new` control) is `aria_labelled_by` the label and
`aria_described_by` the line (patch 0109; `aria-labelledby` / `aria-describedby` on the web), with `aria_invalid`
and `aria_required` (patch 0108). The line's text also goes on as `aria_description`: AccessKit 0.24's desktop and
mobile adapters name a node from `labelled_by` but read no described-by relation.

See it: `cargo run -p widgets -- --page form` ([form.rs](../examples/widgets/src/form.rs)), then resize the window
across 600 px. Ledgers: [gpui-kit](../third_party/gpui-kit/PORTED.md), [react-aria](../third_party/react-aria/PORTED.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
