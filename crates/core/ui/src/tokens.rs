//! Colour tokens (SRS 5.3) and every pairing of them the host draws ([`PAIRINGS`]). Values may
//! change in design review as long as the contrast tests below still pass (A11Y-03).

use meegone_core_state::{Rgb, Theme};

/// The colours of one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tokens {
    /// Home views. True black in Dark (THEME-04).
    pub background: Rgb,
    /// Folders, menus, cards, dialogs and settings.
    pub surface: Rgb,
    pub text_primary: Rgb,
    pub text_secondary: Rgb,
    pub divider: Rgb,
    /// Buttons, switches, links and focus.
    pub accent: Rgb,
    /// Opacity of the black scrim behind folders and dialogs, in percent.
    pub scrim_percent: u8,
    /// A second surface, set into the first: segmented controls' tracks, ghost pills and the
    /// boxes behind glyphs (ADR 0045).
    pub surface_2: Rgb,
    /// Text and glyphs on the accent: filled pills and the tiles behind glyphs.
    pub on_accent: Rgb,
    /// What can't be undone: Uninstall in a menu, and the ✕ that removes (ADR 0045).
    pub danger: Rgb,
    /// The ✕ on its disc.
    pub on_danger: Rgb,
    /// A switch's track when it is off.
    pub switch_off: Rgb,
    /// Opacity of the black shadow under what floats over the page, in percent: menus,
    /// dialogs, the folder panel, pills, the brief message and the banner (ADR 0045).
    pub shadow_percent: u8,
    /// Opacity of the view indicator's other bars, primary text over the background, in
    /// percent: enough for 3:1 against the background (HOME-09, A11Y-03).
    pub indicator_rest_percent: u8,
    /// The ring around an app's icon on its Recent card, white over the app's accent, and its
    /// opacity in percent (REC-04).
    pub icon_ring: Rgb,
    pub icon_ring_percent: u8,
}

pub const DARK: Tokens = Tokens {
    background: Rgb::hex(0x000000),
    surface: Rgb::hex(0x1A1A1A),
    text_primary: Rgb::hex(0xFFFFFF),
    text_secondary: Rgb::hex(0x8C8C8C),
    divider: Rgb::hex(0x2A2A2A),
    accent: Rgb::hex(0x3DA5FF),
    scrim_percent: 60,
    surface_2: Rgb::hex(0x2C2C2E),
    on_accent: Rgb::hex(0x000000),
    // The demo's #E5383B, a shade lighter so it reads on the surface (A11Y-03).
    danger: Rgb::hex(0xE7494C),
    on_danger: Rgb::hex(0xFFFFFF),
    switch_off: Rgb::hex(0x3A3A3C),
    shadow_percent: 70,
    indicator_rest_percent: 36,
    icon_ring: Rgb::hex(0xFFFFFF),
    icon_ring_percent: 85,
};

pub const LIGHT: Tokens = Tokens {
    background: Rgb::hex(0xF2F2F2),
    surface: Rgb::hex(0xFFFFFF),
    text_primary: Rgb::hex(0x000000),
    text_secondary: Rgb::hex(0x5F5F5F),
    divider: Rgb::hex(0xD9D9D9),
    accent: Rgb::hex(0x0066CC),
    scrim_percent: 40,
    surface_2: Rgb::hex(0xE4E4E8),
    on_accent: Rgb::hex(0xFFFFFF),
    // The demo's #E5383B, a shade darker so it reads on the background (A11Y-03).
    danger: Rgb::hex(0xD81B1F),
    on_danger: Rgb::hex(0xFFFFFF),
    switch_off: Rgb::hex(0xC7C7CC),
    shadow_percent: 20,
    indicator_rest_percent: 43,
    icon_ring: Rgb::hex(0xFFFFFF),
    icon_ring_percent: 85,
};

pub fn tokens(theme: Theme) -> &'static Tokens {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

/// The least contrast an app's accent keeps against the home views' background, as a
/// meaningful graphic (THEME-07, A11Y-03).
pub const APP_ACCENT_CONTRAST: f64 = 3.0;

/// MeeGone's own colours, cyan to violet to pink: the launcher icon's background and the
/// gradient of "Gone" in setup's wordmark (ADR 0045).
pub const BRAND: [Rgb; 3] = [Rgb::hex(0x2ED3F0), Rgb::hex(0x7C7CFF), Rgb::hex(0xFF5FA2)];

