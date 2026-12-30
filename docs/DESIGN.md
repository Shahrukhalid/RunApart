# Design

One screen, one job: choose how many, and open separate copies. Everything else stays quiet.

The values live in `crates/app/src/theme.rs`, the shared controls in `crates/app/src/parts.rs`. A screen in `views/` uses those and does not style a control by itself.

## Colour

| Token | Light | Dark | Use |
|---|---|---|---|
| `canvas` | `#F5F7FB` | `#10151E` | App headings |
| `panel` | `#FFFFFF` | `#181F2B` | Working surface |
| `hover` | `#F0F4FA` | `#202B3C` | Pointer over a row, quiet buttons, notes |
| `selected` | `#E4EDFF` | `#233A5C` | A pressed control, the button of a row |
| `ink` | `#162237` | `#F1F5FD` | Names and actions |
| `muted` | `#4B5C74` | `#B3C1D8` | States, facts, help |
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
| `title()` | 22 semibold | Name of the page |
| `Heading` | 16 semibold | Section, app |
| `identity()` | 15 semibold | Names of copies |
| `strong()` | 14 semibold | Emphasis in running text |
| `Body`, `Button` | 14 | Text and controls |
| `Small` | 13 | States, facts |

## Space and shape

Distances are 4, 8, 12, 16 or 24. Rows and toolbar 56. The column is at most 760 wide and stays in the middle; at the sides there are at least 20. Corners: 8 for controls, 10 for rows, 12 for groups, 16 for dialogs. The smallest window is 480 × 400.

## Behaviour

- Each app has its own number box, for typing or for − and +, and one button that says what it will do: "Open 3 new copies". No form and no question; the name is chosen automatically and can be changed later.
- The number goes back to 1 after each use, so a later click does not make many by surprise. A double click makes one.
- The first row under every app is the normal app, so nobody mistakes a copy for it.
- Each row has one main button: Open, or Show when it is open. It is softer than the one filled button, "Open everything", which appears when copies of several apps are closed.
- New copies open one after another, each when the one before it is signed in. The advice stays under that copy until the person says "I am signed in" or "Wrong account".
- A row says one thing besides its state: what matters most. If all is well there is only a small check mark. It means "seen in its own folder, account confirmed by you", never "account verified".
- Not knowing is shown as "Checking" or "Not sure", never as "Not open". Remove and Put away are off then.
- Copies whose app is missing stay in a group of their own at the end, with everything but Open.
- Search and filters appear above six copies. Before that they would only be in the way.
- What cannot be undone is a separate question that names the copy, its app and its size. Its button is red and works only after a switch.
- A problem stays under the copy that caused it, with a way forward. Only finished, harmless things use the short message at the bottom.
- However often a button is pressed, one copy opens.
- Escape closes what is in front. Every control can be reached with Tab.
- Movement takes 0.14 seconds and only shows a change. "Reduce motion" removes it.
- Repeated buttons carry app and name when spoken: "Open Claude, Work".
- App icons come from the app on this computer. Without one, a plain first letter is shown. No logos are included.

## Checking a change

```bash
RUNAPART_PICTURES=/tmp/pictures cargo test -p runapart --test screens
```

This plays through every screen and saves a picture of each in three sizes and both themes, and one with large text and one with Urdu names. Look at the pictures, then at the running app.
