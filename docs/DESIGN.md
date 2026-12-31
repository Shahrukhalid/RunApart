# Design

The window is a tool, and the apps are what it is about. So it has no colour of its own: ink on paper, thin lines, small type. The official icons of the apps, and the marks people choose for their profiles, are the only colour.

The values live in `crates/app/src/theme.rs`, what things are made of in `glass.rs`, and the shared controls in `parts.rs`. A screen in `views/` uses those and does not style a control by itself.

RunApart looks and works the same on macOS and on Windows, from the same code. Only what belongs to the system differs: where the menus are, the buttons of the window, and ⌘ or Ctrl.

## What keeps it calm

- Hierarchy comes from weight and tone, hardly from size. The name of a page has 15 points, everything else 11 to 13
- A card has a thin line and no shadow. Only menus and dialogs float, so only they have one
- One dark button per view. On a card the step becomes dark only when a number was chosen
- The bar at the side is quieter than the page. Only the line for where one is has full ink
- Movement only answers the person: a line gets stronger, a sheet comes up. At rest nothing moves and nothing is drawn

## Cards

A card for each app: icon, name, how many copies, the marks of the copies, the number of new ones, and the step. Copies stand behind the card as sheets of a stack, up to three. A number above one lets dark sheets rise: the copies that the step will make.

The home screen has every app that copies can be made of: those on this computer, services on the web, and those to get. What is open stands above them in one line: a click shows it, its X closes it.

A card for each profile: its mark, with the icon of the app in its corner, name, state, and Open or Show. Marks of profiles are round, icons of apps are square.

## Glass

Only the bar at the side, and only on a Mac. The system draws it.

| System | Ground of the bar |
|---|---|
| macOS 26 | Liquid Glass |
| macOS 12 to 15 | The window material of the system |
| Windows, and a Mac with less transparency | A plain colour, close to what the glass looks like |

"Less transparency" is a switch in Settings on a Mac, and the wish of the system counts too. Acrylic on Windows was taken out again: it made the bar darker than on a Mac, and Windows takes it away while another window is in front. On Windows 11 the title bar has the same colour, so title, menus and bar are one surface.

## Colour

| Token | Light | Dark | Use |
|---|---|---|---|
| `base` | `#F6F6F5` | `#141413` | The bar, where there is no glass |
| `page` `card` | `#FCFCFB` `#FFFFFF` | `#181817` `#1F1F1E` | Each one step lighter |
| `well` | `#F3F3F1` | `#292927` | Number boxes and quiet buttons on a card |
| `rim` | `#E6E5E2` | `#31302E` | Lines around cards and fields |
| `ink` `muted` | `#1D1C1A` `#5E5C57` | `#EEEDEA` `#AAA8A2` | Names and actions, everything else |
| `accent` / `on_accent` | `#23221F` / `#FFFFFF` | `#EEEDEA` / `#1A1918` | The one main action |
| `focus` | `#0A5CFF` | `#7FB0FF` | Where the keyboard is, and nothing else |
| `success` `warning` `danger` | `#0A7040` `#8A4B00` `#B3192F` | `#43D695` `#F5BF62` `#FF8F98` | States, always with a word |

Tests hold ordinary text at a contrast of 4.5:1 or more on every ground, also on the glass over the brightest and the darkest wallpaper, and focus and control edges at 3:1. Colour never carries a meaning alone.

Themes: System follows the computer and is the default. The small button at the top right, beside Settings, shows what is chosen.

## Type

RunApart is in English. **Geist** in two weights, 400 and 520. A small second font has only the symbols that are used. A profile's name can be in any script; what is not in these fonts comes from the system.

| Style | Size | Use |
|---|---|---|
| `title()` | 15 | Name of the page |
| `section()` | 13.5 | Dialogs |
| `Heading`, `strong()`, `identity()` | 12.5, heavier | Groups, main buttons, names of profiles |
| `Body`, `Button` | 12.5, 12 | Text and controls |
| `Small` | 11 | States, facts |

The files in `crates/app/assets/fonts` are fixed cuts of the variable font with Latin letters only. All digits have equal width, so counts line up. The height of a line is set so that capitals are in its middle. Geist is under the Open Font License, whose text lies beside it. The text size can be set from 80 to 200 percent.

## Space and shape

Distances are 4, 8, 12, 14, 20 or 28. The bar is 184 wide, a line in it 26 high, a button 24 to 26, a card for an app 100, one for a profile 88. Buttons have corners of 6, cards of 10, dialogs of 12. Buttons are at least 24 high; only the two arrows of a number box are smaller, and the arrow keys and typing do the same. In a narrow window the bar shows only symbols. The smallest window is 420 × 360.

## Icon

Three windows of apps, one behind the other, with nothing around them: `packaging/icon.svg`. `packaging/icon.png` is the same at 1024 dots, and `cargo run -p runapart --example icons` makes the icon files from it.

## Behaviour

- **New profile** asks two things: which app, and how many. The name is chosen automatically and can be changed later. The same number box is on the card of each app, and above its profiles.
- The number goes back to 1 after each use, so a later click does not make many by surprise. A double click makes one.
- Each card has one button: Open, or Show when it is open. Beside it stands an X to close it, or a bin to remove it. Everything else is behind the three dots, and in the menu Profile at the top.
- New copies open one after another, each when the one before it is signed in. The advice stays under that copy until the person says "I am signed in" or "Wrong account".
- Every notice has an X in its corner. It takes the notice away, not the reason: the card still says it.
- A card says one thing besides its state: what matters most. Nothing ever says "account verified".
- Not knowing is shown as "Checking" or "Not sure", never as "Closed". Remove and Put away are off then.
- An app can be dragged onto the window. That only chooses it; nothing is copied or changed.
- What cannot be undone is a separate question that names the copy, its app and its size. Its button is red and works only after a switch.
- A problem stays under the copy that caused it, with a way forward. Only finished, harmless things use the short message at the bottom.
- However often a button is pressed, one copy opens.
- **RunApart is not needed once a copy is open.** Closing the window ends it. What was asked for a moment before still starts; if that fails, the window comes back and says why.
- Escape closes what is in front. Every control can be reached with Tab, and focus returns to where it was.
- Movement takes 0.14 seconds and only shows a change. "Reduce motion" removes it. At rest nothing is drawn.
- Repeated buttons carry app and name when spoken: "Open Claude, Work".
- App icons come from the app on this computer. For services, and for apps that are not here, the icon comes from their maker, and until it is there the first letters are shown. This repository has no logos.

## Checking a change

```bash
RUNAPART_PICTURES=/tmp/pictures cargo test -p runapart --test screens
```

This plays through every screen and saves a picture of each, in several sizes and both themes, over a made-up desktop. `RUNAPART_ICONS` can name a folder with the official icons, one file for each app such as `cursor`, for pictures as they are on a real computer. Look at the pictures, then at the running app: only the system can show its own glass.
