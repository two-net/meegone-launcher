# ADR 0051: The Now playing card

**Status:** Accepted · **Date:** 2026-12-06 · **Issue:** #47

## Context

Events lists live notifications grouped by app. It deliberately leaves out ongoing ones, among them media playback, even a paused player (EVT-05, ADR 0020 decision 5). Clear never touches a player either (ADR 0021 decision 3, AC-12). Whether a compact "Now playing" card should bring media back in a controlled form was open question Q4, owned by Product, and issue #47 asked it, with where such a card would sit.

**Decided:** yes, as EVT-15 (Should).
- It is one card, under the header and above the notifications.
- It has Previous, Play or Pause, and Next.
- It shows the track's art, or the player's icon when there is none.

What was there already:
- `Bridge.activeNotifications` already passes every player's notification to Rust, flagged `ONGOING` for its `EXTRA_MEDIA_SESSION`. `group()` drops it at one line.
- MeeGone's notification listener is enabled with notification access. A `MediaController` needs nothing more, so the five permissions don't change (`tools/arch-check/src/security.rs`).
- The list's 200 ms motion runs in the shell when rows come and go (ANIM-20, ADR 0020 decision 4), and `ImageCard` decodes off the main thread on its `DECODER`.

The constraints:
- The simplicity budget allows 12 settings, and 10 are used (SET-04).
- Notification content stays in memory (EVT-13), and photography only shows where SRS 5.2 says.
- Every tap names what it acts on, so a stale view does nothing (ADR 0021).

## Decision

1. **A player is a notification with a media session.**
   - In `activeNotifications`, `Players` reads the session token of any notification that carries one. It keeps a `MediaController` for each such notification's key while the notification stays, and makes a new one when the notification carries another session.
   - It sets the new flags `MEDIA`, `PLAYING`, `MEDIA_PREVIOUS` and `MEDIA_NEXT`. Buffering, connecting and skipping count as playing.
   - It puts the session's title (`DISPLAY_TITLE`, then `TITLE`) and artist (`ARTIST`, `ALBUM_ARTIST`, then `DISPLAY_SUBTITLE`) in place of the notification's own title and text, where the session has them.
   - `ONGOING` stays set, and `Notification::media` carries the rest (`MediaPlayback`).
   - Reaching each session through its notification, not `MediaSessionManager.getActiveSessions`, means a player shows only while its app keeps the notification, as in the system's shade, and a work profile's player is reached like its notification.
   - Samsung's System UI posts its own "MediaOngoingActivity" notification for the Now Bar while media plays. It carries `android.ongoingActivityNoti.style`, no flag and no content intent, and the system's shade doesn't list it. The bridge counts any notification with that extra as ongoing (EVT-05), so media never shows twice.
   - Each controller has a callback on the main looper that reports `NotificationsChanged` when the playback state or metadata changes, or the session ends. So the card follows a player that pauses or skips without posting again. Controllers go when their notification does, and all go when the listener disconnects.
2. **Events picks one player** into `EventsState::now_playing`. It takes the one playing, or else the one posted last, then by key. It is shared, and replaced only when it changes, as `groups` is.
   - `group()` leaves out every player as before. Clear and Dismiss never reach it, even a paused player the shade could clear (AC-12).
   - Without access, or when the notifications can't be read, there is no card.
3. **Opening and controlling.**
   - `EventsIntent::OpenPlayer` opens the player's notification through `NotificationsAdapter::open`, growing from the card (ANIM-08). It never dismisses it, even one marked auto-cancel: only the player ends its session.
   - `EventsIntent::ControlMedia` sends Play or Pause as the button showed, and Previous or Next only when the player offers them, through the new `NotificationsAdapter::control_media`. On Android this is `Bridge.controlMedia` and the session's `TransportControls`.
   - Nothing changes until the player says so. A player that has gone does nothing. A session that refuses says `NotificationActionUnavailable`, as a withdrawn action does (EVT-14).
4. **The view, and the frame.**
   - `EventsView::show_now_playing` makes a `NowPlayingCard` with:
     - the key, by which the bridge finds the art;
     - the app, its icon's activity and its accent as a group's marker (EVT-09);
     - the track, the artist, and whether the player plays and offers Previous and Next.
   - It returns a revision that changes only when the card does, carried as `HomeFrame::now_playing` in slots 193 and 194. `FRAME_SLOTS` is 195.
   - A tap names the revision it was drawn at. Any revision since the same player first showed counts, so a quick second Next still works after the first changed the track. A card that shows another player does nothing.
