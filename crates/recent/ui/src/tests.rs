use std::cell::RefCell;
use std::rc::Rc;

use meegone_core_state::{App, Problem, ProfileId};
use meegone_core_ui::tokens::{DARK, LIGHT};

use super::*;

fn app(package: &str, label: &str) -> App {
    App {
        id: AppId {
            profile: ProfileId(0),
            package: package.into(),
            activity: format!("{package}.Main"),
        },
        label: label.into(),
        sort_key: label.to_lowercase().into_bytes(),
        search_key: label.to_lowercase(),
        // Too light to read on the light background as it is (THEME-07).
        accent: Rgb::hex(0xFFE082),
        available: true,
        work: false,
        can_uninstall: true,
        installed_at_ms: 0,
        category: Default::default(),
    }
}

fn card(package: &str, label: &str, age: Age) -> RecentCard {
    RecentCard {
        app: app(package, label),
        last_used_ms: 0,
        age,
    }
}

fn state(access: Access, cards: Vec<RecentCard>) -> RecentState {
    RecentState {
        access,
        cards,
        ..RecentState::default()
    }
}

fn mail_and_maps() -> RecentState {
    state(
        Access::Granted,
        vec![
            card("mail", "Mail", Age::Minutes(5)),
            card("maps", "Maps", Age::Hours(2)),
        ],
    )
}

fn view() -> (RecentView, Rc<RefCell<Vec<RecentIntent>>>) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let view = RecentView::new(Dispatch::new({
        let sent = Rc::clone(&sent);
        move |intent| sent.borrow_mut().push(intent)
    }));
    (view, sent)
}

fn labels(view: &RecentView) -> Vec<&str> {
    view.cards()
        .iter()
        .map(|card| card.label.as_str())
        .collect()
}

const CARD: Rect = Rect {
    left: 48,
    top: 300,
    right: 368,
    bottom: 900,
};

#[test]
fn without_access_recent_explains_and_shows_no_cards() {
    // REC-02: no placeholder data.
    let (mut view, _) = view();
    let mut missing = mail_and_maps();
    missing.access = Access::Missing;

    view.show_cards(&missing, &LIGHT);

    assert_eq!(view.mode(), RecentMode::Explainer);
    assert!(view.cards().is_empty());
}

#[test]
fn with_access_and_nothing_used_recent_says_so() {
    // REC-10
    let (mut view, _) = view();

    view.show_cards(&state(Access::Granted, Vec::new()), &LIGHT);

    assert_eq!(view.mode(), RecentMode::Empty);
    assert!(view.cards().is_empty());
}

#[test]
fn the_cards_show_in_order_with_their_label_and_age() {
    // REC-03, REC-04
    let (mut view, _) = view();
    let mut recent = mail_and_maps();
    recent.cards[1].app.work = true;
    recent.cards[1].app.available = false;

    view.show_cards(&recent, &LIGHT);

    assert_eq!(view.mode(), RecentMode::Cards);
    assert_eq!(
        view.cards(),
        [
            ShownCard {
                from: None,
                app: recent.cards[0].app.id.clone(),
                label: "Mail".into(),
                work: false,
                available: true,
                fill: LIGHT.app_accent(Rgb::hex(0xFFE082)),
                age: Age::Minutes(5),
            },
            ShownCard {
                from: None,
                app: recent.cards[1].app.id.clone(),
                label: "Maps".into(),
                work: true,
                available: false,
                fill: LIGHT.app_accent(Rgb::hex(0xFFE082)),
                age: Age::Hours(2),
            },
        ]
    );
}

#[test]
fn a_cards_fill_is_its_apps_accent_readable_in_each_theme() {
    // REC-04, APPS-17, THEME-07
    let (mut view, _) = view();
    let recent = mail_and_maps();

    view.show_cards(&recent, &LIGHT);
    let light = view.cards()[0].fill;
    view.show_cards(&recent, &DARK);
    let dark = view.cards()[0].fill;

    assert_eq!(light, LIGHT.app_accent(Rgb::hex(0xFFE082)));
    assert_eq!(dark, DARK.app_accent(Rgb::hex(0xFFE082)));
    assert_ne!(light, dark);
    assert!(light.contrast_ratio(LIGHT.background) >= 3.0);
}

