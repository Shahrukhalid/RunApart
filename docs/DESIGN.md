# Design

One window of glass: a rail, the apps, the profiles. Pick an app, open a profile. Everything else stays quiet.

The values live in `crates/app/src/theme.rs`, the glass in `glass.rs` and the shared controls in `parts.rs`. A screen in `views/` uses those and does not style a control by itself.

## Glass

The blur comes from the system, which draws it itself. RunApart paints thin veils on top, a bright upper edge and a trace of light.

| System | Ground of the window |
|---|---|
| macOS 26 | Liquid Glass |
| macOS 12 to 15 | The window material of the system |
| Windows 11, 22H2 or later | Acrylic |
| Windows 10, and everywhere with less transparency | A plain colour |

"Less transparency" is a switch in Settings, and the wish of the system counts too. No picture of a wallpaper is built in. Menus and dialogs lie over words, so they let hardly anything through.

## Colour

Glass colours are veils: a colour and how much it covers.

| Token | Light | Dark | Use |
|---|---|---|---|
| `base` | `#D9DFE9` | `#20222E` | Under everything where there is no glass |
| `window` | `#F4F7FC` 30 % | `#12131F` 45 % | Keeps words readable on any wallpaper |
| `rail` `panel` | white 26, 30 % | `#06070F` 30 %, white 5 % | The rail, the panels |
| `button` `selected` | white 62, 70 % | white 11, 17 % | Pills, fields, the chosen line |
| `ink` | `#10131F` | `#FFFFFF` | Names and actions |
| `muted` | `#3C4357` | `#E8EAF4` | Apps, states, help |
| `accent` / `on_accent` | `#0A5CFF` / `#FFFFFF` | `#FFFFFF` / `#0D0F18` | The one main action |
| `success` `warning` `danger` | `#046B3A` `#6D3B00` `#921028` | `#58E6AE` `#FFE9BC` `#FFE2E5` | States, always with a word |

The veil over the window is as thin as reading allows. The glass was measured on macOS over a black and a white wallpaper, and tests lay the veils over these extremes and hold ordinary text at a contrast of 4.5:1 or more, focus and control edges at 3:1. Colour never carries a meaning alone.

Themes: System follows the computer and is the default. The small button at the top right, beside Settings, shows what is chosen and has System, Light and Dark in its menu. Settings has the same choice.

## Type

RunApart is in English. Two typefaces, each with one job:

- **Anybody**, bold and as wide as it goes, for the few words that name a place: RunApart, Apps, Profiles, the title of a dialog. Its letters stand apart, like the copies do. Never for sentences, buttons, or names people type
- **Familjen Grotesk** for everything that is read or pressed. Its digits have equal width, so counts line up

A small third font has only the symbols that are used. A profile's name can be in any script; what is not in these fonts comes from the system.

| Style | Size | Use |
|---|---|---|
| `title()` | 17 Anybody | Name of the page |
| `section()` | 13.5 Anybody | Apps, Profiles, dialogs |
| `Heading` | 13 Anybody | Groups inside a page |
| `identity()` | 13.5 strong | Names of profiles |
| `strong()` | 13 strong | Main buttons, emphasis |
| `Body`, `Button` | 13.5, 13 | Text and controls |
| `Small` | 12 | States, facts |

The files in `crates/app/assets/fonts` are fixed cuts of the variable fonts, with Latin letters only: Familjen Grotesk at weight 430 (`Text`) and 640 (`Strong`), Anybody at weight 700 and width 125 (`Display`). The height of a line is set so that capitals are in its middle; words then sit in the middle of buttons without further care. Both are under the Open Font License, whose text lies beside them.

## Space and shape

Distances are 4, 8, 12, 14, 20 or 28. Between the edge of the window and the panels there are 8. The rail is 50 wide, the apps 206, a profile 48 high, a button 28 to 30. Buttons and fields are pills, panels have corners of 14, what lies in them 9. Nothing that is pressed is smaller than 24. In a narrower window the apps show only their icons, and below that they move into the menu above the list. The smallest window is 420 × 360.

## Behaviour

- **New profile** asks two things: which app, and how many. The name is chosen automatically and can be changed later. With one app chosen, the same number box is above its profiles.
- The number goes back to 1 after each use, so a later click does not make many by surprise. A double click makes one.
- Each row has one main button: Open, or Show when it is open. Everything else is behind the three dots.
- New copies open one after another, each when the one before it is signed in. The advice stays under that copy until the person says "I am signed in" or "Wrong account".
- A row says one thing besides its state: what matters most. Nothing ever says "account verified".
- Not knowing is shown as "Checking" or "Not sure", never as "Closed". Remove and Put away are off then.
- An app can be dragged onto the window. That only chooses it; nothing is copied or changed.
- What cannot be undone is a separate question that names the copy, its app and its size. Its button is red and works only after a switch.
- A problem stays under the copy that caused it, with a way forward. Only finished, harmless things use the short message at the bottom.
- However often a button is pressed, one copy opens.
- **RunApart is not needed once a copy is open.** Closing the window ends it. What was asked for a moment before still starts; if that fails, the window comes back and says why.
- Escape closes what is in front. Every control can be reached with Tab, and focus returns to where it was.
- Movement takes 0.14 seconds and only shows a change. "Reduce motion" removes it. At rest nothing is drawn.
- Repeated buttons carry app and name when spoken: "Open Claude, Work".
- App icons come from the app on this computer. Without one, a plain first letter is shown. No logos are included.

## Checking a change

```bash
RUNAPART_PICTURES=/tmp/pictures cargo test -p runapart --test screens
```

This plays through every screen and saves a picture of each, in several sizes and both themes, over a made-up desktop. Look at the pictures, then at the running app: only the system can show its own glass.
