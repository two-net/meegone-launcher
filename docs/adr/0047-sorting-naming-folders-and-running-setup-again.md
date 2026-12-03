# ADR 0047: Sorting A–Z, naming folders and running setup again

**Status:** Accepted · **Date:** 2026-12-04 · **Branch:** `feat/demo-design`

## Context

The design reference (ADR 0045) shows four things MeeGone didn't do:
- **"Sort A–Z" in edit mode,** with a confirmation and Undo (APPS-14, Could). ADR 0014 deferred it.
- **Folders named after their apps' category,** such as "Games" (FOLD-07, Could). ADR 0015 deferred it: a new folder was "Folder" until renamed.
- **A folder renamed in place,** by typing in its title, rather than in a dialog.
- **"Run setup again"** in Settings → About.

It also orders the app menu differently: the app's shortcuts first, then "Move out of folder" for an app in a folder. A tap on empty space ends edit mode.

As with the rest of the reference, each of these must be real and wired (ADR 0045). The sort must keep what the user can't see, the category must come from Android, and setup run again must be setup, not a tour.

## Decision

### Sort A–Z (APPS-14)

1. **What it does.** `folders::sort_a_to_z` puts the folders first, in their order, then the apps in the locale's alphabetical order (L10N-04, `reconcile::alphabetical`). The apps inside each folder are sorted too. Entries that show no cell, such as hidden apps and apps waiting to install, keep their slots (APPS-19, `follow_order`). It returns nothing when the grid is in that order already.
2. **How it is asked for.** Only in edit mode, from a ghost "Sort A–Z" pill beside Done.
   - A dialog asks first: "Sort apps A–Z?" with Sort and Cancel.
   - Sort saves the new order once, and "Apps sorted A–Z" shows with Undo.
   - The message holds for at least 5 s (`UNDO_HOLD`), or longer where the accessibility settings ask.
   - Undo puts the order back from a snapshot taken before the sort (`UndoSort`). When the message goes, the snapshot goes too (`ForgetSortUndo`).
   - Any other save withdraws Undo, so it never puts back an order the user has since changed.
   - A grid already in order says "Apps are already in A–Z order", and there is nothing to undo (`AppsNotice::AlreadySorted`).
3. **Brief messages from Applications** reach the host as notices. Frame slot 182 counts them, and when it changes the host reads `nativeAppsNotice` and words it. The Rust app writes no words (L10N-01).

### Category names (FOLD-07)

4. **Each app's category comes from Android.** `Bridge.launchableApps` sends `ApplicationInfo.category`, or Game for an app flagged `FLAG_IS_GAME`, as a raw number. The app record grows from 9 to 10 fields and is read leniently, so an unknown number is no category (`AppCategory::Undefined`).
5. **A folder the user hasn't named shows its apps' shared category,** worked out when the grid is built (`folders::shared_category`): Games, Music & audio, Video, Photos, Social, News, Maps, Productivity or Accessibility. A folder whose apps share none is "Folder". Only a name the user typed is saved, so the layout's format doesn't change, and a folder's name follows its apps until the user names it.

### Renaming in place

6. **The folder's title is a text field** in the open folder: 19 sp light, at most 24 characters (`MAX_FOLDER_NAME`, down from 64, so a name fits the panel).
   - Done on the keyboard, a tap elsewhere or the folder closing keeps what was typed.
   - An empty name goes back to the category's name, or "Folder".
   - The app menu's "Rename folder" opens the folder with its name ready to type (FOLD-03).
   - The rename dialog, `CancelRename` and `nativeRenameCancelled` are gone.

### The app menu and edit mode

7. **The app menu's order** follows the reference:
   1. the app's shortcuts, at most four, while MeeGone is the default home app (APPS-13), then a divider;
   2. App info;
   3. Move out of folder;
   4. Hide (APPS-19);
   5. Uninstall, in danger, when the app allows it;
   6. Edit applications, or the moves that stand in for a drag (A11Y-05, ADR 0039).
8. **Move out of folder** is offered outside edit mode, for an app in the open folder. The app goes to the end of the grid, the folder closes, and "‹App› moved to the end" says where it went. A folder left with one app turns back into that app (FOLD-06).
9. **A tap on empty space ends edit mode** (`EmptyTapped`), as Done does, but not while a folder, search or a menu is open (APPS-12).

### Running setup again

10. **Settings → About offers "Run setup again"** beside Reset launcher, while Settings works and setup isn't showing (frame slot 184).
    - Everything closes, Settings too, and setup starts at Welcome on a path worked out from what the system says now (ADR 0045).
    - It runs as on a fresh install, and finishing it ends it as the first run did.
    - **Back on Welcome ends it** and saves nothing. On a first run, Back on Welcome does nothing, as before (ADR 0036).
    - **The lock-screen image's step starts as the daily image is:** on only if it is on. A rerun never suggests turning back on what the user turned off.

    It is an action, not an option, so SET-04's count of options doesn't change.

## Amendments to earlier ADRs

| ADR | Change |
|---|---|
| 0013 | The menu's order is decision 7, with Move out of folder (decision 8). |
| 0014, departures | APPS-14 is built (decisions 1 to 3), so that departure is closed. A tap on empty space ends edit mode (decision 9). |
| 0015, departures | FOLD-07 is built (decisions 4 and 5), so that departure is closed. The rename dialog is gone (decision 6). The THEME-06 departure for a name being typed is closed too: the field is part of the folder, which a theme change keeps (ADR 0033). |
| 0016 | No text field has a window of its own now: the folder's title is typed in the home views, as search is. |
| 0033 | The rename dialog that opened again in the new theme is gone. |
| 0036 | Setup can be run again (decision 10). Back on Welcome ends only a rerun. |

## Departures from the SRS (MAINT-05)

| SRS | Here |
|---|---|
| FOLD-07: category names for new folders | The name follows the apps' shared category until the user names the folder, rather than being given once when it is made, so it stays true as apps move in and out. The SRS now says so. |
| FOLD-03: rename a folder | In place, at most 24 characters. The SRS now says so. |
| APPS-14: a 5-second undo | At least 5 s, and longer where the accessibility settings ask for more time to act. The SRS now says so. |

## Consequences

- **Benefits:**
  - **Sorting can't lose an app.** Hidden and waiting apps keep their slots, and Undo restores the order exactly, as a snapshot rather than a second sort.
  - **No layout migration.** Category names are worked out, not saved.
  - **Setup run again is the real setup,** with the real system dialogs and the real switch, so it is also how a user who skipped something finds it again.
  - **Tested without a device:** `apps14_sort_a_to_z_then_undo_restores_the_order`, `fold07_two_games_make_a_games_folder`, `onb01_run_setup_again_from_settings` and the settings and lock-screen image unit tests for Back and the switch.
- **Costs:**
  - **Categories are only as good as the apps say.** Many apps declare none, so many folders stay "Folder".
  - **Undo lasts only as long as the message.** Once it goes, the order before the sort is gone for good.
  - **The app record grew** from 9 to 10 fields, and `PerfProbe`'s copy with it.