#[test]
fn the_revision_changes_only_when_what_shows_does() {
    let (mut view, _) = view();
    let recent = mail_and_maps();

    let first = view.show_cards(&recent, &LIGHT);
    assert_eq!(view.show_cards(&recent, &LIGHT), first);

    // A problem or close mode shows nothing new here.
    let mut troubled = recent.clone();
    troubled.problem = Some(Problem::AppUnavailable);
    troubled.close_mode = true;
    assert_eq!(view.show_cards(&troubled, &LIGHT), first);

    let mut older = recent.clone();
    older.cards[0].age = Age::Minutes(6);
    let second = view.show_cards(&older, &LIGHT);
    assert_ne!(second, first);

    let third = view.show_cards(&older, &DARK);
    assert_ne!(third, second);

    let mut swapped = older.clone();
    swapped.cards.reverse();
    let fourth = view.show_cards(&swapped, &DARK);
    assert_ne!(fourth, third);
    assert_eq!(labels(&view), ["Maps", "Mail"]);

    let mut missing = swapped;
    missing.access = Access::Missing;
    assert_ne!(view.show_cards(&missing, &DARK), fourth);
}

#[test]
fn a_tapped_card_opens_its_app_from_the_card() {
    // REC-06, ANIM-08
    let (mut view, sent) = view();
    let recent = mail_and_maps();
    let revision = view.show_cards(&recent, &LIGHT);

    assert!(view.card_tapped(revision, 1, CARD));
    assert!(view.card_tapped(revision, 0, Rect::default()));

    let sent = sent.borrow();
    let RecentIntent::Launch { app, from } = &sent[0] else {
        panic!("a launch");
    };
    assert_eq!(*app, recent.cards[1].app.id);
    assert_eq!(*from, Some(CARD));
    let RecentIntent::Launch { app, from } = &sent[1] else {
        panic!("a launch");
    };
    assert_eq!(*app, recent.cards[0].app.id);
    assert_eq!(*from, None, "no rect, no growing from it");
}

#[test]
fn a_tap_on_cards_that_changed_since_they_were_drawn_does_nothing() {
    let (mut view, sent) = view();
    let mut recent = mail_and_maps();
    let revision = view.show_cards(&recent, &LIGHT);
    recent.cards.reverse();
    view.show_cards(&recent, &LIGHT);

    assert!(!view.card_tapped(revision, 0, CARD));
    assert!(!view.card_tapped(revision.wrapping_add(1), 2, CARD));
    assert!(sent.borrow().is_empty());
}

#[test]
fn the_columns_follow_the_density() {
    // REC-05: two columns by default (#46).
    let (mut view, _) = view();
    let mut recent = mail_and_maps();
    assert_eq!(view.columns(), 2);

    recent.density = RecentDensity::ThreeColumns;
    let revision = view.show_cards(&recent, &LIGHT);
    assert_eq!(view.columns(), 3);

    recent.density = RecentDensity::TwoColumns;
    assert_eq!(view.show_cards(&recent, &LIGHT), revision);
    assert_eq!(view.columns(), 2);
    assert_eq!(view.density(), RecentDensity::TwoColumns);
    assert_eq!(view.rows_per_screen(), 2);
}

#[test]
fn a_large_screen_adds_columns_to_both_densities() {
    // REC-05
    let (mut view, _) = view();
    let mut recent = mail_and_maps();
    recent.width_dp = 1_000.0;

    view.show_cards(&recent, &LIGHT);
    assert_eq!(view.columns(), 4);

    recent.density = RecentDensity::ThreeColumns;
    view.show_cards(&recent, &LIGHT);
    assert_eq!(view.columns(), 6);
    assert_eq!(view.rows_per_screen(), 3);
}

