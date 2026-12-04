# ADR 0045: The demo's visual language

**Status:** Accepted · **Date:** 2026-12-04 · **Branch:** `feat/demo-design`

## Context

The project has an interactive design reference: an HTML prototype of MeeGone, kept beside the code but not in the repository, as its fine print names third parties. It shows MeeGone as it should look and move: menus that grow from where they open, screens that slide in with a Back control, a brief message of MeeGone's own with Undo, pill buttons, line glyphs, Events' rows as cards, a segmented Settings, an indicator at the foot of the views, and first-run setup as a track of steps.

MeeGone already did everything the prototype does, for real: every view reads the platform, and every control acts. What it lacked was the prototype's look and motion. Where the two disagreed, the SRS had MeeGone flat, with 12 dp corners and seven colour tokens (SRS 5.2, 5.3).

The decision on that conflict was the project owner's: **the design reference wins**. The SRS changes to match it, and this ADR records each departure from it (MAINT-05).

Two rules came with the decision:
- **Nothing is mocked.** Every element shows real platform data. What the prototype fakes, such as its lock screen, status bar, heads-up banner, app windows, generated image and skeleton thumbnails, stays the system's, or stays out.
- **Nothing is unwired.** Every control drives real behaviour, and every adapter method it needs has a real Android implementation.

Where a value in the reference would break one of the SRS's Musts, the Must wins and the value changes as little as it can. Those changes are listed under decision 9.

## Decision

