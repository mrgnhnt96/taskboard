# Days card sizes: build spec

Approved by Morgan on 2026-12-14. Design: https://claude.ai/artifact/FPXuizGKhVr3RcWhVhx8gM
(canvas source in `canvas/src/`; the layout model is `canvas/src/4-grid.js`, sizes in `canvas/src/3-data.js`).

The cards look the way they do today. Only arranging changes. There's no `spec.json`, for two reasons:
the design has no blueprint, and the GPUI stack has no tier-1 check. Build from this file and the canvas.

## Grid

- 12 columns, or 6 when the cards area is under 840px wide. The row unit is 2.5rem, with a 16px gap. The
  content is capped at 1600px.
- A card is `{id, x, y, w, h, set}` in grid units. `set` is true once Morgan sizes the card with the corner, ⇧ arrows or a
  Size preset. Choosing Auto clears it.
- The 12-column and 6-column layouts are saved separately. The 6-column one comes from the 12-column one until
  Morgan arranges at 6 columns. In Arrange, "Match wide layout" redoes it from the 12-column layout.

## Sizes per card type (columns × rows at 12 columns)

| Type | Min | Max | Small | Medium | Large | Wide |
|---|---|---|---|---|---|---|
| number | 3×2 | 8×8 | 3×2 | 4×3 | 6×6 | 8×4 |
| line | 3×3 | 12×8 | 3×3 | 4×4 | 6×6 | 8×4 |
| bars | 3×3 | 12×10 | 3×3 | 4×5 | 6×7 | 8×4 |
| list | 3×3 | 12×12 | 3×3 | 4×5 | 6×8 | 8×5 |
| Agent time (week) | 4×4 | 12×6 | 4×4 | 6×5 | 8×6 | 12×4 |
| Timeline | 6×5 | 12×14 | 6×5 | 8×7 | 12×9 | 12×6 |

At 6 columns a width is halved and rounded up, but never drops below 3. An auto card is either 3 or 6 wide there: 6 when its
12-column width is 7 or more. The other built-ins map to these types (see `CARDS` in `canvas/src/3-data.js`).

What a card shows grows with its height, never the other way round. Content never changes a card's size:
- **number**: the value from 2 rows; the change or goal from 3; its list from 4, beside the value once the card is 520px wide.
- **line**: the value and the line; the change and the axis dates from 4 rows.
- **bars, list**: as many rows as fit, then "Show all N". Bar rows spread to fill the card's height, up to 2.5rem a row.
- **Agent time**: the total from 5 rows.
- **Timeline**: as many project lanes as fit, then "Show all N projects".

## Packing (after every change, and for the default layout)

1. Auto cards go back to their natural size: the default size, or for widgets, the size the type's preset gives.
2. Gravity: cards are placed in reading order (top, then left). Each card rises as far as it can, then slides
   left. The card being moved or resized keeps its column.
3. Holes: for each empty cell above the page's end, the next card in reading order that fits there moves up into it,
   and the page falls again.
4. Fill: auto cards widen into empty columns beside them, then stretch into empty rows under them. Both stop at the
   type's max.
5. A set size is never changed. A hole is left only where a set size leaves a gap narrower than the smallest card.

New widgets land in the highest free spot, leftmost first.

## Arranging

- Arrange cards: ⌥⌘A, the Days ⋯ menu, or a card's ⋯ menu. The arrange bar shows the column count, "Match wide layout" (at 6 columns),
  a live status, Reset layout, Cancel (Esc) and Done (⌥⌘A). Card bodies stay at full contrast.
- **Mouse:** drag a card to move it. A slot shows where it lands, and the page reflows live. Dragging the corner resizes it, with a W × H
  tag. Within 48px of the top or bottom edge, the page scrolls up to 20px a frame. Esc during a drag puts the card back.
- **Keyboard:** Tab goes through the cards in reading order. Space picks a card up or drops it, and arrows move the picked-up card.
  ⇧ arrows resize the focused card without picking it up. Plain arrows on a card that isn't picked up say to press Space.
  A sideways move trades places with the one card in the way when both still fit. Otherwise it says there's no room, and it
  never moves the card up or down. Esc with a card picked up puts it back. Esc with nothing picked up leaves Arrange,
  with an Undo toast.
- At a limit, the status says which one, for example "Reviews: today's PRs can't get wider than 8 columns", and the size tag turns red.
- Outside Arrange, a card's ⋯ menu has a Size submenu: Auto (W × H), then the presets that fit at this column count. Presets that don't fit
  are disabled. Custom appears, checked, for a set size that matches no preset. Last is "Resize in Arrange…". A size chosen there
  takes effect at once, with Undo.
- Show all opens a modal sheet over the card. It takes focus on its heading, keeps Tab inside it, closes with Esc, and its scroll
  doesn't chain to the page.

## Notes for T4170

- The app is read-only. Arranging only changes the local `taskboard.days.layout` pref. Move the old `{main, rail}`
  pref over: main cards become 8 wide and rail cards 4 wide, in their order, then run the packing.
- Virtualize the cards area and the Show all list (render the visible rows plus a buffer).
- Packing and filling apply only to auto cards, never to a size Morgan set.
- Loading state: skeleton bodies, no over-goal border, and a placeholder where the time goes.