impl Tokens {
    /// An app's accent as this theme draws it: the colour derived from its icon, made darker or
    /// lighter, keeping its hue, until it has at least 3:1 contrast against the background
    /// (APPS-17, THEME-07). The Recent card fill uses it (REC-04).
    pub fn app_accent(&self, accent: Rgb) -> Rgb {
        accent.with_contrast(self.background, APP_ACCENT_CONTRAST)
    }

    /// An app's accent as the marker of its Events card, which sits on the surface: at least
    /// 3:1 against it (EVT-09, THEME-07, ADR 0045). The stripe and the count's disc use it.
    pub fn app_marker(&self, accent: Rgb) -> Rgb {
        accent.with_contrast(self.surface, APP_ACCENT_CONTRAST)
    }

    /// The stops of the wordmark's gradient on Welcome: [`BRAND`]'s colours, each made darker
    /// or lighter until it has at least 3:1 against the background, as large text needs
    /// (A11Y-03, ADR 0045).
    pub fn wordmark(&self) -> [Rgb; 3] {
        BRAND.map(|stop| stop.with_contrast(self.background, Need::LargeText.ratio()))
    }

    /// An app's accent as text on the surface, such as its name on its Events card: at least
    /// 4.5:1 against it (A11Y-03, ADR 0045).
    pub fn app_accent_text(&self, accent: Rgb) -> Rgb {
        accent.with_contrast(self.surface, Need::Text.ratio())
    }
}

/// Black or white, whichever has more contrast on `colour`: at least 4.58:1 on any colour, so
/// text drawn in it on `colour` always reads (A11Y-03). The count on an Events card's marker
/// uses it.
pub fn ink_on(colour: Rgb) -> Rgb {
    if Rgb::BLACK.contrast_ratio(colour) >= Rgb::WHITE.contrast_ratio(colour) {
        Rgb::BLACK
    } else {
        Rgb::WHITE
    }
}

/// A percentage of opacity as the 0–255 alpha the host draws it at, rounded as the press
/// highlight's test below rounds it.
pub fn alpha(percent: u8) -> u8 {
    ((u16::from(percent.min(100)) * 255 + 50) / 100) as u8
}

/// The opacity, in percent, of the press highlight: the theme's primary text colour over
/// whatever is pressed. The host's ripples draw it as alpha `0x1F` (`SettingsRows.ripple`).
///
/// A press lasts only while the finger is down, over the very text it covers, so only primary
/// text is held to 4.5:1 on it. Secondary and accent text are not (A11Y-03, ADR 0038).
pub const PRESSED_PERCENT: u8 = 12;

/// A colour token, named so a [`Pairing`] can say which colours it puts together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Background,
    Surface,
    TextPrimary,
    TextSecondary,
    Accent,
    Surface2,
    OnAccent,
    Danger,
    OnDanger,
    SwitchOff,
}

impl Tokens {
    /// The colour `ink` names in this theme.
    pub fn ink(&self, ink: Ink) -> Rgb {
        match ink {
            Ink::Background => self.background,
            Ink::Surface => self.surface,
            Ink::TextPrimary => self.text_primary,
            Ink::TextSecondary => self.text_secondary,
            Ink::Accent => self.accent,
            Ink::Surface2 => self.surface_2,
            Ink::OnAccent => self.on_accent,
            Ink::Danger => self.danger,
            Ink::OnDanger => self.on_danger,
            Ink::SwitchOff => self.switch_off,
        }
    }
}

/// How much contrast a pairing needs, as WCAG 2.2 sets it (A11Y-03, R8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Text: 4.5:1.
    Text,
    /// Large text, 18 sp or 14 sp bold: 3:1.
    LargeText,
    /// A graphic that carries meaning, such as a switch, a marker or the ✕: 3:1.
    Graphic,
}

impl Need {
    /// The least contrast ratio it needs.
    pub fn ratio(self) -> f64 {
        match self {
            Need::Text => 4.5,
            Need::LargeText | Need::Graphic => 3.0,
        }
    }
}

/// One way the host puts two token colours together: a foreground drawn on each of the
/// colours it is drawn on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pairing {
    /// What is drawn, in words.
    pub what: &'static str,
    /// The Java classes that draw it.
    pub drawn_by: &'static str,
    pub foreground: Ink,
    pub on: &'static [Ink],
    pub need: Need,
}

const BACKGROUNDS: &[Ink] = &[Ink::Background, Ink::Surface];

