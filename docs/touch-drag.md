# Touch drags: claimed at down, or won past the slop

How an element takes a finger drag from GPUI's touch recognizer (`TouchGestureRecognizer` in `gestures.rs`).
[Patch 0044](../patches/0044-touch-drag-offer.patch) adds the second way, ported from Flutter's
`tap_and_drag.dart` @ 3.50.1 (ledger: [PORTED.md](../third_party/flutter/PORTED.md)). The recognizer's tests and
trace format: [gesture-recognizers.md](gesture-recognizers.md).

## The two ways

At touch down the window offers the drag: listeners get a `Started` `TouchDragEvent` with `start: TouchDragStart::Down`.

| The listener calls | Flutter's arena | The touch then |
|---|---|---|
| nothing | no drag recognizer | stays a tap, long press or pan |
| `window.prevent_default()` | a drag recognizer alone in its arena: wins at the down | is the drag's at once (a selection handle) |
| `window.compete_for_touch_drag(kind)` | a tap-and-drag recognizer competing with the tap, long press and pan | stays a tap or long press to be; the drag wins once the touch passes `kind`'s slop |

A competing drag that wins gets a second `Started` event, `start: TouchDragStart::PastSlop(kind)`, at the touch's
position (`start_position` is still where it went down), then `Moved` events and `Ended` or `Cancelled`. Every
listener hears them: one that competed with another kind lost, and ignores them. A touch that ends as a tap, a
claimed long press, the pan or a held scroll sends no more. A claim beats any competitor. Several elements compete
per axis, the innermost per kind: [touch-drag-axis.md](touch-drag-axis.md).

## When the drag wins

On every move of a pending touch the competing drags run first (Flutter routes the deeper recognizer first, so on a
move both accept, the drag wins), then the pan. Each adds Flutter's `_globalDistanceMoved` per move and accepts
when it passes the slop (`gpui::slops` from the window's `GestureTuning::touch_slop`):

| `TouchDragKind` | Flutter recognizer | Travel counted | Wins past |
|---|---|---|---|
| `Horizontal` | `TapAndHorizontalDragGestureRecognizer` | the signed horizontal travel | the hit slop (18 px for a finger) |
| `Vertical` | `VerticalDragGestureRecognizer` ([patch 0138](../patches/0138-touch-drag-vertical-pan-slop.patch)) | the signed vertical travel | the hit slop |
| `Pan` | `TapAndPanGestureRecognizer` | the path length | the pan slop (36 px) |

GPUI's pan stands in for the drag recognizers of the scroll containers under the touch
([patch 0045](../patches/0045-pan-follows-scroll-axes.patch)): each scrolling div reports
its axes while the touch's `Started` is dispatched (`Window::scroll_container_under_touch`), and the pan accepts by them:

| Containers under the touch | Flutter recognizer | The pan takes the touch once | Locked to |
|---|---|---|---|
| only vertical ones | `VerticalDragGestureRecognizer` | the travel along y passes `touch_slop` | y |
| only horizontal ones | `HorizontalDragGestureRecognizer` | the travel along x passes `touch_slop` | x |
| none, a two-axis one, or both kinds | `PanGestureRecognizer`'s place | the travel in any direction passes the pan slop while a drag competes, else `touch_slop` (0138) | the dominant axis |

The last row is Flutter's arena: a `PanGestureRecognizer` beats a competing drag only past kPanSlop, and wins at the
touch slop only alone, once the tap and long press have left. So in a vertical list a horizontal drag wins sideways
moves, a `Vertical` drag (a vertical slider) wins vertical ones as the deeper drag, and a `Pan` drag (a desktop
field) wins a mostly horizontal one past 36 px; outside a one-axis container a `Pan` drag wins any move past 36 px.
`list()` reports y, its one axis, the same way. To add a kind: one arm in each of `TouchDragKind`'s two methods and in
the arena's `moved_by`, and a place in every `win_order` row.
A touch the pan has not taken yet is no tap or long press once it strays past `touch_slop` from where it went down
(`PressSlop`, Flutter's `preAcceptSlopTolerance`): a sideways swipe in a vertical list never clicks its row.

## Who uses it

The behaviour table's `SelectionRules::drag_recognizer` is a `TouchDragKind` ([behaviour.md](behaviour.md)); parallax-ext's
`TextSelection::touch_drag_kind` returns it, and parallax-widgets' [text field](../crates/widgets/src/text_field/element.rs) competes
with it for every touch on the field that isn't on a handle or the toolbar, then feeds the won drag to the selection
engine as a touch press at the start and its moves ([text-selection.md](text-selection.md)).
The elastic widgets compete on their axis (slider, switch, toast swipe, carousel and swipe actions `Horizontal`; scroll
view and pull to refresh `Vertical`; time dial and colour picker `Pan`) and feed the won drag to their models as the
mouse's press, moves and release through one public listener, `parallax::widgets::on_touch_pointer`
([toggle_control.rs](../crates/widgets/src/toggle_control.rs)), as the site's glass stage does; a container or
picker model names its kind in `TOUCH_DRAG` (containers: [touch-drag-axis.md](touch-drag-axis.md)).

## Tests

`gestures::recognizer_tests::flutter_recognizer_tests_pass`: 6 rows from `tap_and_drag_test.dart` (their
`VerticalDragGestureRecognizer` as a vertical container), 2 rows for monodrag.dart's one-axis acceptance, 4 arena rows (0138: the pan slop against a competing drag, the vertical drag), 3 press-slop rows and 5 GPUI rows
(a text field's pair: a claimed long press plus a competing drag, one in a vertical list); `pan_axes_join_…` tables
how containers combine. Run `scripts/patch-test.sh recognizer`.
hello's `touch_selects_by_the_android_row` drives the field with touches through GPUI's test platform; parallax-widgets' `a_slow_touch_drag_moves_a_vertical_thumb` the vertical slider.

## Not ported

A drag after a double tap (Flutter's consecutive tap count on the drag), `eagerVictoryOnDrag: false`, winning by
default when no pan competes, and drag-update throttling.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
