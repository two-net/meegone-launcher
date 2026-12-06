# MeeGone Launcher

A calm home screen for Android: three full-screen views, side by side and one swipe apart. Swipe between **Events**, **Applications** and **Recent**, and press Home to come back.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/events-dark.png">
    <img src="docs/screenshots/events-light.png" width="250" alt="Events: Monday 7 December with a 7:00 alarm, a Now playing card with its controls, notifications from Messages, Mail, Calendar and Phone, and the image of the day below them">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/applications-dark.png">
    <img src="docs/screenshots/applications-light.png" width="250" alt="Applications: a four-column grid of app icons, all the same rounded shape, with a Tools folder at the end">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/recent-dark.png">
    <img src="docs/screenshots/recent-light.png" width="250" alt="Recent: large colour cards for Messages, Browser, Music and Maps, two to a row, each with how long ago it was used">
  </picture>
</p>

<p align="center"><sub>Events, Applications and Recent in the design reference, with made-up apps and notifications. GitHub shows them in its own light or dark theme.</sub></p>

**[Try the design reference in your browser](https://two-net.github.io/meegone-launcher/)**. No phone is needed.

> **Not released yet.** Version 0.1.0 is built and checked, but open questions block the first release; see [Status](#status).

## What it does

- **Events.** Today's date and your next alarm, a Now playing card while media plays, and your notifications grouped by app. Open, clear or dismiss a notification, or use its actions, right there. A card shows today's lock-screen image.
- **Applications.** All your apps in one grid, every icon in the same rounded shape and each app with its own accent colour. Arrange them, gather them into folders, sort them A–Z, hide the ones you never use, and search by name.
- **Recent.** The apps you used lately, as large colour cards. Pinch to switch between four and nine cards a screen, and close the ones you are done with.
- **A new lock-screen image each day.** MeeGone can set Bing's image of the day as your lock-screen wallpaper, with the image's credit line as the source gives it. You can choose the region and whether to use mobile data, browse the past week, or pin a favourite. The home views keep their solid backgrounds.
- **Light, Dark or System.** Dark is true black.
- **Double-tap to lock.** A double-tap on empty space locks the phone. It is off until you turn it on.
- **For everyone.** Every gesture has an alternative for screen readers, switch access and hardware keyboards. Text scales up to 200 %, MeeGone honours reduced motion, and right-to-left languages mirror the layout.

## Privacy

MeeGone has no server, no accounts and no analytics, advertising or tracking. Its only connection is to Bing's image feed, over HTTPS, for the daily image. Those requests carry only the region and the image size.

Notifications and app-usage history are read on the device, in memory only. Each of MeeGone's three special accesses is optional: notification access for Events, usage access for Recent, and an accessibility service for Double-tap to lock. MeeGone says what each one reads before you allow it. The full notice is in About and in the [store listing](fastlane/metadata/android/en-US/full_description.txt).

## Requirements

- Android 10 (API level 29) or later.
- Phones, foldables and tablets.
- Every system navigation mode: gestures, two buttons and three buttons.
- Personal and work profiles.

The APK carries the native library for 64-bit ARM (`arm64-v8a`) only.

## Building

The Rust workspace builds and tests on any computer with stable Rust 1.85 or later:

```sh
cargo test --workspace
```

To build the Android app, you also need:

- JDK 17 or later;
- the Android SDK with NDK 27.3, found through `ANDROID_HOME` or `sdk.dir` in `android/local.properties`;
- [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) (CI uses 4.1.2): `cargo install cargo-ndk --locked`;
- the Android target: `rustup target add aarch64-linux-android`.

Then build and install the debug build on a connected device:

```sh
cd android
./gradlew installDebug
```

Gradle builds the Rust app into `libmeegone_launcher.so` with cargo-ndk, so no separate step is needed. To use MeeGone, make it your home app. First-run setup offers to do this, or you can choose it in the system's default-apps settings.

There are three build types:

| Build | For |
|---|---|
| `debug` | Development. Only this build can make bugs to order, for `tools/fault-check.sh`. |
| `release` | What ships. CI builds it unsigned and checks the APK itself. |
| `benchmark` | The release build with hooks for measuring. It installs beside MeeGone, for `tools/perf-bench.sh`. |

## Checks

CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) runs these on every push and pull request:

```sh
cargo fmt --all --check
cargo test -p arch-check          # architecture, legal, accessibility, localisation, security, reliability and compatibility rules
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo bench --bench budgets       # the Rust app's share of each performance budget
cargo coverage                    # core-logic line coverage; fails below 80 %
cargo clippy --workspace --exclude arch-check --all-targets --target aarch64-linux-android -- -D warnings
(cd android && ./gradlew assembleDebug assembleRelease assembleBenchmark)
cargo test -p arch-check --test release_apk -- --ignored   # the release APK's access, classes and native library
```

`cargo coverage` is an alias in [`.cargo/config.toml`](.cargo/config.toml). It needs a one-time setup:

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
```

Some checks need a real device, so they run before a release rather than in CI:

| Script | Checks |
|---|---|
| `tools/a11y-audit.sh` | Every screen in both themes, at font scales 1.0 and 2.0, with animations removed and in the pseudo-locales |
| `tools/fault-check.sh` | A bug in one feature stops that feature alone, and apps still open |
| `tools/perf-bench.sh` | Every performance budget, with 300 apps |
| `tools/net-audit.sh` | Over a day of use, every connection goes to the image feed over HTTPS |
| `tools/compat-check.sh` | Each navigation mode, rotation and folding, and profiles |

[ARCHITECTURE.md, "Checks"](ARCHITECTURE.md#checks) gives each script's options and what it needs.

## How it's built

MeeGone is one Cargo workspace that builds one app. Rust holds every feature's logic and state. A Java host in [`android/`](android) draws Android views from the Rust app's state and reaches it through a hand-written JNI binding. The app uses no third-party library: its Rust uses only the standard library, and its Java uses only the Android SDK, without AndroidX or Kotlin.

Each feature is split into up to three layers, and each layer depends only on the one directly below it:

```
UI  ──▶  state  ──▶  data  ──▶  Android OS, Bing feed
```

Every crate is `crates/<area>/<layer>`. The areas are `core`, `apps`, `events`, `recent`, `lockimage`, `settings` and `shell`, and the shell composes the rest. [`tools/arch-check`](tools/arch-check) fails CI on a dependency that breaks these rules. It also fails CI on OS access outside a platform adapter, and on a third-party crate or bundled file that isn't recorded.

The design keeps a [simplicity budget](ARCHITECTURE.md#simplicity-budget-srs-71). MeeGone has 3 home views, 12 settings at most, 3 saved files, 1 background job, 1 network service and no servers or accounts.

```
src/              the app, and the native library Android loads
crates/           the features, one crate per area and layer
android/          the Java host
tests/            whole-app tests with fake platform adapters, including SRS section 9's acceptance scenarios
benches/          the performance budgets' host benchmark
tools/            arch-check and the device scripts
docs/adr/         the decisions behind the design, one per file
docs/benchmarks/  performance results recorded on devices
docs/devices/     device and navigation-mode results
docs/screenshots/ this README's screenshots, from the design reference
fastlane/         the store listing
index.html        the design reference, served by GitHub Pages
```

## Documentation

| File | What it covers |
|---|---|
| [SRS.md](SRS.md) | The requirements: what MeeGone must do and how well, each with an ID such as `EVT-04` |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Layers, the crate map, the dependency rules, how a feature works, and the checks |
| [docs/adr/](docs/adr) | Each decision, with its context and consequences |
| [DEPENDENCIES.md](DEPENDENCIES.md) | Every third-party crate and why it is used |
| [ASSETS.md](ASSETS.md) | Every bundled file, with its source and licence |
| [RELEASING.md](RELEASING.md) | The checklist for every release |

## Contributing

- Cite the requirements a change meets by their IDs, and record a new decision as an ADR in `docs/adr/`. A change that departs from the SRS says so in its ADR.
- Add a new third-party crate to `DEPENDENCIES.md` and a new bundled file to `ASSETS.md`. CI fails until you do.
- Put text for the user in a string resource, with a comment for translators.
- Public text names no third party except Bing, as the image's source. This covers the app's strings, the store listing and `index.html`. Nokia and Microsoft appear only in the statement below, and CI checks this.
- Commit messages start with a [gitmoji](https://gitmoji.dev).

## Status

Version 0.1.0 is not released. [RELEASING.md](RELEASING.md#open-questions-that-block-a-release) blocks the first release until these questions from SRS section 11 are answered:

- **Q1:** is "MeeGone" cleared as a product name?
- **Q5:** which phone is the reference device, to which every performance budget applies?
- **Q2:** do the image source's terms allow the daily download, the image's use as a wallpaper, and the attribution MeeGone shows?

Performance and device-matrix results recorded so far are in [docs/benchmarks/](docs/benchmarks) and [docs/devices/](docs/devices).

---

MeeGone Launcher is an independent project and is not affiliated with or endorsed by Nokia or Microsoft.
