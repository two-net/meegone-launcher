# ADR 0049: The design reference on GitHub Pages

**Status:** Accepted · **Date:** 2026-12-04 · **Branch:** `main`

## Context

ADR 0045 kept the design reference, an HTML prototype of MeeGone, beside the code but out of the repository, because its fine print named third parties. It is now to be the repository's GitHub Pages site, so anyone can try MeeGone in a browser.

A public page is held to the same rules as the store listing (LEGAL-01, ADR 0037). As it was, the prototype called itself a "Nokia N9-style home", said it was "inspired by the Nokia N9", and named Nokia and Microsoft in a statement other than LEGAL-05's.

## Decision

1. **The design reference is `index.html`,** at the repository's root. GitHub Pages serves it from `main`, at the root. `.nojekyll` has Pages serve the files as they are, rather than build the Markdown with Jekyll.
2. **Its text keeps to ADR 0037:**
   - The N9 isn't named. The panel's tagline and Welcome's second line say "A calm home screen for Android".
   - Nokia and Microsoft appear only in LEGAL-05's statement, word for word: in the panel's fine print and in About.
   - Bing is named only as the image's source, as the app names it (LEGAL-03). The switch is "Daily lock-screen image", as in the app.
   - Its comments keep to it too, as the page's source is public.
3. **CI checks it.** `the_public_demo_has_no_third_party_marks` runs `mark_violations` over the whole file and asks for LEGAL-05's statement. It failed on the page as it was, naming Nokia, Microsoft and N9, and passed once the text above changed.
4. **It stays offline.** The page makes no network requests and keeps its state in the browser's local storage only.

## Amendments to earlier ADRs

| ADR | Change |
|---|---|
| 0045 | The design reference is in the repository, as `index.html`, and public (decision 1). Its marks are checked in CI (decision 3); its look is still checked only by eye. |
| 0037 | The public demo is held to the store listing's rules, and checked as they are (decisions 2 and 3). |

## Consequences

- **Benefits:**
  - Anyone can try MeeGone in a browser, without a phone.
  - The design reference is versioned with the code it describes, so a change to both, such as ADR 0048's, is reviewed and published together.
- **Costs:**
  - Every change to `index.html` is public as soon as it reaches `main`.
  - Its text must keep to ADR 0037 from now on: CI fails a change that names the N9 again.
