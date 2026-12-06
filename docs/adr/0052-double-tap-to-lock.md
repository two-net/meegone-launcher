# ADR 0052: Double-tap to lock

**Status:** Accepted · **Date:** 2026-12-07 · **Branch:** `feat/double-tap-to-lock`

## Context

The user asked for double-tap to lock the screen: two quick taps on the home put the phone to sleep, as on many launchers.

SRS 0.4 ruled it out:
- SEC-03, a Must, said MeeGone never requests accessibility services or device administration.
- Section 10 listed "Double-tap to lock" as out of scope, because it needs one of them.
- `tools/arch-check` refused any component guarded by `BIND_ACCESSIBILITY_SERVICE` or `BIND_DEVICE_ADMIN` (ADR 0042, decision 6).

A third-party app can lock the screen in only these ways:
- **Device administration** (`DevicePolicyManager.lockNow`). Since Android 9, a device admin's lock is a strong lock: the next unlock needs the PIN, pattern or password, and fingerprint and face don't work for it. An admin app must also be deactivated before it can be uninstalled.
- **An accessibility service** (`performGlobalAction(GLOBAL_ACTION_LOCK_SCREEN)`, API 28; MeeGone's `minSdk` is 29). It locks as the power button does, so biometrics keep working. The user turns it on in the system's accessibility settings, which warn about what a service can do. Google Play asks an app with one to say what it is for, in the app and in the Play Console.
- **Turning the screen off by a timeout or a root shell**: not available to an app, or not a lock.

Only the accessibility service keeps the lock screen as it is (SEC-05). The user chose it, given that it widens SEC-03: off by default, behind a switch in Settings → Home, with a service that does nothing but lock.

The constraints:
- The simplicity budget allows 12 settings, and 10 are used (SET-04).
- Each kind of data has one source of truth (ARCH-06).
- Each access request is preceded by one plain sentence saying what is read (ONB-02), and where a system screen can't open, written instructions show instead (SRS 8.1).
- Anything open over the views, such as a menu, a folder, search, edit mode or close mode, takes taps on empty space first (HOME-07, HOME-08, REC-07, ADR 0047).

## Decision

1. **One accessibility service, `ScreenLock`, that reads nothing.**
   - Its configuration, `res/xml/screen_lock.xml`, says `feedbackGeneric`, `canRetrieveWindowContent="false"` and `isAccessibilityTool="false"`, with its description. It leaves out `accessibilityEventTypes`, so the system sends it no events, and every flag and capability: it can't read windows, filter keys, perform gestures, take screenshots or ask for touch exploration.
   - Its one action is `GLOBAL_ACTION_LOCK_SCREEN`. `onAccessibilityEvent` and `onInterrupt` do nothing.
   - The manifest exports it guarded by `BIND_ACCESSIBILITY_SERVICE`, which only the system holds, as the notification listener is guarded by its own (SEC-04).
   - It is named "MeeGone Double-tap to lock" in the system's list, and its description says it reads nothing and only locks.
2. **The service is the switch (ARCH-06).** No setting is stored. Settings → Home → Double-tap to lock is on while the system has the service connected, and a double-tap locks only then.
   - `ScreenLock` keeps the connected instance on the main thread, and tells `Bridge.lockAccessChanged()` when it connects or goes. `HomeActivity` passes that on as `ShellIntent::LockAccessChanged`, which refreshes Settings, so the switch follows the system's settings, its accessibility shortcut and a restart.
   - Switching it off calls `disableSelf()`, as if the user had turned it off in the system's settings (SET-03). It counts as off at once, without waiting for the system to unbind it.
   - It costs no stored option. The budget test counts it, so 11 of the 12 options are used.
   - Reset launcher leaves it alone, as it leaves the other access the user allowed (SET-06).
3. **Switching it on asks first (ONB-02).** The switch stays off, and a dialog says in one sentence that MeeGone needs its accessibility service, which the user turns on in the system's Accessibility settings, that it reads nothing on the screen, and that it does nothing but lock it. Open settings opens `Settings.ACTION_ACCESSIBILITY_SETTINGS`, with AOSP's `:settings:fragment_args_key` naming the service, so Settings that know it scroll to MeeGone's entry; Cancel closes the dialog. Android has no public screen for one service.
   - Where the screen can't open, written instructions show below the switch, as for the other access (SRS 8.1): `Problem::LockAccessInstructions`, under `AccessItem::Lock`.
   - Setup never asks for it. It isn't one of the access steps (ONB-01).
4. **The gesture is the host's; the decision is the shell's.**
   - `HomeViews` sees a tap on empty space of the current view: a finger lifted within the touch slop, before the long-press time, with nothing having taken the gesture, nothing open (`auditOpen`), no setup, and no banner, view element or brief message under it.
   - A second such tap on the same view makes a double-tap when its finger went down between 40 ms and the system's double-tap timeout after the first was lifted, within the system's double-tap slop of it, as `GestureDetector` counts it. It fires as the second finger lifts, so a second touch that becomes a drag, a pinch or a long-press never locks, and no single tap waits for a second.
   - Anything else in between, such as a tap on an app, a swipe, a second finger or a cancelled gesture, starts over.
   - `nativeDoubleTap` dispatches `ShellIntent::DoubleTap`. The shell does nothing while Settings, a screen or a dialog covers the views, a menu, folder, search, edit mode or close mode is open, an icon is lifted, or the carousel is dragged. Otherwise, with the service on, it calls `SystemConfigAdapter::lock_now`.
   - A lock the system refuses changes nothing on the home, and says nothing: the user sees the phone not lock.
   - It still locks while Settings has stopped (ARCH-09), as the shell asks the adapter, not Settings.
5. **The adapter (ARCH-04).** `SystemConfigAdapter` gains `lock_access`, `open_lock_access_settings`, `turn_off_lock_access` and `lock_now`, with `FakeSystem` counting each. On Android, `Bridge` answers `lockAccess`, `openLockAccess`, `turnOffLockAccess` and `lockNow`, which returns `access_denied` while the service is off. They log only whether it is on and an exception's class (PRIV-03).
6. **The host contract.**
   - Slot 195 is Double-tap to lock: 1 on, 0 off, -1 while Settings isn't working. `FRAME_SLOTS` is 196.
   - Slot 147's Access item 3 is Double-tap to lock, whose instructions `HomeSettings` shows.
   - `nativeDoubleTap()`, `nativeLockAccessSettings()` and `nativeLockOff()` on `HomeViews`, and `nativeLockAccessChanged()` on `HomeActivity`.
7. **arch-check holds it there (SEC-03, ADR 0042 decision 6).**
   - `ACCESSIBILITY_SERVICE_ALLOWED`: only `ScreenLock` may be guarded by `BIND_ACCESSIBILITY_SERVICE`. Device administration is still refused.
   - `EXPORTED_ALLOWED` has `ScreenLock`, with its permission and its one intent filter.
   - `ACCESSIBILITY_CONFIG`: the only shipped accessibility configuration is `screen_lock.xml`. It has exactly the four attributes above, with those values, and no child element.
   - `FORBIDDEN`: the shipped Java never calls `setServiceInfo`, which could ask for more at run time, `getRootInActiveWindow`, `getWindows`, `getWindowsOnAllDisplays`, `takeScreenshot`, `GLOBAL_ACTION_TAKE_SCREENSHOT` or `dispatchGesture`.
8. **Saying so.** The privacy notice, in About and the store listing word for word, adds: "If you turn on Double-tap to lock, its accessibility service reads nothing on your screen and only locks the phone." The listing's Access paragraph names it as the third optional access. `RELEASING.md` adds Google Play's accessibility declaration and a check on a device.

## Amendments to earlier ADRs

| ADR | Change |
|---|---|
| 0035, decision 2 | Home is "Home button opens", Wrap-around and Double-tap to lock. |
| 0035, decision 8 | Slot 147's Access items include 3, Double-tap to lock, and slot 195 is its switch. |
| 0042, SEC-03 | The manifest still asks for five permissions. The user turns Double-tap to lock's service on in the system's settings, which needs none. |
| 0042, SEC-04 | Three components are exported: `HomeActivity`, `NotificationListener` and `ScreenLock`, the last two only to the system. |
| 0042, decision 5 | The privacy notice says what Double-tap to lock's service reads, which is nothing. |
| 0042, decision 6 | `ScreenLock` alone may be an accessibility service, held to `ACCESSIBILITY_CONFIG`, and the shipped Java never uses the accessibility APIs that would read the screen. No component may be a device administrator. |

## Departures from the SRS (MAINT-05)

None. SRS 0.5 adds HOME-15 (Could) and AC-23, widens SET-02, SEC-03 and SEC-04, the special access of 7.1, the data of 7.4, the failures of 7.6 and the capabilities of 8.1, and takes Double-tap to lock out of section 10.

## Consequences

- **Benefits:**
  - The phone locks from the home with two taps, and unlocks with a fingerprint or face as after the power button.
  - Off by default, and reading nothing when on: there is no event, window or key for the service to see, and arch-check fails if one is asked for.
  - No stored setting, so the switch can't disagree with the system.
  - Tested without a device:
    - Settings: on while the service is, opening the accessibility settings, written instructions without them, switching off at once, and a service that won't turn off.
    - The shell: locking on empty space in each view, nothing while off, nothing with a menu, Settings, edit mode, search, a folder or close mode open, still locking while Settings has stopped, a refused lock, and Settings following the service.
    - `tests/acceptance.rs`: AC-23 as the SRS says it, and HOME-15's written instructions.
    - arch-check: the manifest, the configuration and the forbidden APIs, with a test for each way to break them.
- **Costs:**
  - SEC-03 is weaker: MeeGone now has an accessibility service, even one that reads nothing, and the system's warning when turning it on says what such a service could do.
  - From Android 13, an app installed outside a store may need "Allow restricted settings" in its App info before the service can be turned on. That is the system's, and the written instructions don't say it.
  - Google Play needs the accessibility declaration for each release with the service (`RELEASING.md`).
  - A double-tap on empty space now locks when on, so a quick second tap meant for something else may lock: a tap on an app or anything else in between starts over.
  - Not built or checked on a device yet: the Java was written without a local Gradle build. CI builds it. The device matrix (#43) covers locking and unlocking with biometrics, the switch following the system's settings and its shortcut, the dialog, TalkBack, a tablet and a work profile.
