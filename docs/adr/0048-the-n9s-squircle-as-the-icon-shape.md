# ADR 0048: The N9's squircle as the icon shape

**Status:** Accepted · **Date:** 2026-12-04 · **Branch:** `feat/demo-design`

## Context

ADR 0011 gave every icon one rounded square, with corners at 24 % of its size (APPS-15, SRS 5.2). The N9's icons weren't rounded squares but squircles: their sides curve all the way into the corners, with no straight run. The icons should have the N9's shape.

- Nokia published no geometry for it. The closest well-defined curve is the classic squircle, the superellipse |x|⁴ + |y|⁴ = 1.
- Everything drawn in the icons' shape must change together: the icons, their placeholders, folders, shadows, Recent's ring and the design reference (ADR 0045).
- A shape is geometry drawn in code, not an asset (ADR 0037), so LEGAL-01 and LEGAL-02 allow it. The N9 is named only in the SRS, the ADRs and code comments.

## Decision

1. **The shape is the squircle |x|⁴ + |y|⁴ = 1,** filling the icon's square. It covers about 92.7 % of the square, against 95.1 % for the rounded square.
2. **`AppIcons` holds it, once.**
   - `OUTLINE` is the curve as 144 points, 2.5° apart from its centre, worked out once in a unit square. The straight piece between two points stays within 0.1 px of the curve on a 224 px icon, 56 dp at 4×.
   - `AppIcons.shape(path, left, top, size)` puts it in a caller's `Path`. Each view keeps its own path, so drawing allocates nothing. `shaped` makes a path for each call, as it runs on both the loader's thread and the accent sampler's.
   - `AppIcons.outline` gives a view's outline the same shape, so the platform's shadow follows it: `Outline.setPath` from Android 11, and `setConvexPath` on Android 10, which takes only convex paths, as the squircle is. Should rounding ever make the path seem concave there, the shadow falls back to the rounded square of the squircle's area, 29 % corners, rather than an exception.
   - `CORNER` is gone, and nothing draws an icon's shape with `drawRoundRect`.
3. **Everything in the icons' shape takes it:**
   - `AppIcons.shaped`: an adaptive icon's layers, and a legacy icon's white plate, are painted through it (APPS-15).
   - `AppCell`: the placeholder until an icon loads, a folder's plate and its ring, and an empty preview slot (FOLD-02).
   - `DragShadow`: the dragged icon's shadow (APPS-11).
   - Recent's `IconView`: the ring's tile and its shadow (ADR 0045). The tile is the squircle 2.5 dp past the icon on each side, so the ring is about 3 dp at the corners.
   - `SetupHero`: the app tiles in Welcome's picture of Applications (ONB-01).
4. **Adaptive icons still fit.** The squircle is narrowest along the axes, where it reaches the edges of the 72 dp it shows, so the 66 dp safe zone is never cut, as before.
5. **The design reference matches** (ADR 0045).
   - It draws the same curve as a CSS mask on every app icon, because only Chromium draws `corner-shape: squircle`.
   - A mask cuts off box-shadows, so the icon's layers carry what they drew: `::before` is the fill (and Recent's ring), `::after` the rims (or the folder's ring), and the drop shadow is a filter, which follows the shape.
   - An app's window grows from, and shrinks back to, corners of 29 %: the rounded square with the squircle's area.

## Amendments to earlier ADRs

| ADR | Change |
|---|---|
| 0011, decision 1 | Every icon is the squircle (decision 1), not a rounded square with 24 % corners. `CORNER` is gone: `AppIcons.shape` and `AppIcons.outline` give the shape. The mask is still painted through a `BitmapShader`. |
| 0015 | A folder's plate, its ring and its empty slots are squircles. |
| 0045 | Recent's ring is a squircle tile. The reference's icons are squircles (decision 5). |

## Departures from the SRS (MAINT-05)

| SRS | Here |
|---|---|
| 5.2: icons are rounded squares with corners at about 24 % of their size | Squircles, \|x\|⁴ + \|y\|⁴ = 1, the N9's shape. The SRS now says so, and APPS-15 names the squircle. |

## Consequences

- **Benefits:**
  - The icons have the N9's shape.
  - One definition: every icon, placeholder, folder and shadow takes the shape from `AppIcons`, so they can't drift apart.
  - A loaded icon costs the same to draw as before: it is shaped once, into its bitmap.
- **Costs:**
  - A placeholder, a folder's plate or an empty slot is a 144-point path rather than a rounded rect, so it costs a little more to draw.
  - The squircle covers a little less of the square, so a little more of an adaptive icon's corners is cut away. An accent that came from those corners can shift.
  - Nothing tests the shape without a device, as there are no Java tests (ADR 0011). It was compiled and linted, but not yet seen on a device.
