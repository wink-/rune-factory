# Rune desktop design system

Use the [design module](rune-extras/src/design.rs) independently of the showcase. The five [Workbench apps](apps/README.md) share it. A current Factory CLI prints the source with `rf extras design`. Run `rf extras design --json` for its revision, API name and consumers.

## From state to window

Store one `Appearance` per window. Derive the design from that value, a product accent and the current size. This keeps theme and density changes independent of the app model, selections, drafts and scroll state. Existing apps can adopt just the Kit palette and type roles.

```rust
use rune::{Cx, El};
use rune_extras::{Bind, design::{Accent, Appearance, Design, Tone}};

#[derive(Default)]
struct State { look: Appearance }

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let d = Design::new(s.look, Accent::Ocean, cx.window_size());
    let look = Bind::new(|s: &State| &s.look, |s| &mut s.look);
    let content = d.stack().child(d.metric("Open requests", "24", Tone::Main));
    d.frame(look, "Requests", "Local inbox", content)
}
```

The shared [Workbench helpers](apps/src/lib.rs) add a binding macro, buttons, labeled fields, app dimensions and Runtime test utilities. The generic components remain usable without that package.

## Keyboard access

For a configurable window, supply `actions.button(s, &d.kit)` as the extra control in `frame_with`, then wrap the frame with `actions.wrap`. See [the shared window helper](apps/src/lib.rs). The standard frame stays usable on its own. Keep **Keys** reachable even at minimum width. A complete command label belongs in settings and the palette. For compact buttons, use `keys.hint(id, title)` for help text and preserve the accessible name. Derive all shortcut text from the live profile.

Check the [recording and command screens](SHORTCUTS.md) at the host's minimum width. Scroll the list independently of search, status and Done. Preserve focus on exit and keep local editor shortcuts available. A conflict needs a readable explanation alongside the recording control.

## Type and spacing

| Text role | Logical points | Weight | Use |
| --- | ---: | ---: | --- |
| Title | 22 | 680 | Window heading |
| Metric | 26 | 650 | Summary value |
| Heading | 16 | 640 | Card or narrow title |
| Body | 14 | 490 | Reading text |
| Caption | 12 | 490 | Supporting information |
| Label | 12 | 640 | Category or status |

| Density | Grid row | Stack gap | Card inset | Outer inset |
| --- | ---: | ---: | ---: | ---: |
| Comfortable | 40 | 12 | 16 | 24 |
| Compact | 34 | 8 | 12 | 16 |

The outer inset becomes 12 below 600 points. The frame has a 52-point header. At widths below 800 it drops the subtitle, keeps the theme and density controls, and uses smaller headings. The app decides which secondary surfaces to collapse. Keep toolbars usable before giving extra width to data. The workbench supports 480 × 600 and up, with 1120 × 760 as its initial size.

## Color, focus and navigation

- Ocean, Pine, Ochre, Iris and Rose set accent ink and focus colors in both themes. Use Main and Secondary for content. Good, Warning and Error include a textual status so the meaning survives without color. Use the Kit derived from the same design for controls.
- Token tests check a contrast ratio of at least 4.5 for foregrounds on page, base and deep backgrounds and for the actual Submit button skin. The focus token must reach 3 against each surface. These checks cover the defined tokens. Inspect composed controls, overlays, disabled states and interaction feedback separately.
- Keep the app heading and global settings in the frame. Put local actions above their data. Use a side tree or schema browser when it adds context. Keep direct folder navigation, Up, query editing and recovery available when the sidebar collapses. Make task lanes vertical on narrow screens.
- Use stable keys on changing rows and separate keys for editor and board views. Keep keyboard shortcuts scoped to the relevant pane. Return focus to the TextInput key after recovery, then send text in a test without a click. Check focus order, Space and Enter independently.

## Verification

The five apps run bounds checks before and after toggling theme and density at 480, 799, 800 and 1120 points. The [scene gate](../scripts/check-apps.ps1) verifies names, accessibility roles, required actions, bounds and separation for declared controls. It captures narrow layouts after the layout callbacks settle. Inspect `build/apps.html` at normal size. Checks for tokens and bounds alone cannot establish that every glyph or graph node is visible.
