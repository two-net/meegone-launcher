# Releasing

Before a public release, and before any store-listing change is submitted, go through this list and tick every item (#36, ADR 0037). CI checks what it can. The rest needs a person, and the release waits until every item is ticked.

The store listing is in `fastlane/metadata/android/`, in the layout F-Droid reads and `fastlane supply` uploads to Google Play.

## Checked by CI

- [ ] CI is green. `cargo test -p arch-check` checks these (ADR 0037):
  - the product is named "MeeGone Launcher" in the app and as the listing's title (LEGAL-01);
  - no text in the app or the listing names Nokia, Microsoft, MeeGo, Harmattan or the N9, except in the non-affiliation statement;
  - every bundled file is in `ASSETS.md` with its source and licence (LEGAL-02);
  - every bundled licence text is shown in About (LEGAL-06);
  - About and the listing's full description carry the non-affiliation statement (LEGAL-05) and the privacy notice (PRIV-04) word for word;
  - the listing's fields fit the stores' length limits.
- [ ] `cargo test -p arch-check` and `cargo test --workspace` also check the accessibility rules CI can (ADR 0038, ADR 0039):
  - every colour the host draws is one of the theme's tokens, and every pairing of them meets its contrast in both themes, the focus ring's included (A11Y-03, A11Y-06);
  - every text size is in sp (A11Y-04);
  - AC-19's tasks can be done with no gesture, and with animations removed every flow is over as it happens (A11Y-05, AC-18).
- [ ] `cargo test -p arch-check` and `cargo test --workspace` also check the localisation rules (ADR 0040):
  - neither the Java host nor the Rust app writes text for the user outside string resources, and every problem is worded from one (L10N-01);
  - every string resource has a comment for translators, numbers its arguments when it has several, and only the product's name is untranslatable;
  - no number reaches the screen in ASCII digits whatever the language (L10N-03);
  - right to left, the views' order, the swipes and edit mode's drags are mirrored (L10N-02).
- [ ] `cargo bench --bench budgets` and the APK job also check the performance budgets as far as CI can (ADR 0041):
  - with 300 apps, the Rust app's share of Home, a cold start, a frame, a keystroke and a launch each stays within a tenth of its budget (PERF-01 to PERF-06);
  - the release APK is 15 MB or less (PERF-08).
- [ ] `cargo test -p arch-check`, `cargo test --workspace` and the APK job also check the security and privacy rules (#41, ADR 0042):
  - the release APK asks for exactly the permissions SRS 8.1 lists, and nothing else (SEC-03);
  - other apps can reach only the home entry, the settings entry, the notification listener and Double-tap to lock's accessibility service, each by its own intent filters (SEC-04);
  - no component is a device administrator or shows over the lock screen, and the one accessibility service, `ScreenLock`, asks for no events, window content, keys or gestures (SEC-03, SEC-05, ADR 0052);
  - every connection is HTTPS with the system's certificates, with no exception for a domain or a debug build (SEC-01);
  - the release APK isn't debuggable, test-only or profileable, and holds none of the debug build's classes (SEC-06);
  - the shipped Java has no web view, links in text or device identifiers, connects only from the bridge, and logs no exception (SEC-02, PRIV-01, PRIV-02, PRIV-03);
  - a redirect never leaves the image feed's origin, and a day's requests all go to `https://www.bing.com/` (PRIV-02).
- [ ] `cargo test --workspace`, `cargo test -p arch-check` and the APK job also check the reliability rules (#42, ADR 0043):
  - a bug in Events, Recent, the lock-screen image or Settings, wherever its code runs, stops that part alone, which shows its stopped card, and an app still opens from Applications; a failed Applications' last grid still opens apps (REL-01, ARCH-09);
  - every row of SRS 7.6's failure table ends with an app opened, and everything but the image's download works offline (REL-06);
  - a saved file that a bug can't read loads as the defaults, and a daily check that panics backs off and says so;
  - nothing in the Java host hides a crash or ends the process but Restart MeeGone; the build adds no library, and the release APK holds only MeeGone's own classes and no fault hook (REL-07, SEC-06);
  - `meegone-core-state` doesn't compile unless panics unwind.
- [ ] `cargo test -p arch-check` and the APK job also check the compatibility rules (#43, ADR 0044):
  - Android 10, API level 29, is the oldest version everywhere it is set: SRS.md, the APK's `minSdk` and the Rust library's build (COMP-01);
  - lint's `NewApi` is fatal, so a call newer than Android 10 without its version check fails the release build, and nothing turns it off;
  - the shipped Java hides no call from that check without a reason in `API_HIDING_ALLOWED`.

## Open questions that block a release

- [ ] #44 (Q1): "MeeGone" is cleared as a product name.
- [ ] #48 (Q5): the reference device is chosen. Every performance budget applies to it (SRS 1.3, PERF-01 to PERF-08).
- [ ] #45 (Q2, LEGAL-04): the image source's terms allow the automated daily download and the image's use as a device wallpaper in a distributed app, and the attribution MeeGone shows, the feed's credit line in full, is the form they require.

## The store listing

- [ ] The name is "MeeGone Launcher". Nothing suggests MeeGone is made, endorsed or sponsored by Nokia, Microsoft or anyone else, and no third-party names are used as keywords (LEGAL-01).
- [ ] The text names Bing only as the source of the daily image, and Nokia and Microsoft only in the non-affiliation statement.
- [ ] There are no Nokia, MeeGo, Harmattan, Bing or Microsoft logos, icons, fonts, sounds, wallpapers or trade dress, and no N9 screenshots or photos, in any graphic or video.
- [ ] The icon, the feature graphic and every other graphic are original or openly licensed on compatible terms, and recorded in `ASSETS.md`.
- [ ] The screenshots show MeeGone itself:
  - with the daily image off, so no image from the source appears in them, since those images are third-party works that MeeGone doesn't redistribute (SRS 8.2);
  - on a device with few apps beyond the system's own;
  - with notifications made up for the purpose, never anyone's real messages.
- [ ] The store's privacy-policy field links to the same notice as About. Google Play asks for one from apps with notification or usage access.
- [ ] Google Play's accessibility declaration is filled in for this release (ADR 0052). In the Play Console's App content → Sensitive app permissions → Accessibility API: Double-tap to lock is the one use; it isn't a tool for people with disabilities (`isAccessibilityTool` is false); the service receives no events, reads no window content and only locks the screen with `GLOBAL_ACTION_LOCK_SCREEN`; it is off until the user turns it on, after Settings → Home says so in the app. Attach a short video of the dialog, turning the service on and a double-tap locking.

## On a device, with the release build

- [ ] The launcher icon is MeeGone's own original icon, recorded in `ASSETS.md`, not Android's default.
- [ ] Settings → About shows the version, the privacy notice, the non-affiliation statement and "Open-source licences", whose texts open in full (SET-05, LEGAL-05, LEGAL-06).
- [ ] The image-of-the-day card, the image details screen, the past week and setup each show the image's attribution in full (LEGAL-03).
- [ ] `tools/a11y-audit.sh` passes with the debug build of the release's commit, on a test device with Android 13 or later, a folder, notifications and a work profile, and again with `--first-run` for setup's screens. It checks every screen in both themes at font scale 1.0, at 2.0, and with animations removed: names, 48 dp targets, contrast, text cut off or overlapping, what screen readers and Tab reach, and the focus ring (A11Y-01 to A11Y-07, ADR 0038, ADR 0039).
  - It does so again in the pseudo-locales en-XA, whose text is about a third longer, and ar-XB, right to left (ADR 0040). In each pass, it checks the views' order and a finger's swipes, and search's folding. Below Android 13 it skips the pseudo-locales and says so; that doesn't count as passing.
- [ ] With TalkBack on, the home views, a folder, edit mode, Recent's close mode and Settings read as ADR 0038 says: apps by name with "work" for a work app, "Folder: ‹name›, N apps", "Uninstall ‹app›" and "Remove ‹app› from Recent", and "Applications, 2 of 3", "Edit mode" and "‹app› removed from Recent" as they happen (A11Y-01, A11Y-08).
- [ ] AC-19's six tasks, done three ways with no gesture: switch views, launch an app, move an icon, make a folder, clear Recent and open Settings (A11Y-05, A11Y-06, ADR 0039).
  - **With TalkBack:**
    - Touching empty space reads the view, such as "Applications, 2 of 3".
    - Its actions menu offers Next view, Previous view, Search apps and Bigger or More cards.
    - A double-tap there opens the home menu, or Edit Recent on Recent.
  - **With only a hardware keyboard:**
    - Tab, the arrows and Enter reach everything, and ← or → past a view's edge goes to the next view.
    - Menu or Shift+F10 opens a menu, and Esc is Back.
    - In edit mode, Ctrl with the arrows moves an app, and the app's menu makes a folder.
    - The ring shows wherever the focus is, and Meta+/ lists the keys.
  - **With Switch Access** (Universal Switch on Samsung): every element and each view's element can be reached and acted on.
- [ ] Double-tap to lock, on a device with a PIN and a fingerprint or face (HOME-15, AC-23, ADR 0052):
  - Settings → Home → Double-tap to lock shows the dialog; Open settings opens the system's accessibility settings, and the switch shows on once MeeGone Double-tap to lock is turned on there;
  - a double-tap on empty space in Events, Applications and Recent locks the device, and the fingerprint or face unlocks it;
  - with the home menu, a folder, search, edit mode or close mode open, a double-tap does nothing, and a tap then a swipe never locks;
  - switching it off turns the service off in the system's settings, and turning it off there shows the switch off;
  - with TalkBack on, its own double-tap to activate never locks.
- [ ] With Accessibility → Remove animations on, the same tasks and every screen are instant, or fades of 100 ms or less, and nothing is missing (AC-18, A11Y-07).
- [ ] With the device in Arabic or Hebrew (L10N-02, ADR 0040):
  - Recent is on Applications' left and Events on its right, and a swipe to the right goes from Applications to Recent.
  - With a hardware keyboard, → past a view's end goes to the next view, and ← past its start to the one before.
  - TalkBack's page actions go the same way.
  - Settings, a folder, edit mode and Recent's close mode lay out from the right, with each ✕ at the start corner.
- [ ] `tools/perf-bench.sh --record` passes on the reference device, with the benchmark build of the release's commit (`(cd android && ./gradlew installBenchmark)`), and its results file in `docs/benchmarks/` is committed (#40, ADR 0041). The run covers:
  - Home pressed 50 times from an app, 95th percentile within 300 ms (PERF-01, AC-20);
  - 20 cold starts: Applications with its icons within 1.5 s, and the saved layout of 300 apps within 500 ms without a cell moving (PERF-02, PERF-04);
  - 30 s each of view swiping, scrolling and motion by key, with at most 1 % of frames past their deadline and none over 700 ms (PERF-03, AC-20);
  - search within 50 ms of a keystroke, and a launch leaving within 50 ms of the tap (PERF-05, PERF-06);
  - at most 150 MB at rest with 300 apps, giving icons back when the system asks (PERF-07);
  - stored data within 50 MB and the APK within 15 MB (PERF-08).
- [ ] `tools/net-audit.sh --stop --record` passes with the release build of the release's commit, after a day of use started with `tools/net-audit.sh --start`, and its results file in `docs/privacy/` is committed (#41, ADR 0042). It needs PCAPdroid on the device and Wireshark's tshark. During the day, with the daily image on:
  - the daily job runs, and Update now is tapped once;
  - the details screen and More info are opened;
  - the past week is browsed, and an image is pinned and unpinned.

  Every connection goes to `www.bing.com` over HTTPS (PRIV-02, SEC-01).
- [ ] With no default browser set, More info offers only browsers, never another app that opens the site's links (SEC-02, ADR 0042).
- [ ] `tools/fault-check.sh` passes with the debug build of the release's commit (`(cd android && ./gradlew installDebug)`), on a test device in English with Android 11 or later (#42, ADR 0043). For a fault in each part's Java views and in its Rust code, and in what the host reads of Events and Recent, it checks:
  - the part says it stopped working, and the process lives on with no crash in the system's crash log or drop box (ARCH-09);
  - an app still opens from Applications, Applications' own fault included (REL-01);
  - Restart MeeGone starts it again in a new process, which Android records as exiting itself (`EXIT_SELF`), not as a crash (REL-07).
- [ ] With the debug build and `--es io.github.twonet.meegone.debug.FAULT applications-rust,events-java,recent-java,image-java,settings-java`, each stopped card reads in full with TalkBack, its Restart MeeGone button is reached by Tab and Switch Access, and nothing overlaps at font scale 2.0, in the Dark theme or right to left (A11Y-01 to A11Y-06, ADR 0043).
- [ ] Dates, times and numbers (L10N-03, L10N-04):
  - With 24-hour time on, the Events alarm and "Last updated" show 24-hour times; with it off, 12-hour ones.
  - In Arabic, Events' counts use Arabic-Indic digits.
  - In Swedish, Settings → Applications → Hidden apps, and a first start's grid, put "Ö…" after "Z…".
  - Searching "lodz" finds an app called "Łódź…".

## The device matrix

Before each release, MeeGone runs on the devices and in the modes it claims (COMP-01 to COMP-04, #43, ADR 0044). Every row uses the debug build of the release's commit, `(cd android && ./gradlew installDebug)`, with setup done and the daily image on. Each `tools/compat-check.sh --record` writes a file in `docs/devices/`; commit every one. ADR 0044 says which earlier ADR's checks each item covers.

- [ ] `tools/compat-check.sh --record` passes on each row that runs every release:
  - the reference device, with `--reference`: the Galaxy S22 until #48;
  - Android 10 (API 29), a phone or an arm64 emulator, in all three navigation modes. Two-button navigation exists only on Android 10 and 11;
  - a tablet, and a foldable, physical or emulated.

  Where adb can't switch the navigation mode, as on Samsung, run it from a terminal so it can ask for each mode, or once per mode with `--mode`, which records each in its own file. Without a terminal it asks nothing; pass the lock screen's answer with `--lock-screen yes` or `no`.
- [ ] At least one row has a work profile, made by a device-policy app such as Test DPC; its file lists it under Profiles.
- [ ] COMP-04's rows are recorded for this release, or carried over with the version in their files: a Google Pixel phone, a Samsung phone, a phone from another major brand, a physical tablet and a physical foldable. They run again if the Java host has changed how it handles the window, its insets, Back, Home or profiles. An emulator never fills one.
- [ ] Every file says whether the lock-screen image appeared on that device (SRS C5). A "doesn't appear" is recorded, not failed: a maker's lock screen drawing over the wallpaper is beyond MeeGone.
- [ ] Every ❌ in a file is fixed, or the file links an open issue for it. A skipped check isn't a pass.
- [ ] `tools/a11y-audit.sh` passes on the Android 10, tablet and foldable rows, the tablet's with a folder, and again with `--first-run` on the Android 10 row.
- [ ] By hand:
  - **On the reference device, with MeeGone as the default home:**
    - an app's window grows from its icon (ANIM-08);
    - an app's long-press menu shows its shortcuts;
    - a view caught by a finger mid-motion stops there;
    - a badge tapped as it appears works;
    - changing the theme with search open keeps its text.
  - **On the Android 10 row:**
    - search's results stay above the keyboard;
    - an edge's overscroll glow takes the theme's colour, in both themes;
    - setup's default-home step shows the system's dialog, the home-app banner shows when it's declined, and Back steps back through setup.
  - **On the tablet or foldable row:**
    - a pinch on Recent changes its density and reflows the cards;
    - the image-of-the-day card fades to a new image.
  - **With the work profile:**
    - a work app's notification shows in Events and opens, and its menu opens the app's notification settings;
    - if the profile has its own lock, after a restart its apps keep their places until it is unlocked.
  - **In Events:**
    - the alarm row opens the clock app;
    - changing the time zone, and midnight passing, update the header;
    - with music playing, the Now playing card under the header shows the track, its art and its artist; Pause, Next and Previous work; a tap opens the player; and the card goes when the player's notification does (EVT-15);
    - turning notification access on with the system's own switch fills Events;
    - tapping a notification opens its app, and it is cleared if it auto-cancels.
  - **On a test device, as they change the owner's data:** Clear in Events, and a confirmed reset in Settings.

## After a release

- [ ] Google Play Console → Android vitals, over the 28 days after the release reaches its users (#42, ADR 0043):
  - the user-perceived crash rate is 0.1 % or less, so at least 99.9 % of daily users have no crash (REL-07);
  - no crash cluster has many more reports than users: one user's repeated crashes would make the sessions' rate far worse than the users' one;
  - no cluster is at `Restart`, which exits rather than crashes.

  A miss is a bug to fix in the next release. F-Droid reports no stability data, so this is Play's alone.