1. **Colours.** SRS 5.3's seven tokens stay. These are added, each in `Tokens` with both themes' values, and each pairing in `PAIRINGS` held to its contrast by a test:
   - **surface-2** (#2C2C2E dark, #E4E4E8 light): tracks, the glyph boxes, the chosen segment's track and ghost pills.
   - **on-accent** (#000000, #FFFFFF): text and glyphs on the accent, such as a filled pill's label.
   - **danger** (#E7494C, #D81B1F) and **on-danger** (#FFFFFF): what can't be undone, Uninstall in a menu and the ✕ that removes.
   - **switch-off** (#3A3A3C, #C7C7CC): a switch's track when off.
   - **shadow** (black at 70 % and 20 %): under what floats over the page.
   - **icon ring** (white at 85 %): the ring around Recent's icons.
   - **the indicator's resting bars** (text-primary at 36 % and 43 %).
   - **the wordmark's gradient**, from `BRAND` (#2ED3F0, #7C7CFF, #FF5FA2), each stop made 3:1 against the background, as the wordmark is large text (`Tokens::wordmark`).

   Text-secondary and the accent are never set as text on surface-2: they fail 4.5:1 there.
2. **Shape and depth.** Corners grow with what they hold, and what floats casts the theme's shadow:
   - 14 dp: Events' rows, the image card, the past week's cards and the search web card;
   - 16 dp: menus, access cards and the banner;
   - 22 dp: the folder panel, at most 420 dp wide;
   - 24 dp: dialogs, at most 330 dp wide.

   The menu, the folder panel, dialogs, pills, the brief message and the banner float. The rest stays flat.
3. **Line glyphs.** Sixteen glyphs, 24 dp vector drawables in one 1.8 stroke with round caps, tinted from the theme (`Glyphs`): alarm, back, bell, chevron, clock, edit, eye-off, home, image, info, out, search, settings, star, trash and ✕. Back and out mirror right to left. Each is MeeGone's own work, in `ASSETS.md`.
4. **Pills.** `Pills` makes every pill button: filled (on-accent on the accent), ghost (text-primary on surface-2) or inverted (the background on text-primary), at four sizes. Each is drawn smaller than its 48 dp target (A11Y-02). `PillFlow` wraps a row of them at large font sizes rather than squeeze one (A11Y-04). `PillBar` floats pills at the foot of the views: edit mode's Done and Sort A–Z, and close mode's Clear all.
5. **What comes and goes over the home views.** Each is a presence in the shell (`presence.rs`), with its motion as a named come-and-go spec in `meegone-core-state::motion`. Each is reversible part-way without a jump (ANIM-03) and instant with animations removed (ANIM-05). The host's `Layer` draws it from its frame slots. While it leaves, it takes no touch, and screen readers and a keyboard skip it.

   | Moment | ID | Comes in | Leaves |
   |---|---|---|---|
   | A menu grows from where it opened | ANIM-25 | 170 ms from 85 % | 150 ms to 92 % |
   | Settings, the image details and the past week slide in from the end edge | ANIM-26 | 320 ms | 320 ms |
   | A dialog's card grows over its scrim | ANIM-27 | 200 ms from 90 %; scrim 160 ms | 150 ms; scrim 150 ms |
   | The brief message rises 16 dp | ANIM-28 | 220 ms | 180 ms |
   | The pills at the foot rise 16 dp | ANIM-29 | 240 ms | 180 ms |
   | The home-app banner slides up | ANIM-30 | 300 ms | 200 ms |
   | Setup slides from one step to the next | ANIM-31 | 350 ms | |
   | Setup ends, fading and growing to 105 % | ANIM-32 | | 300 ms |

   The curves are the reference's own cubic Béziers, as browsers draw them (`Easing::Bezier`), named `EMPHASIZED`, `PILL_EASE`, `DIALOG_EASE`, `BANNER_EASE`, `SHEET_EASE`, `SETUP_EASE`, `ACCELERATE` and `STANDARD`. Those that rise past their end overshoot by at most 12 %. ANIM-02's 3 % stays the limit for motion that ends a gesture.
6. **The brief message is MeeGone's own.** `InAppToast` replaces the system's toast:
   - it takes the theme;
   - it holds for at least `TOAST_HOLD`, 2.4 s, or `UNDO_HOLD`, 5 s, with an action, and longer where the accessibility settings ask (`getRecommendedTimeoutMillis`);
   - it may offer an action, such as Undo, which a keyboard and screen readers can reach;
   - screen readers hear it through the status line.

   The host tells the shell when one shows (`ToastShown`), and when a dialog shows (`DialogShown`), so their motion runs there. arch-check's `host` rules forbid `android.widget.Toast` in the shipped Java.
7. **The surfaces, as the reference draws them.**
   - **The indicator** sits at the foot of the views: three 18 × 3 dp bars, each brighter the nearer its view is to the carousel's position, wrapping around (HOME-09).
   - **Menus** are a card 210 to 270 dp wide, with a 20 dp glyph and 15 sp text in each 48 dp item, and Uninstall in danger.
   - **The screens that slide in** have `SheetHeader`: Back, 48 dp each way, which goes back as the system's Back does, and the screen's name in 22 sp light type. Over the image details' picture, Back sits on a surface disc.
   - **The ✕** is a danger disc with a 2 dp ring in the page's colour. **The new-app dot** is a 10 dp ringed disc at the icon's top-end corner.
   - **Events:** each row is a surface card with an accent stripe, a 36 dp icon, the app's name in its accent, the count, the age at the end, a semibold title, two lines of text, and a chevron that turns as the group opens. The header's weekday is 40 sp at weight 200, the date 21 sp at weight 300, and the alarm a surface chip with its glyph. The access card, shared with Recent, has the view's glyph on an accent tile and a filled Allow pill.
   - **Recent:** a 46 dp icon in its ring with a shadow, shown alone until the icon is read, and the ✕ over the plate's corner. Clear all is a pill at the foot.
   - **The image card and the past week:** a 150 dp image on a 14 dp card. **The image details screen:** the image at 56 % of the screen's height, at least 300 dp, fading into the background, then a light 24 sp title and its pills.
   - **Settings:** rows 54 dp tall and 20 dp in from each side, group headings in small spaced capitals, and switches with a 48 × 28 dp track. A choice of a few, such as the theme, is a segmented control: the chosen segment is a surface pill on a surface-2 track with its label in the accent. Region is a dropdown whose list drops from it.
   - **Search:** the field is a 44 dp pill with a search glyph and an accent Cancel. When nothing matches, the web search is a card.
   - **Setup:** see decision 8.
8. **First-run setup is a track.** Its steps lie side by side, and the track slides from one to the next (ANIM-31).
   - **The path.** Only the steps this run needs are laid out (`SetupPath`): Welcome and the lock-screen image always, the default home app unless MeeGone already is, and access unless both are allowed. A run's path never shrinks, so a step done on the way keeps its place and the track never jumps.
   - **Each step is a pane** titled with its name and place, such as "Welcome to MeeGone. Step 1 of 4", which screen readers announce. Only the pane shown is there for them and a keyboard once the track rests. Dots show the place and are hidden from screen readers.
   - **Welcome:**
     - a still picture of the three views, drawn from the theme's colours (`SetupHero`);
     - the wordmark "MeeGone", thin, with "Gone" semibold in the brand's gradient;
     - "Three views. One swipe.";
     - Get started.
   - **The default home app:** a home tile in the accent, and Set as default home app.
   - **The lock-screen image:** today's real preview in a phone's frame, with the time over it as on a lock screen, moving on with each minute (ADR 0046), then the title and attribution in full, the switch, Region and Continue.
   - **Access:** each access is a card with its glyph, its sentence (ONB-02), and Allow and Not now, then "Allowed" or the put-off line.
   - **When setup ends** it fades out, growing to 105 % (ANIM-32), while Applications comes back as from an app (ANIM-09). Then a brief message says "Swipe sideways to see Events and Recent".
9. **Where the reference changes to keep a Must.**

   | The reference | Here | Why |
   |---|---|---|
   | Danger #E5383B in both themes | #E7494C dark, #D81B1F light | 4.5:1 for Uninstall's text on the surface (A11Y-03) |
   | The indicator's resting bars at 30 % | 36 % dark, 43 % light | 3:1 for a bar that means something (A11Y-03) |
   | A switch's knob always white | On-accent when on, text-secondary when off | On and off differ in more than colour, at 3:1 (A11Y-03) |
   | Events' marker in the app's accent | Made 3:1 against the surface it now sits on; the app's name 4.5:1 | A11Y-03, THEME-07 |
   | A menu leaves in 120 ms, a dialog's scrim in 140 ms | 150 ms each | ANIM-06's shortest transition |
   | Setup's step slides in 380 ms | 350 ms | ANIM-06's longest |
   | Welcome's picture loops every 5 s | Still | Nothing moves for more than 5 s unasked (WCAG 2.2.2) |
   | Back drawn straight over the image | On a surface disc | 3:1 over any image (A11Y-03) |
   | Each access offers Allow, and Done ends setup | Each offers Allow and Not now, and setup ends by itself once both are answered | ONB-01 asks for both answers, and ADR 0036 ends setup on the last one |
   | The wordmark's gradient as drawn | Each stop made 3:1 on the background | Large text, A11Y-03 |
   | A line under the lead naming the phone that inspired MeeGone | Left out | No third-party names in the app's text (LEGAL-01, ADR 0037) |

10. **The launcher icon** is MeeGone's own: an adaptive icon of the three views as cards, Events and Recent behind and Applications in front with its grid, on the brand's gradient. A one-colour layer serves themed icons, and the mark stays inside the 66 dp safe zone. This supersedes ADR 0037's decision 7.
11. **The frame grows with it.** Slots 157 to 180 carry the colours, the indicator's bars and each presence's progress, and slots 185 to 192 setup's path, track, leaving and finishes, and the wordmark's stops. ADR 0046 and ADR 0047 add slots 181 to 184. arch-check's `host` rules keep `frame_slots` and `HomeViews`' mirror the same size, every slot the host reads inside it, and the table in `src/android.rs` covering each slot once.

## Amendments to earlier ADRs

| ADR | Change |
|---|---|
| 0006, 0019 | The view indicator is at the foot of the views, not the top, so it no longer overlaps the date or the search field. |
| 0008, 0013 | The menu card grows from where it opened and shrinks away (ANIM-25), with a glyph for each item. |
| 0014 | Done is a pill at the foot that rises in (ANIM-29), on the inverted colours rather than the accent. |
| 0015 | The panel has 22 dp corners and a shadow, at most 420 dp wide. |
| 0020, 0021 | Rows are cards, not divided lines. The access card is the shared `AccessCard`. |
| 0022 | The card has 14 dp corners and a 150 dp image, not flat with 12 dp corners and 16:9. |
| 0023 | The icon is 46 dp in a ring with a shadow, and the ✕ sits over the plate's corner. |
| 0025 | Clear all is a pill at the foot of Recent, not a text button in the header. |
| 0031 | The details screen slides in on the background, its image 56 % of the screen's height, with pills, not rows. |
| 0032 | The past week slides in, with Back and its name at the top. |
| 0033 | The theme has the tokens of decision 1. The time window and the theme are segmented controls rather than radio rows, still radio buttons for screen readers. |
| 0034 | Easing gains cubic Béziers and the come-and-go specs of decision 5, ANIM-25 to ANIM-32. |
| 0035 | Rows, headings, switches and the segmented controls follow decision 7. Region is a dropdown, not a dialog. |
| 0036 | `SetupScreens` becomes `SetupTrack`, as decision 8 says. Slots 185 to 192 join slots 150 to 154. |
| 0037 | Decision 7 is superseded: the launcher icon exists (decision 10). |
| 0038 | `Dialogs` draws a 24 dp card over MeeGone's own scrim. The brief message is MeeGone's own (decision 6). |

## Departures from the SRS (MAINT-05)

| SRS | Here |
|---|---|
| 5.2: cards and panels flat, 12 dp corners, shadows only on dragged items | Corners of 14 to 24 dp, and floating elements cast the theme's shadow (decision 2). The SRS now says so. |
| 5.3: seven colour tokens | Decision 1 adds the others, each held to its contrast. The SRS now lists them. |
| HOME-09: the indicator's place | At the foot of the views, its bars brightening with the position. The SRS now says so. |
| ANIM-06: transitions not driven by a gesture | Menus, messages, pills and dialogs overshoot their end, by at most 12 %. ANIM-02's 3 % is for gestures' endings and still holds there. The SRS now says so, and lists ANIM-25 to ANIM-32. |

## Consequences

- **Benefits:**
  - MeeGone looks and moves like its design reference, with every element real and every control wired.
  - Every motion is still a named spec in one place, run by the shell, tested for monotonic time and bounded overshoot, and instant with animations removed.
  - Every colour is still a token held to its contrast in both themes, and the host still draws no colour of its own outside `COLOUR_ALLOWED`.
  - Frame drift between Rust and Java, which used to crash at `set_int_array`, now fails in CI.
- **Costs:**
  - **More slots and more drawing.** Thirty-two frame slots more, written every frame. Drawables are rebuilt only when the colours change.
  - **The shadows cost something on old GPUs,** and are kept to what floats.
  - **The design reference stays outside the repository.** A later change can't be checked against it in CI, only by eye.
