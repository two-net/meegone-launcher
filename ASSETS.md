# Asset inventory

Every icon, illustration, font, sound and other file that MeeGone Launcher bundles is listed here with its source and licence (LEGAL-02, ADR 0037). Nothing is taken from Nokia, Microsoft or anyone else without a licence that allows it. No logo, icon, font (Nokia Pure included), sound, wallpaper, recorded animation or screenshot from the N9, MeeGo or Harmattan is used.

`tools/arch-check` enforces this list in CI. It fails if a file under `android/app/src/*/res` or `android/app/src/*/assets` isn't listed here with its source and licence, and also if a listed file is no longer bundled. Text configuration (`res/values*` and `res/xml`) isn't an asset and isn't listed.

## Bundled files

| File | Kind | Source | Licence |
|---|---|---|---|
| `android/app/src/main/res/raw/licence_mit.txt` | Licence text, shown in About (LEGAL-06) | The MIT licence as the Rust project publishes it with its standard library (`LICENSE-MIT` at github.com/rust-lang/rust) | Reproduced word for word, as the licence requires with the code it covers |
| `android/app/src/main/res/raw/licence_apache_2_0.txt` | Licence text, shown in About (LEGAL-06) | The Apache License 2.0, from apache.org/licenses/LICENSE-2.0.txt | Reproduced word for word, as the licence requires with the code it covers |
| `android/app/src/main/res/raw/licence_unicode_3_0.txt` | Licence text, shown in About (LEGAL-06) | The Unicode License v3, from unicode.org/license.txt | Reproduced word for word, as the licence requires with the data it covers |
| `android/app/src/main/res/drawable/glyph_alarm.xml` | Line glyph, 24 dp, tinted with the theme: the next alarm in the Events header | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_back.xml` | Line glyph, 24 dp, tinted with the theme: Back at the top of Settings and the screens over the home views (mirrored right to left) | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_bell.xml` | Line glyph, 24 dp, tinted with the theme: Notification settings in a notification's menu, and notification access in setup | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_chevron.xml` | Line glyph, 24 dp, tinted with the theme: a group's expand marker in Events | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_clock.xml` | Line glyph, 24 dp, tinted with the theme: Recent's usage-access card, and usage access in setup | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_edit.xml` | Line glyph, 24 dp, tinted with the theme: Edit applications and Rename folder in menus | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_eye_off.xml` | Line glyph, 24 dp, tinted with the theme: Hide in an app's menu | Drawn for MeeGone: an eye struck through, in the same stroke as the other glyphs (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_home.xml` | Line glyph, 24 dp, tinted with the theme: setup's default-home step | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_image.xml` | Line glyph, 24 dp, tinted with the theme: Lock-screen image in the home menu | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_info.xml` | Line glyph, 24 dp, tinted with the theme: App info in an app's menu | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_next.xml` | Line glyph, 24 dp, tinted with the theme: Next track on the Now playing card in Events (EVT-15) | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_out.xml` | Line glyph, 24 dp, tinted with the theme: Move out of folder in an app's menu (mirrored right to left) | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_pause.xml` | Line glyph, 24 dp, tinted with the theme: Pause on the Now playing card in Events (EVT-15) | Drawn for MeeGone: two upright strokes, in the same stroke as the other glyphs (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_play.xml` | Line glyph, 24 dp, tinted with the theme: Play on the Now playing card in Events (EVT-15) | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_previous.xml` | Line glyph, 24 dp, tinted with the theme: Previous track on the Now playing card in Events (EVT-15) | Drawn for MeeGone: the line glyph `prev` in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_search.xml` | Line glyph, 24 dp, tinted with the theme: the search field | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_settings.xml` | Line glyph, 24 dp, tinted with the theme: Launcher settings in the home menu | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_star.xml` | Line glyph, 24 dp, tinted with the theme: an app's shortcuts in its menu | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_trash.xml` | Line glyph, 24 dp, tinted with the theme: Uninstall in an app's menu | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/ic_launcher_background.xml` | Launcher icon, adaptive, its background: the wordmark's cyan, violet and pink across it at 145° | Drawn for MeeGone: an original mark of its three views as cards, Applications in front with its grid, on a gradient of the wordmark's three colours (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/ic_launcher_foreground.xml` | Launcher icon, adaptive, its mark: Events and Recent as cards behind, Applications in front with its grid | Drawn for MeeGone: an original mark of its three views as cards, Applications in front with its grid, on a gradient of the wordmark's three colours (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/ic_launcher_monochrome.xml` | Launcher icon, adaptive, its mark in one colour for themed icons (Android 13 and later) | Drawn for MeeGone: an original mark of its three views as cards, Applications in front with its grid, on a gradient of the wordmark's three colours (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/mipmap-anydpi/ic_launcher.xml` | Launcher icon, adaptive: the three layers above, as the manifest's `android:icon` | Drawn for MeeGone: an original mark of its three views as cards, Applications in front with its grid, on a gradient of the wordmark's three colours (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/mipmap-anydpi/ic_launcher_round.xml` | Launcher icon, adaptive: the same layers, as the manifest's `android:roundIcon` | Drawn for MeeGone: an original mark of its three views as cards, Applications in front with its grid, on a gradient of the wordmark's three colours (ADR 0045) | MeeGone's own work |
| `android/app/src/main/res/drawable/glyph_x.xml` | Line glyph, 24 dp, tinted with the theme: Dismiss in a notification's menu | Drawn for MeeGone: the line glyph of the same name in the project's own design reference, redrawn as a vector drawable (ADR 0045) | MeeGone's own work |

## What isn't bundled

- **Icons.**
  - The icons in Applications, Recent and Events belong to the installed apps. They are read from the system while MeeGone runs, and so is the work badge (APPS-20). None is bundled.
- **Shapes drawn in code.** Each is MeeGone's own original drawing, made of circles, lines and rounded rectangles in the theme's colours:
  - the ✕ badge of edit mode and close mode (`Badge.java`);
  - the icon plates, folder slots and new-app dot (`AppCell.java`);
  - the cards, markers, switches, cursor and button shapes (`GradientDrawable`s in the views).
- **Fonts.** None. Text uses the device's own system font (`Typeface.DEFAULT`, at the weights the views ask for).
- **Sounds.** None. MeeGone gives haptic ticks only.
- **Animations.** None recorded. Every motion is computed from the named springs and tweens of ADR 0034.
- **Images.** The daily image is downloaded from the image source while MeeGone runs, and shown with its attribution as the source provides it (LEGAL-03). It is never bundled or redistributed (SRS 8.2, LEGAL-04).

## Third-party code (LEGAL-06)

About → "Open-source licences" shows the three licence texts above, after a note on what they cover (`licences_intro`).

- **The Rust standard library** and the crates it is built from are by the Rust Project Developers and others. They are under the MIT licence or the Apache License 2.0, at the user's option. Its Unicode tables are © Unicode, Inc., under the Unicode License v3.
- **The toolchain's runtime pieces** linked into `libmeegone_launcher.so`, such as the Android NDK's LLVM libunwind, are under the Apache License 2.0 with LLVM Exceptions. That exception needs no notice for code compiled into a binary. The library links nothing else, apart from Android's own `libc`, `libm` and `libdl`, which the device provides.
- **The app's own crates and its Java host** use no third-party library (`DEPENDENCIES.md`). A third-party crate added to the app needs its licence text in `res/raw`, in About's licences (`HomeViews.LICENCES`) and in the table above.