5. **The shell runs the motion.** The card coming or going starts the list's change, so the card slides in and collapses with the rows below it over 200 ms (ANIM-20), instant without animations (ANIM-05). A new track moves nothing.
6. **The host draws it** between `EventsHeader` and `EventsList`, in the same `ScrollView`.
   - `NowPlayingCard` is a surface card with 14 dp corners and the player's stripe (ADR 0045).
   - The art is 48 dp with 8 dp corners. It comes from the session's `ART`, then `ALBUM_ART`, then `DISPLAY_ICON`, scaled on `ImageCard`'s thread. It falls back to the player's icon. The old art stays until the new one is ready, so nothing flickers.
   - The track is semibold 15 sp and the artist 14 sp, a line each, ellipsized.
   - Previous, Play or Pause, and Next are 48 dp buttons with MeeGone's own glyphs, which don't mirror: time runs the same way in every language. When the text beside them would be narrower than 96 dp, as on a narrow phone at 200 %, they go below it (A11Y-04).
   - Screen readers hear "Now playing in ‹app›: ‹track›, ‹artist›" with Playing or Paused. They get "Open player" and each button as actions on the card, and reach the buttons after it (A11Y-01, A11Y-05, A11Y-06).
   - A long-press does nothing, as on the image card.
   - The card is drawn inside Events' containment, so a bug stops Events alone (ARCH-09). Under memory pressure its art goes (PERF-07).
7. **Nothing keeps or prints what plays** (EVT-13).
   - `Notification`, `NowPlaying` and `NowPlayingCard` leave the track and artist out of their `Debug` output.
   - Nothing is stored.
   - The art never leaves Java, and Java logs only an exception's class.
8. **No setting.** The card shows whenever something plays. The simplicity budget stays at 10 of 12.

## Amendments to earlier ADRs

| ADR | Change |
|---|---|
| 0019, decision 5 | Below the header comes the Now playing card while something plays, then the notifications. |
| 0020, decision 5 | Ongoing notifications are still left out of the list. A player's is read for its session and shows in the Now playing card. |
| 0020, decision 6 | The Events page holds `EventsHeader`, `NowPlayingCard`, then `EventsList`. |
| 0021, decision 3 | Clear still leaves a paused player, which now shows in the card. |
| 0044, the 0020 row | Media playback is now the card's to check, by hand: art, Play or Pause, Next, opening the player, and the card going with the player's notification. |
| 0046, decision 2 | A player's own action pills are never shown, as its notification never has a row. The card's buttons use the session instead. |

## Departures from the SRS (MAINT-05)

None. SRS 0.4 adds EVT-15 and AC-22, and widens the following: F3, EVT-04, EVT-05, EVT-13, ANIM-20, the layout of section 5.1, the imagery of section 5.2, the component and data tables of 7.3 and 7.4, and the notification access of 8.1. It settles Q4.

## Consequences

- **Benefits:**
  - Media is back in Events, under the user's thumb, without the shade.
  - The card follows the player live: a pause, a skip or a new track elsewhere shows at once.
  - Tested without a device:
    - The flags read from a player's record, with `Debug` leaving out the track.
    - Which player shows: playing over a later paused one, and kept while nothing changed. No card without access or when the notifications can't be read.
    - Play, Pause and Next sent, Previous not offered and not sent, and opening that never dismisses.
    - The view's revision, a quick second Next, and a stale tap.
    - The shell's motion as the card comes and goes, and not for a new track.
  - In `tests/acceptance.rs`:
    - EVT-05 with a player and navigation: listed nowhere, the player in the card.
    - AC-22 as the SRS says it.
    - AC-12 with the card still there after Clear.
    - EVT-13 and `tests/storage.rs` with a track that is never stored or printed.
- **Costs:**
  - A player that keeps a stale notification keeps its card, as the shade does.
  - Art the session gives as a URI alone isn't shown; the icon is.
  - Each player's `MediaController` and callback live as long as its notification. The art is held only at 48 dp.
  - Checked on a Galaxy S22 with Android 16 and YouTube Music:
    - the art, a Thai track and artist, and the player's accent;
    - Pause, then Play offered; Next; the card following a new track by itself; and a tap opening the player.
    - It is how Samsung's "MediaOngoingActivity" was found.
  - Not checked on a device yet: the card going when a player withdraws its notification (YouTube Music kept its own after Stop), a work profile's player, 200 %, TalkBack, right to left, a tablet and dark mode. The device matrix (#43) covers them.