#[test]
fn the_host_says_how_wide_the_cards_are_in_dp() {
    // REC-05
    let (view, sent) = view();

    view.laid_out(990.0, 2.75);
    view.laid_out(0.0, 2.75);
    view.laid_out(990.0, 0.0);

    let sent = sent.borrow();
    assert_eq!(sent.len(), 1, "nothing until the size is known");
    assert!(matches!(sent[0], RecentIntent::Layout { width_dp } if width_dp == 360.0));
}

#[test]
fn a_screen_reader_chooses_the_density_without_a_pinch() {
    // A11Y-05
    let (view, sent) = view();

    view.density_chosen(RecentDensity::ThreeColumns);

    assert!(matches!(
        sent.borrow()[..],
        [RecentIntent::SetDensity(RecentDensity::ThreeColumns)]
    ));
}

#[test]
fn allow_asks_for_usage_access() {
    // REC-02
    let (view, sent) = view();

    view.allow_access_tapped();

    assert!(matches!(
        sent.borrow()[..],
        [RecentIntent::OpenAccessSettings]
    ));
}

fn froms(view: &RecentView) -> Vec<Option<usize>> {
    view.cards().iter().map(|card| card.from).collect()
}

#[test]
fn each_card_says_where_it_was_in_the_cards_last_read() {
    // ANIM-18: the host keeps the views of cards that stay, and shrinks away those that went.
    let (mut view, _) = view();
    let mut recent = state(
        Access::Granted,
        vec![
            card("mail", "Mail", Age::JustNow),
            card("maps", "Maps", Age::JustNow),
            card("music", "Music", Age::JustNow),
        ],
    );
    view.show_cards(&recent, &LIGHT);
    assert_eq!(froms(&view), [None, None, None]);

    // Two revisions before the host reads again: places are in the cards it last read.
    recent.cards.remove(1);
    view.show_cards(&recent, &LIGHT);
    recent.cards.insert(0, card("chat", "Chat", Age::JustNow));
    view.show_cards(&recent, &LIGHT);
    assert_eq!(froms(&view), [None, Some(0), Some(2)]);

    recent.cards.remove(0);
    view.show_cards(&recent, &LIGHT);
    assert_eq!(froms(&view), [Some(1), Some(2)]);
}

#[test]
fn a_badge_removes_its_card_from_recent() {
    // REC-08
    let (mut view, sent) = view();
    let recent = mail_and_maps();
    let revision = view.show_cards(&recent, &LIGHT);

    assert!(view.badge_tapped(revision, 1));
    assert!(!view.badge_tapped(revision, 2));
    assert!(!view.badge_tapped(revision.wrapping_add(1), 0));

    let sent = sent.borrow();
    assert_eq!(sent.len(), 1);
    assert!(matches!(&sent[0], RecentIntent::Remove(app) if *app == recent.cards[1].app.id));
}

#[test]
fn close_mode_is_entered_left_and_cleared_without_a_gesture() {
    // REC-07, REC-08, A11Y-05
    let (view, sent) = view();

    view.close_mode_requested();
    view.clear_all_tapped();
    view.empty_tapped();

    assert!(matches!(
        sent.borrow()[..],
        [
            RecentIntent::EnterCloseMode,
            RecentIntent::ClearAll,
            RecentIntent::ExitCloseMode
        ]
    ));
}

#[test]
fn the_settings_section_shows_the_latest_window_and_sends_a_choice() {
    // REC-11, SET-03
    let latest = Latest::new(std::sync::Arc::new(RecentState::default()));
    let sent = Rc::new(RefCell::new(Vec::new()));
    let section = RecentSettingsSection::new(
        latest.clone(),
        Dispatch::new({
            let sent = Rc::clone(&sent);
            move |intent| sent.borrow_mut().push(intent)
        }),
    );
    assert_eq!(section.window(), RecentWindow::TwentyFourHours);

    section.window_chosen(RecentWindow::ThreeDays);
    assert!(matches!(
        sent.borrow().as_slice(),
        [RecentIntent::SetWindow(RecentWindow::ThreeDays)]
    ));

    latest.set(std::sync::Arc::new(RecentState {
        window: RecentWindow::ThreeDays,
        ..RecentState::default()
    }));
    assert_eq!(section.window(), RecentWindow::ThreeDays);
}
