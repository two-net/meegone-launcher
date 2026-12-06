# ADR 0050: Recent defaults to 2×2

**Status:** Accepted · **Date:** 2026-12-06 · **Issue:** #46

## Context

REC-05 lets the user pinch Recent between three columns, 3×3 on one screen of a typical phone, and two, 2×2, and keeps the choice. Which one a new user sees first was open question Q3, owned by Design, and issue #46 asked it.

ADR 0024 kept three columns until then and left the default as one line to change: the `#[default]` on `RecentDensity`. The default also reaches:
- `Settings::default()`, which a first start and Reset launcher use (SET-06).
- `RecentView`, before Recent's state first reaches it, and `RecentList`'s fields before the first frame.
- The design reference's first visit (ADR 0045).

`Settings.recent_density` has been written to the settings file in every version, whatever its value.

## Decision

1. **Recent shows two columns, 2×2, by default.** Issue #46 settles Q3 that way. `RecentDensity::TwoColumns` is the default, and `Settings::default()` follows it.
2. **Saved choices stay.** The settings file already holds each install's density, so the format doesn't change and nothing migrates. Only a first start and Reset launcher give two columns.
3. **The pinch is unchanged** (ADR 0024, decision 1). Spreading the fingers gives bigger cards, two columns, and bringing them together gives more, three. A new user's first pinch is fingers together, to 3×3, and the screen-reader action first offered is "More cards".
4. **What draws before Rust says otherwise matches.** `RecentList` starts with two columns and two rows on a screen. The design reference's defaults have `recentCols: 2`.

## Amendments to earlier ADRs

| ADR | Change |
|---|---|
| 0023, decision 6 | Each row holds the frame's columns, 2 by default, not 3. |
| 0024, decision 1 | The default is two columns, not three. Q3 is settled. |
| 0024, consequences | AC-13's test starts at two columns and pinches out to three, still there after a restart. The test of pinching back goes to two. |

## Departures from the SRS (MAINT-05)

None. The SRS now says two columns by default (REC-05), AC-13 pinches out from two columns to three, and Q3 is settled.

## Consequences

- **Benefits:**
  - Tested without a device: the default in `Settings::default()`, both densities kept after a restart, Reset giving two columns, and the pinch and the screen-reader path in both directions from the new default.
  - In `tests/acceptance.rs`: AC-13 as the SRS now says it, and Clear all collapsing six cards in three rows within 400 ms (ANIM-18).
- **Costs:**
  - A new user sees four cards on a phone's screen, not nine. The 18 cards Recent can show take up to nine rows, so seeing them all means scrolling more.
  - An install that saved settings before this keeps the density it saved, even if the user never pinched.
  - Not checked on a device yet.