/// Every pairing of token colours the host draws, which the tests below hold to its [`Need`] in
/// both themes (A11Y-03). The Java host takes every colour it draws from these tokens, and
/// `tools/arch-check` fails on any other colour in its code (ADR 0038).
///
/// Some colours are left out on purpose:
/// - press highlights, which last only while a finger covers them ([`PRESSED_PERCENT`]);
/// - surfaces against the background, dividers and the rings around folders and the ✕, which
///   only decorate: cards, menus, the search field and folders are known by their text;
/// - disabled rows, drawn at 38 %, which WCAG exempts as inactive; the reason they are
///   disabled is shown in secondary text;
/// - app icons, which their labels identify, and each app's accent, which [`Tokens::app_accent`]
///   holds to [`APP_ACCENT_CONTRAST`] itself.
pub const PAIRINGS: &[Pairing] = &[
    Pairing {
        what: "Labels, titles and body text",
        drawn_by: "AppCell, RecentList, EventsList, EventsHeader, SettingsRows, ImageCard, ImageDetails, PastImages, SetupTrack",
        foreground: Ink::TextPrimary,
        on: BACKGROUNDS,
        need: Need::Text,
    },
    Pairing {
        what: "Section headers, details, ages, notes and the search field's hint",
        drawn_by: "SectionHeader, RecentList, EventsList, SettingsRows, AccessSettings, SearchPanel",
        foreground: Ink::TextSecondary,
        on: BACKGROUNDS,
        need: Need::Text,
    },
    Pairing {
        what: "Text buttons and links: Clear, Clear all, Allow, Search the web, Unhide, Settings' and setup's buttons, the banner's and the dialogs'",
        drawn_by: "EventsList, RecentList, AccessCard, SearchPanel, SettingsRows, HiddenAppsList, ImageDetails, PastImages, HomeBannerView, Dialogs",
        foreground: Ink::Accent,
        on: BACKGROUNDS,
        need: Need::Text,
    },
    Pairing {
        what: "The labels of the pills at the foot of the views, Done, Sort A–Z's neighbour and Clear all, and the brief message's text, each the page colour on primary text (APPS-12, REC-07, ADR 0045)",
        drawn_by: "PillBar, InAppToast",
        foreground: Ink::Background,
        on: &[Ink::TextPrimary],
        need: Need::Text,
    },
    Pairing {
        what: "Text on a second surface: ghost pills, the segments not chosen, Sort A–Z, a dropdown's value and chevron",
        drawn_by: "Pills, PillBar, ChoiceSettings, SettingsRows",
        foreground: Ink::TextPrimary,
        on: &[Ink::Surface2],
        need: Need::Text,
    },
    Pairing {
        what: "Text and glyphs on the accent: filled pills, glyph tiles, a chosen segment's mark",
        drawn_by: "Pills, AccessCard, SetupTrack, SetupHero",
        foreground: Ink::OnAccent,
        on: &[Ink::Accent],
        need: Need::Text,
    },
    Pairing {
        what: "The chosen segment's label on its surface pill, and the chosen region in its list",
        drawn_by: "ChoiceSettings, HomeViews",
        foreground: Ink::Accent,
        on: &[Ink::Surface],
        need: Need::Text,
    },
    Pairing {
        what: "What can't be undone in a menu, Uninstall, its label and glyph (ADR 0045)",
        drawn_by: "MenuCard",
        foreground: Ink::Danger,
        on: &[Ink::Surface],
        need: Need::Text,
    },
    Pairing {
        what: "Menu items' glyphs, the back glyph, the search field's glyph",
        drawn_by: "MenuCard, SheetHeader, SearchPanel",
        foreground: Ink::TextSecondary,
        on: BACKGROUNDS,
        need: Need::Graphic,
    },
    Pairing {
        what: "An unavailable app's label, and its Recent card's label and age (APPS-09)",
        drawn_by: "AppCell, RecentList",
        foreground: Ink::TextSecondary,
        on: &[Ink::Background],
        need: Need::Text,
    },
    Pairing {
        what: "Dialogs' titles, messages and fields, and the list of regions",
        drawn_by: "Dialogs, HomeViews",
        foreground: Ink::TextPrimary,
        on: &[Ink::Surface],
        need: Need::Text,
    },
    Pairing {
        what: "The ✕ on its disc, in edit and close mode (APPS-13, REC-08)",
        drawn_by: "Badge",
        foreground: Ink::OnDanger,
        on: &[Ink::Danger],
        need: Need::Graphic,
    },
    Pairing {
        what: "The ✕'s disc, on the page or a folder's panel",
        drawn_by: "Badge",
        foreground: Ink::Danger,
        on: BACKGROUNDS,
        need: Need::Graphic,
    },
    Pairing {
        what: "A switch's thumb when off, on its track and around it",
        drawn_by: "SettingsRows",
        foreground: Ink::TextSecondary,
        on: &[Ink::SwitchOff, Ink::Background, Ink::Surface],
        need: Need::Graphic,
    },
    Pairing {
        what: "A switch's thumb when on, on its track",
        drawn_by: "SettingsRows",
        foreground: Ink::OnAccent,
        on: &[Ink::Accent],
        need: Need::Graphic,
    },
    Pairing {
        what: "A switch's track when on",
        drawn_by: "SettingsRows",
        foreground: Ink::Accent,
        on: BACKGROUNDS,
        need: Need::Graphic,
    },
    Pairing {
        what: "The focus ring around what a keyboard or a switch has focused (A11Y-06), against what is around it; a halo in the background colour lines it",
        drawn_by: "FocusRing",
        foreground: Ink::Accent,
        on: BACKGROUNDS,
        need: Need::Graphic,
    },
    Pairing {
        what: "The dot on a newly installed app (APPS-07)",
        drawn_by: "AppCell",
        foreground: Ink::Accent,
        on: &[Ink::Background],
        need: Need::Graphic,
    },
    Pairing {
        what: "An unavailable app's dot, and its Recent card's plate (APPS-09)",
        drawn_by: "AppCell, RecentList",
        foreground: Ink::TextSecondary,
        on: &[Ink::Background],
        need: Need::Graphic,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: [Theme; 2] = [Theme::Light, Theme::Dark];

    /// `top` at `percent` opacity over `bottom`, as the screen blends them.
    fn over(top: Rgb, percent: u8, bottom: Rgb) -> Rgb {
        let a = f64::from(percent) / 100.0;
        let mix = |t: u8, b: u8| (f64::from(t) * a + f64::from(b) * (1.0 - a)).round() as u8;
        Rgb {
            r: mix(top.r, bottom.r),
            g: mix(top.g, bottom.g),
            b: mix(top.b, bottom.b),
        }
    }

    #[test]
    fn every_pairing_the_host_draws_has_the_contrast_it_needs_in_both_themes() {
        // A11Y-03, SRS 5.3
        let mut failures = Vec::new();
        for theme in THEMES {
            let t = tokens(theme);
            for pairing in PAIRINGS {
                for &on in pairing.on {
                    let ratio = t.ink(pairing.foreground).contrast_ratio(t.ink(on));
                    if ratio < pairing.need.ratio() {
                        failures.push(format!(
                            "{theme:?}: {} ({:?} on {on:?}, {}) is {ratio:.2}, needs {}",
                            pairing.what,
                            pairing.foreground,
                            pairing.drawn_by,
                            pairing.need.ratio()
                        ));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn every_text_colour_meets_4_5_to_1_on_background_and_surface() {
        // SRS 5.3: "Every text colour shall meet A11Y-03 on both background and surface."
        for ink in [Ink::TextPrimary, Ink::TextSecondary, Ink::Accent] {
            let pairing = PAIRINGS
                .iter()
                .find(|p| p.foreground == ink && p.on == BACKGROUNDS && p.need == Need::Text);
            assert!(pairing.is_some(), "{ink:?} isn't held to 4.5:1 as text");
        }
    }

    #[test]
    fn the_press_highlight_is_the_hosts_alpha_and_keeps_primary_text_readable() {
        // A11Y-03, ADR 0038: SettingsRows.ripple draws text_primary at alpha 0x1F.
        assert_eq!(
            (u16::from(PRESSED_PERCENT) * 255 + 50) / 100,
            0x1F,
            "the host's ripple alpha"
        );
        for theme in THEMES {
            let t = tokens(theme);
            for behind in [t.background, t.surface] {
                let pressed = over(t.text_primary, PRESSED_PERCENT, behind);
                let ratio = t.text_primary.contrast_ratio(pressed);
                assert!(
                    ratio >= 4.5,
                    "{theme:?}: pressed on {behind:?} is {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn pill_labels_stay_readable_while_they_are_pressed() {
        // A11Y-03: a pill's press is the page colour over its primary-text fill (PillBar).
        for theme in THEMES {
            let t = tokens(theme);
            let pressed = over(t.background, PRESSED_PERCENT, t.text_primary);
            let ratio = t.background.contrast_ratio(pressed);
            assert!(ratio >= 4.5, "{theme:?}: a pressed pill is {ratio:.2}");
            for (ink, fill) in [(t.text_primary, t.surface_2), (t.on_accent, t.accent)] {
                let pressed = over(t.text_primary, PRESSED_PERCENT, fill);
                let ratio = ink.contrast_ratio(pressed);
                assert!(ratio >= 4.5, "{theme:?}: {fill:?} pressed is {ratio:.2}");
            }
        }
    }

    #[test]
    fn danger_is_the_demos_red_made_readable() {
        // ADR 0045: the demo's #E5383B, kept to its hue, lightened or darkened to 4.5:1.
        let hue = |c: Rgb| {
            let (r, g, b) = (f64::from(c.r), f64::from(c.g), f64::from(c.b));
            let (max, min) = (r.max(g).max(b), r.min(g).min(b));
            let h = if max == r {
                ((g - b) / (max - min)).rem_euclid(6.0)
            } else if max == g {
                (b - r) / (max - min) + 2.0
            } else {
                (r - g) / (max - min) + 4.0
            };
            h * 60.0
        };
        let demo = hue(Rgb::hex(0xE5383B));
        for theme in THEMES {
            let t = tokens(theme);
            assert!(
                (hue(t.danger) - demo).abs() < 3.0,
                "{theme:?}: {:?}",
                t.danger
            );
            for behind in [t.background, t.surface] {
                let ratio = t.danger.contrast_ratio(behind);
                assert!(
                    ratio >= 4.5,
                    "{theme:?}: danger on {behind:?} is {ratio:.2}"
                );
            }
            assert!(t.on_danger.contrast_ratio(t.danger) >= 3.0);
        }
    }

    #[test]
    fn the_indicators_resting_bars_are_seen_and_told_from_the_current_one() {
        // HOME-09, A11Y-03: every bar is primary text, the others at a lower opacity.
        for theme in THEMES {
            let t = tokens(theme);
            let rest = over(t.text_primary, t.indicator_rest_percent, t.background);
            let seen = rest.contrast_ratio(t.background);
            assert!(seen >= 3.0, "{theme:?}: a resting bar is {seen:.2}");
            let apart = t.text_primary.contrast_ratio(rest);
            assert!(
                apart >= 3.0,
                "{theme:?}: the current bar is {apart:.2} from the rest"
            );
        }
    }

    #[test]
    fn percentages_become_the_alpha_the_host_draws() {
        assert_eq!(alpha(0), 0);
        assert_eq!(alpha(PRESSED_PERCENT), 0x1F);
        assert_eq!(alpha(100), 255);
        assert_eq!(alpha(200), 255);
    }

    #[test]
    fn dark_home_views_are_true_black() {
        // THEME-04
        assert_eq!(DARK.background, Rgb::hex(0x000000));
    }

    #[test]
    fn app_accents_reach_3_to_1_against_the_background_in_both_themes() {
        // THEME-07: white and black icons, and colours a theme's background washes out.
        for theme in THEMES {
            let t = tokens(theme);
            for accent in [0xFFFFFF, 0xF8F8F8, 0xFFEB3B, 0x000000, 0x0A0A0A, 0x1A237E] {
                let drawn = t.app_accent(Rgb::hex(accent));
                let ratio = drawn.contrast_ratio(t.background);
                assert!(
                    ratio >= APP_ACCENT_CONTRAST,
                    "{theme:?}: {accent:06X} is drawn {drawn:?}, {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn the_wordmark_reads_in_both_themes() {
        // A11Y-03, ADR 0045: the wordmark is 52 sp, large text.
        for theme in THEMES {
            let t = tokens(theme);
            for stop in t.wordmark() {
                assert!(stop.contrast_ratio(t.background) >= 3.0);
            }
        }
        assert_eq!(
            DARK.wordmark(),
            BRAND,
            "on the dark background it is as drawn"
        );
    }

    #[test]
    fn an_accent_with_enough_contrast_is_drawn_as_derived() {
        let blue = Rgb::hex(0x1877F2);

        assert_eq!(LIGHT.app_accent(blue), blue);
        assert_eq!(DARK.app_accent(blue), blue);
    }

    #[test]
    fn an_events_card_keeps_its_apps_marker_and_name_readable_on_the_surface() {
        // EVT-09, A11Y-03, ADR 0045: from pale yellow to deep navy, in both themes.
        for accent in [0xFFE082, 0x34A853, 0x1877F2, 0x0B1F3A, 0xFFFFFF, 0x000000].map(Rgb::hex) {
            for theme in THEMES {
                let t = tokens(theme);
                assert!(t.app_marker(accent).contrast_ratio(t.surface) >= 3.0);
                assert!(t.app_accent_text(accent).contrast_ratio(t.surface) >= 4.5);
                let marker = t.app_marker(accent);
                assert!(ink_on(marker).contrast_ratio(marker) >= 4.5);
            }
        }
    }
}
