# Design

RunApart answers one question before anything opens: **is this the right account?** App, profile name and route are always visible together. Everything else stays quiet.

The values live in `crates/app/src/theme.rs`, the shared controls in `crates/app/src/parts.rs`. A screen in `views/` uses those and does not style a control by itself.

## Colour

| Token | Light | Dark | Use |
|---|---|---|---|
| `canvas` | `#F5F7FB` | `#10151E` | Sidebar, group headings, preview |
| `panel` | `#FFFFFF` | `#181F2B` | Working surface |
| `hover` | `#F0F4FA` | `#202B3C` | Pointer over a row, quiet buttons, notes |
| `selected` | `#E4EDFF` | `#233A5C` | The chosen row or page |
| `ink` | `#162237` | `#F1F5FD` | Names and actions |
| `muted` | `#4B5C74` | `#B3C1D8` | Route, facts, help |
| `accent` / `on_accent` | `#2454CE` / `#FFFFFF` | `#93BAFF` / `#0E203E` | The one main action |
| `focus` | `#1849C6` | `#A3C8FF` | Keyboard outline |
| `control` | `#697B93` | `#879AB8` | Edges needed to see a control |
| `divider` | `#DFE5EE` | `#303D50` | Decoration only |
| `success` `warning` `danger` | `#086346` `#865000` `#AF2437` | `#76E3BB` `#FFC572` `#FFA4B0` | States, always with a word and a symbol |

Tests hold ordinary text at a contrast of 4.5:1 or more, and focus and control edges at 3:1. Colour never carries a meaning alone.

## Type

Figtree, regular and semibold. Noto Sans Arabic for Urdu, Arabic and Persian. Other scripts use the system's fonts.

| Style | Size | Use |
|---|---|---|
| `title()` | 22 semibold | Page title |
| `Heading` | 16 semibold | Section, app group |
| `identity()` | 15 semibold | Profile names |
| `strong()` | 14 semibold | Emphasis in running text |
| `Body`, `Button` | 14 | Text and controls |
| `Small` | 13 | Route, facts |

## Space and shape

Distances are 4, 8, 12, 16, 24 or 32. Page inset 24. Sidebar 208, toolbar 56, rows 56, details 344. Corners: 8 for controls, 10 for rows, 12 for groups, 16 for dialogs.

| Window width | Layout |
|---|---|
| 900 and more | Sidebar with words, details beside the list |
| Below 900 | Sidebar as icons, details take the page |
| List below 620 | The state moves under the route |
| List below 500 | Short route, short button |

These are points after text scaling, so large text on a big window behaves like a small window.

## Behaviour

- Choosing a row only selects it. Opening takes its button or Enter.
- The button says what will happen: Open, Set up, Focus, Review update, View limitation. `row.rs` decides this and is tested without a window.
- One accent button per area. The row gives it up while details show the same action.
- A problem stays next to what caused it, with a way forward. Only finished, harmless things use the short message at the bottom.
- Escape closes the nearest temporary thing, and the keyboard returns to the row it came from.
- Movement takes 0.14 seconds and only shows a change. "Reduce motion" removes it.
- Repeated buttons carry the profile in their spoken name: "Open Claude, Client".
- App icons come from the app on this computer. Without one, a plain first letter is shown. No logos are included.

## Checking a change

```bash
RUNAPART_PICTURES=/tmp/pictures cargo test -p runapart --test screens
```

This plays through every screen and saves a picture of each at 720 × 540, 1120 × 740 and 1440 × 900, in both themes and with large text. Look at the pictures, then at the running app.
