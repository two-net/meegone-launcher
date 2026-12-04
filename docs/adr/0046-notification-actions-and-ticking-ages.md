# ADR 0046: Notification actions and ticking ages

**Status:** Accepted · **Date:** 2026-12-04 · **Branch:** `feat/demo-design`

## Context

Two things the SRS asked for were left undone, and the design reference (ADR 0045) shows both:
- **EVT-14 (Could):** expanded groups show up to two action buttons per notification. ADR 0021 deferred it, leaving out actions that need typed input, such as inline reply.
- **Ages that move on.** Events and Recent say how long ago something happened (EVT-04, REC-04). ADR 0023 counted Recent's ages as of the last refresh, and recorded as a departure that they didn't tick while Recent stayed on screen. Events had no ages at all, but the reference shows one on each row.

The reference fakes both. It invents actions for its seeded notifications and counts ages from a clock of its own. Here both must be real (ADR 0045): actions are the notifications' own, performed as their apps made them, and ages follow the device's clock without waking it.

## Decision

### Notification actions (EVT-14)

1. **What is offered.** `Bridge` reads each notification's actions in order and keeps the first two it can perform. It leaves out:
   - an action that needs typed input, by `RemoteInput` or data-only input;
   - the system's contextual actions, such as smart replies;
   - one without an intent or with a blank title.

   Their titles reach Rust in the notification record, which grows from 8 to 10 fields. The titles are memory only, like the title and text, and `Debug` redacts them (EVT-13). `Bridge` keeps their `PendingIntent`s by key, replaced whole at each read of the notifications and cleared when the listener disconnects.
2. **Where it is offered.** Only on a row that stands for one notification: a group of one, or a notification of the expanded group. A group's summary row offers none, as which notification it would act for is ambiguous. Each action is a ghost pill under the row's text. Screen readers get each as an action on the row, named with its title.
3. **What a tap does.**
   - `EventsIntent::Act` names the row by revision and place, and the action by index.
   - It goes to `NotificationsAdapter::perform_action`, which has no default: the Android adapter calls `Bridge.performNotificationAction`, and the fake records the call.
   - `Bridge` sends the intent with no fill-in, as if MeeGone started it, growing from the pill's rect when it opens a screen (ANIM-08). From Android 14 it says so with `setPendingIntentBackgroundActivityStartMode` (`startFromHome`), as for alarms.
   - It never removes the notification. Whether it goes is the app's decision, as when its action is tapped in the shade.
   - An action withdrawn since the list was read gives `Problem::NotificationActionUnavailable`, "That action isn't available any more".

### Ticking ages

4. **`Age` moves to `meegone-core-state`** (`age.rs`), shared by Events and Recent. `Age::next_change_ms` says in how many ms its words will change: at the next whole minute, hour or day it has been. Something the clock hasn't reached yet says "Just now" until a minute after it.
5. **The shell asks for one tick.** `HomeShell::next_tick_ms` is the soonest change among the ages that show uncovered:
   - Events' rows, while Events is the current view and nothing covers it;
   - Recent's cards, while Recent shows cards;
   - the time over today's image on setup's lock-screen image step (ADR 0045).

   Frame slot 181 carries it, or -1 while nothing shows an age.
6. **The host runs it** from a `Handler` on the main thread, only while MeeGone is in the foreground. When MeeGone leaves the foreground it removes the tick, and any brief message goes. No alarm and no wake lock are used, so the tick costs nothing in the background (PWR-02). At the tick it calls `nativeTick`, which sends `ShellIntent::Tick`.
7. **A tick reads nothing.**
   - **Events** counts its rows' ages again from the time the notifications were last read, or the clock last ticked.
   - **Recent** ages its cards again, and lets go of those now past the time window, without reading the uses (REC-11).
   - **Setup** writes the time again with `format_time`.

   No list is replaced, so no row moves and no motion starts.
8. **Ages are worded once,** by `Ages.java`, through plurals in the device's language and digits (L10N-01, L10N-03): "Just now", "5 min ago" or "2 h ago" on screen, and "5 minutes ago" for screen readers.

## Amendments to earlier ADRs

| ADR | Change |
|---|---|
| 0021, departures | EVT-14 is built (decisions 1 to 3), so that departure is closed. Actions that need typed input are still left out. |
| 0023, departures | REC-04's age ticks while Recent shows (decisions 5 to 7), so that departure is closed. |
| 0020 | Each row carries its age: the newest notification's for a group, and each notification's own below the expanded group. |
| 0036 | The lock-screen image step shows the time, which ticks as decision 5 says. |

## Departures from the SRS (MAINT-05)

| SRS | Here |
|---|---|
| EVT-14: up to two action buttons per notification | The first two that need no typed input, on a row that stands for one notification (decision 2). The SRS now says so. |
| EVT-14 | On Android 12 and later, the platform may still block some actions: one whose intent starts a service or a broadcast that then opens a screen (a notification trampoline), or one that starts a foreground service from the background. The tap does nothing then, as in the shade, and MeeGone can't tell. |

## Consequences

- **Benefits:**
  - **Every age on screen is true to the minute,** with no polling, no wake-up, and no read of the notifications or the uses.
  - **Actions are the apps' own,** started as their apps made them. MeeGone keeps no title or intent past the listener's connection.
  - **Tested without a device:** `evt14_*` (three tests), `evt04_each_row_says_how_long_ago_and_moves_on_with_the_clock`, `rec04_ages_tick_while_recent_shows` and `onb01_the_image_steps_clock_moves_on_with_each_minute`. `evt13_*` checks an action's title is never printed.
- **Costs:**
  - **An action can fail silently** where Android blocks it (departures). A real device with a messaging app is the only test.
  - **The notification record grew,** and so did Events' rows, from 10 to 16 fields.
