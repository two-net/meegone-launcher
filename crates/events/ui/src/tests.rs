use std::cell::RefCell;
use std::rc::Rc;

use meegone_core_ui::tokens::{DARK, LIGHT};
use meegone_events_state::{App, GroupId, MediaPlayback, Notification, NotificationMenu};

use super::*;

fn mail() -> App {
    App {
        id: meegone_events_state::AppId {
            profile: ProfileId(0),
            package: "mail".into(),
            activity: "mail.Inbox".into(),
        },
        label: "Mail".into(),
        sort_key: b"mail".to_vec(),
        search_key: "mail".into(),
        // Too light to read on the light background as it is (THEME-07).
        accent: Rgb::hex(0xFFE082),
        available: true,
        work: false,
        can_uninstall: true,
        installed_at_ms: 0,
        category: Default::default(),
    }
}

fn notification(key: &str, package: &str, posted_at_ms: u64) -> Notification {
    Notification {
        key: key.into(),
        profile: ProfileId(0),
        package: package.into(),
        app_label: package.into(),
        title: "Anna".into(),
        text: "See you at eight".into(),
        posted_at_ms,
        clearable: true,
        ongoing: false,
        summary: false,
        auto_cancel: false,
        actions: Vec::new(),
        media: None,
    }
}

/// A group of `notifications`, newest first, of an app in the grid if `app` is given.
fn group(app: Option<App>, package: &str, notifications: Vec<Notification>) -> NotificationGroup {
    NotificationGroup {
        profile: ProfileId(0),
        package: package.into(),
        label: app.as_ref().map_or(package.into(), |app| app.label.clone()),
        app,
        work: false,
        notifications,
        hidden_summaries: Vec::new(),
    }
}

fn state(access: Access, groups: Vec<NotificationGroup>) -> EventsState {
    EventsState {
        access,
        groups: groups.into(),
        ..EventsState::default()
    }
}

fn view() -> (EventsView, Rc<RefCell<Vec<EventsIntent>>>) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let view = EventsView::new(Dispatch::new({
        let sent = Rc::clone(&sent);
        move |intent| sent.borrow_mut().push(intent)
    }));
    (view, sent)
}

fn packages(view: &EventsView) -> Vec<(&str, Option<usize>)> {
    view.rows()
        .iter()
        .map(|row| (row.package.as_str(), row.from))
        .collect()
}

#[test]
fn without_access_the_explainer_shows_and_with_nothing_the_empty_state() {
    // EVT-03, EVT-11
    let (mut view, _) = view();
    let explainer = view.show_list(&state(Access::Missing, Vec::new()), &LIGHT);
    assert_eq!(view.mode(), EventsListMode::Explainer);
    assert!(view.rows().is_empty());

    let empty = view.show_list(&state(Access::Granted, Vec::new()), &LIGHT);
    assert_eq!(view.mode(), EventsListMode::Empty);
    assert_ne!(empty, explainer);
}

#[test]
fn each_group_shows_its_app_its_count_and_its_newest_notification() {
    // EVT-04, EVT-09
    let (mut view, _) = view();
    let groups = vec![group(
        Some(mail()),
        "mail",
        vec![
            notification("m2", "mail", 20),
            notification("m1", "mail", 10),
        ],
    )];

    view.show_list(&state(Access::Granted, groups), &LIGHT);

    assert_eq!(view.mode(), EventsListMode::List);
    assert_eq!(
        view.rows(),
        [EventsRow {
            from: None,
            notification: false,
            expanded: false,
            profile: ProfileId(0),
            package: "mail".into(),
            activity: Some("mail.Inbox".into()),
            label: "Mail".into(),
            work: false,
            accent: LIGHT.app_marker(Rgb::hex(0xFFE082)),
            label_colour: LIGHT.app_accent_text(Rgb::hex(0xFFE082)),
            count: 2,
            count_ink: ink_on(LIGHT.app_marker(Rgb::hex(0xFFE082))),
            title: "Anna".into(),
            text: "See you at eight".into(),
            age: Age::JustNow,
            // A group of several stands for all of them, so it offers no action (EVT-14).
            actions: Vec::new(),
        }]
    );
}

#[test]
fn each_row_says_how_long_ago_and_moves_on_with_the_clock() {
    // EVT-04, ADR 0046: a group says its newest notification's age, an item row its own.
    const MINUTE: u64 = 60_000;
    let (mut view, _) = view();
    let groups: Arc<[NotificationGroup]> = vec![group(
        Some(mail()),
        "mail",
        vec![
            notification("m2", "mail", 10 * MINUTE),
            notification("m1", "mail", 0),
        ],
    )]
    .into();
    let mut events = EventsState {
        access: Access::Granted,
        groups: Arc::clone(&groups),
        now_ms: 12 * MINUTE,
        ..EventsState::default()
    };
    let first = view.show_list(&events, &LIGHT);
    assert_eq!(view.rows()[0].age, Age::Minutes(2));

    events.expanded = Some(groups[0].id());
    view.show_list(&events, &LIGHT);
    let ages: Vec<Age> = view.rows().iter().map(|row| row.age).collect();
    assert_eq!(ages, [Age::Minutes(2), Age::Minutes(2), Age::Minutes(12)]);

    // The clock ticks: same groups, new ages, a new revision for the host to read.
    events.expanded = None;
    view.show_list(&events, &LIGHT);
    events.now_ms = 75 * MINUTE;
    let later = view.show_list(&events, &LIGHT);
    assert_ne!(later, first);
    assert_eq!(view.rows()[0].age, Age::Hours(1));
    // The same row kept its place, so nothing moves.
    assert_eq!(view.rows()[0].from, Some(0));
}

#[test]
fn the_marker_keeps_its_contrast_in_each_theme_and_is_neutral_without_an_accent() {
    // EVT-09, THEME-07, ADR 0020
    let (mut view, _) = view();
    let state = state(
        Access::Granted,
        vec![
            group(Some(mail()), "mail", vec![notification("m1", "mail", 20)]),
            group(None, "android", vec![notification("s1", "android", 10)]),
        ],
    );

    // ADR 0045: on the card's surface.
    let light = view.show_list(&state, &LIGHT);
    let light_marker = view.rows()[0].accent;
    assert!(light_marker.contrast_ratio(LIGHT.surface) >= 3.0);
    assert!(view.rows()[0].label_colour.contrast_ratio(LIGHT.surface) >= 4.5);
    assert_eq!(view.rows()[1].accent, LIGHT.text_secondary);
    assert_eq!(view.rows()[1].label_colour, LIGHT.text_secondary);
    assert_eq!(view.rows()[1].activity, None);

    let dark = view.show_list(&state, &DARK);
    assert_ne!(dark, light, "a new theme is drawn again");
    assert!(view.rows()[0].accent.contrast_ratio(DARK.surface) >= 3.0);
    assert!(view.rows()[0].label_colour.contrast_ratio(DARK.surface) >= 4.5);
    assert_eq!(view.rows()[1].accent, DARK.text_secondary);
}

#[test]
fn the_revision_changes_only_when_what_shows_does() {
    // EVT-10: the host reads the rows again only when they change.
    let (mut view, _) = view();
    let first = state(
        Access::Granted,
        vec![group(None, "mail", vec![notification("m1", "mail", 10)])],
    );
    let revision = view.show_list(&first, &LIGHT);
    assert_eq!(view.show_list(&first, &LIGHT), revision);
    assert_eq!(view.rows()[0].from, None, "it came in");

    // The same groups, shared anew, after the host read them: the row now says it kept its
    // view, which the host reads once; then nothing changes.
    let same = state(
        Access::Granted,
        vec![group(None, "mail", vec![notification("m1", "mail", 10)])],
    );
    assert_eq!(view.show_list(&same, &LIGHT), revision.wrapping_add(1));
    assert_eq!(view.rows()[0].from, Some(0));
    assert_eq!(view.show_list(&same, &LIGHT), revision.wrapping_add(1));
    let again = state(
        Access::Granted,
        vec![group(None, "mail", vec![notification("m1", "mail", 10)])],
    );
    assert_eq!(view.show_list(&again, &LIGHT), revision.wrapping_add(1));
}

#[test]
fn rows_say_where_they_were_as_groups_come_and_go() {
    // ANIM-20: a new group comes in at the top; the rest keep their views.
    let (mut view, _) = view();
    let mail = |posted_at_ms| group(None, "mail", vec![notification("m1", "mail", posted_at_ms)]);
    let chat =
        |key, posted_at_ms| group(None, "chat", vec![notification(key, "chat", posted_at_ms)]);
    view.show_list(
        &state(Access::Granted, vec![mail(20), chat("c1", 10)]),
        &LIGHT,
    );
    assert_eq!(packages(&view), [("mail", None), ("chat", None)]);

    view.show_list(
        &state(Access::Granted, vec![mail(20), chat("c1", 10)]),
        &LIGHT,
    );
    assert_eq!(packages(&view), [("mail", Some(0)), ("chat", Some(1))]);

    // A newer chat message: chat's old row goes, and a new one comes in at the top.
    view.show_list(
        &state(Access::Granted, vec![chat("c2", 30), mail(20)]),
        &LIGHT,
    );
    assert_eq!(packages(&view), [("chat", None), ("mail", Some(0))]);

    // Chat goes.
    view.show_list(&state(Access::Granted, vec![mail(20)]), &LIGHT);
    assert_eq!(packages(&view), [("mail", Some(1))]);
}

#[test]
fn rows_say_where_they_were_in_what_the_host_last_read() {
    // ANIM-20: two changes can come between the host's reads.
    let (mut view, _) = view();
    let app = |package: &str, posted_at_ms| {
        group(
            None,
            package,
            vec![notification(package, package, posted_at_ms)],
        )
    };
    view.show_list(
        &state(Access::Granted, vec![app("mail", 20), app("chat", 10)]),
        &LIGHT,
    );
    let _read = view.rows();

    // News comes, then mail goes, before the host reads again.
    view.show_list(
        &state(
            Access::Granted,
            vec![app("news", 30), app("mail", 20), app("chat", 10)],
        ),
        &LIGHT,
    );
    view.show_list(
        &state(Access::Granted, vec![app("news", 30), app("chat", 10)]),
        &LIGHT,
    );

    assert_eq!(packages(&view), [("news", None), ("chat", Some(1))]);
}

#[test]
fn a_row_never_prints_what_the_notification_says() {
    // EVT-13
    let (mut view, _) = view();
    view.show_list(
        &state(
            Access::Granted,
            vec![group(None, "chat", vec![notification("c1", "chat", 10)])],
        ),
        &LIGHT,
    );

    let printed = format!("{:?}", view.rows());

    assert!(printed.contains("chat"));
    assert!(!printed.contains("Anna"));
    assert!(!printed.contains("See you at eight"));
}

#[test]
fn allow_asks_for_the_access_screen() {
    // EVT-03
    let (view, sent) = view();

    view.allow_access_tapped();

    assert!(matches!(
        sent.borrow().as_slice(),
        [EventsIntent::OpenAccessSettings]
    ));
}

fn mail_id() -> GroupId {
    GroupId {
        profile: ProfileId(0),
        package: "mail".into(),
    }
}

/// Mail with three notifications, from the grid, and chat with one.
fn mail_and_chat() -> EventsState {
    state(
        Access::Granted,
        vec![
            group(
                Some(mail()),
                "mail",
                vec![
                    notification("m3", "mail", 30),
                    notification("m2", "mail", 20),
                    notification("m1", "mail", 10),
                ],
            ),
            group(None, "chat", vec![notification("c1", "chat", 5)]),
        ],
    )
}

fn expanded(state: &EventsState) -> EventsState {
    EventsState {
        expanded: Some(mail_id()),
        ..state.clone()
    }
}

/// A row's package, whether it is a notification's, whether it is expanded, its count, its title
/// and where it was.
type Kind<'a> = (&'a str, bool, bool, usize, &'a str, Option<usize>);

fn kinds(view: &EventsView) -> Vec<Kind<'_>> {
    view.rows()
        .iter()
        .map(|row| {
            (
                row.package.as_str(),
                row.notification,
                row.expanded,
                row.count,
                row.title.as_str(),
                row.from,
            )
        })
        .collect()
}

#[test]
fn an_expanded_groups_notifications_come_in_below_its_row() {
    // EVT-06, ANIM-20
    let (mut view, _) = view();
    let collapsed = mail_and_chat();
    let first = view.show_list(&collapsed, &LIGHT);
    let _read = view.rows();

    let revision = view.show_list(&expanded(&collapsed), &LIGHT);

    assert_ne!(revision, first, "expanding is drawn again");
    assert_eq!(
        kinds(&view),
        [
            // Only the name and the count while expanded.
            ("mail", false, true, 3, "", Some(0)),
            ("mail", true, false, 1, "Anna", None),
            ("mail", true, false, 1, "Anna", None),
            ("mail", true, false, 1, "Anna", None),
            ("chat", false, false, 1, "Anna", Some(1)),
        ]
    );
    let row = &view.rows()[1];
    assert_eq!(row.label, "Mail");
    assert_eq!(row.accent, LIGHT.app_marker(Rgb::hex(0xFFE082)));
    assert_eq!(row.text, "See you at eight");

    view.show_list(&collapsed, &LIGHT);
    assert_eq!(
        kinds(&view),
        [
            ("mail", false, false, 3, "Anna", Some(0)),
            ("chat", false, false, 1, "Anna", Some(4)),
        ]
    );
}

#[test]
fn a_tapped_row_is_named_by_what_it_stands_for() {
    // EVT-06
    let (mut view, sent) = view();
    let revision = view.show_list(&expanded(&mail_and_chat()), &LIGHT);
    let from = Rect {
        left: 0,
        top: 200,
        right: 1080,
        bottom: 400,
    };

    assert!(view.row_tapped(revision, 2, from));
    assert!(view.row_tapped(revision, 4, Rect::default()));

    let sent = sent.borrow();
    let EventsIntent::Tap { row, from: at } = &sent[0] else {
        panic!("a tap");
    };
    assert_eq!(
        *row,
        RowTarget {
            group: mail_id(),
            notification: Some("m2".into()),
        }
    );
    assert_eq!(*at, Some(from));
    let EventsIntent::Tap { row, from: at } = &sent[1] else {
        panic!("a tap");
    };
    assert_eq!(row.group.package, "chat");
    assert_eq!(row.notification, None);
    assert_eq!(*at, None, "no rect, no growing from it");
}

#[test]
fn a_tap_on_rows_that_changed_since_they_were_drawn_does_nothing() {
    let (mut view, sent) = view();
    let revision = view.show_list(&mail_and_chat(), &LIGHT);
    view.show_list(&expanded(&mail_and_chat()), &LIGHT);

    assert!(!view.row_tapped(revision, 0, Rect::default()));
    assert_eq!(view.row_target(revision, 1), None);
    assert!(sent.borrow().is_empty());
}

#[test]
fn the_menu_opens_at_its_rows_place() {
    // EVT-08
    let (mut view, _) = view();
    let mut state = expanded(&mail_and_chat());
    view.show_list(&state, &LIGHT);
    assert_eq!(view.menu(&state), None);

    state.menu = Some(NotificationMenu {
        target: RowTarget {
            group: mail_id(),
            notification: Some("m1".into()),
        },
        items: vec![
            NotificationMenuItem::Dismiss,
            NotificationMenuItem::NotificationSettings,
        ],
    });
    assert_eq!(
        view.menu(&state),
        Some(EventsMenuFrame {
            dismiss: true,
            row: Some(3),
        })
    );

    // Collapsed, it opens at its group's row.
    state.expanded = None;
    state.menu.as_mut().unwrap().items = vec![NotificationMenuItem::NotificationSettings];
    view.show_list(&state, &LIGHT);
    assert_eq!(
        view.menu(&state),
        Some(EventsMenuFrame {
            dismiss: false,
            row: Some(0),
        })
    );
}

#[test]
fn clear_is_offered_only_while_something_shown_can_be_cleared() {
    // EVT-07
    let (mut view, sent) = view();
    view.show_list(&mail_and_chat(), &LIGHT);
    assert!(view.clearable());

    let stuck = Notification {
        clearable: false,
        ..notification("s1", "android", 10)
    };
    view.show_list(
        &state(Access::Granted, vec![group(None, "android", vec![stuck])]),
        &LIGHT,
    );
    assert!(!view.clearable());

    view.show_list(&state(Access::Missing, Vec::new()), &LIGHT);
    assert!(!view.clearable());

    view.clear_tapped();
    view.menu_item_chosen(NotificationMenuItem::Dismiss);
    assert!(matches!(
        sent.borrow().as_slice(),
        [
            EventsIntent::Clear,
            EventsIntent::ChooseMenuItem(NotificationMenuItem::Dismiss)
        ]
    ));
}

#[test]
fn a_notifications_row_never_prints_what_it_says() {
    // EVT-13
    let (mut view, _) = view();
    view.show_list(&expanded(&mail_and_chat()), &LIGHT);

    let printed = format!("{:?}", view.rows());

    assert!(printed.contains("notification: true"));
    assert!(!printed.contains("Anna"));
    assert!(!printed.contains("See you at eight"));
}

#[test]
fn a_row_that_stands_for_one_notification_offers_its_actions_and_a_tap_acts() {
    // EVT-14, ADR 0046
    let (mut view, sent) = view();
    let with = |key, posted_at_ms, actions: &[&str]| Notification {
        actions: actions.iter().map(|&title| title.to_owned()).collect(),
        ..notification(key, "mail", posted_at_ms)
    };
    let groups: Arc<[NotificationGroup]> = vec![
        group(
            Some(mail()),
            "mail",
            vec![with("m2", 20, &["Archive", "Reply"]), with("m1", 10, &[])],
        ),
        group(None, "chat", vec![with("c1", 5, &["Mark as read"])]),
    ]
    .into();
    let mut events = EventsState {
        access: Access::Granted,
        groups: Arc::clone(&groups),
        ..EventsState::default()
    };

    view.show_list(&events, &LIGHT);
    let offered: Vec<Vec<String>> = view.rows().iter().map(|r| r.actions.clone()).collect();
    assert_eq!(offered, [vec![], vec!["Mark as read".to_owned()]]);

    events.expanded = Some(groups[0].id());
    let revision = view.show_list(&events, &LIGHT);
    let offered: Vec<usize> = view.rows().iter().map(|r| r.actions.len()).collect();
    assert_eq!(offered, [0, 2, 0, 1]);

    let pill = Rect {
        left: 40,
        top: 500,
        right: 160,
        bottom: 548,
    };
    assert!(view.action_tapped(revision, 1, 1, pill));
    assert!(!view.action_tapped(revision, 2, 0, pill), "m1 offers none");
    assert!(!view.action_tapped(revision, 1, 2, pill));
    assert!(!view.action_tapped(revision.wrapping_add(1), 1, 0, pill));
    let sent = sent.borrow();
    assert_eq!(sent.len(), 1);
    let EventsIntent::Act { row, action, from } = &sent[0] else {
        panic!("an action");
    };
    assert_eq!(
        *row,
        RowTarget {
            group: groups[0].id(),
            notification: Some("m2".into()),
        }
    );
    assert_eq!((*action, *from), (1, Some(pill)));
}

/// A player of `app`'s, if given, playing "Northern Lights" by "Aurora Quartet".
fn player(app: Option<App>, key: &str, media: MediaPlayback) -> NowPlaying {
    NowPlaying {
        label: app.as_ref().map_or("music".into(), |app| app.label.clone()),
        app,
        work: false,
        notification: Notification {
            title: "Northern Lights".into(),
            text: "Aurora Quartet".into(),
            clearable: false,
            ongoing: true,
            media: Some(media),
            ..notification(key, "mail", 10)
        },
    }
}

const PLAYING: MediaPlayback = MediaPlayback {
    playing: true,
    can_previous: true,
    can_next: true,
};

fn playing(now_playing: NowPlaying) -> EventsState {
    EventsState {
        now_playing: Some(Arc::new(now_playing)),
        ..state(Access::Granted, Vec::new())
    }
}

#[test]
fn the_now_playing_card_shows_the_player_its_track_and_what_it_offers() {
    // EVT-15, EVT-09
    let (mut view, _) = view();
    assert_eq!(view.show_now_playing(&EventsState::default(), &LIGHT), None);
    assert!(view.now_playing().is_none());

    let shown = view.show_now_playing(
        &playing(player(
            Some(mail()),
            "p1",
            MediaPlayback {
                can_previous: false,
                ..PLAYING
            },
        )),
        &LIGHT,
    );

    assert!(shown.is_some());
    let card = view.now_playing().unwrap();
    assert_eq!(card.key, "p1");
    assert_eq!(card.label, "Mail");
    assert_eq!(card.activity.as_deref(), Some("mail.Inbox"));
    assert_eq!(card.accent, LIGHT.app_marker(mail().accent));
    assert_eq!(card.title, "Northern Lights");
    assert_eq!(card.artist, "Aurora Quartet");
    assert!(card.playing && !card.previous && card.next);
}

#[test]
fn the_card_changes_its_revision_only_when_it_changes() {
    // EVT-15, ANIM-20
    let (mut view, _) = view();
    let state = playing(player(None, "p1", PLAYING));
    let first = view.show_now_playing(&state, &LIGHT);
    assert_eq!(view.show_now_playing(&state, &LIGHT), first);
    let read_again = playing(player(None, "p1", PLAYING));
    assert_eq!(
        view.show_now_playing(&read_again, &LIGHT),
        first,
        "the same card"
    );

    let paused = playing(player(None, "p1", MediaPlayback::default()));
    let second = view.show_now_playing(&paused, &LIGHT);
    assert_ne!(second, first);
    assert!(!view.now_playing().unwrap().playing);

    let dark = view.show_now_playing(&paused, &DARK);
    assert_ne!(dark, second, "the marker is drawn in the theme");
    assert_eq!(view.now_playing().unwrap().accent, DARK.text_secondary);

    assert_eq!(view.show_now_playing(&EventsState::default(), &DARK), None);
}

#[test]
fn tapping_the_card_opens_its_player_while_it_shows_that_player() {
    // EVT-15, ANIM-08
    let (mut view, sent) = view();
    let first = view
        .show_now_playing(&playing(player(None, "p1", PLAYING)), &LIGHT)
        .unwrap();
    let from = Rect {
        left: 16,
        top: 200,
        right: 344,
        bottom: 272,
    };

    // The same player, paused since: still that player.
    view.show_now_playing(
        &playing(player(None, "p1", MediaPlayback::default())),
        &LIGHT,
    );
    assert!(view.now_playing_tapped(first, from));
    assert!(matches!(
        sent.borrow().as_slice(),
        [EventsIntent::OpenPlayer { from: Some(at) }] if *at == from
    ));

    // Another player now: the card that was tapped has gone.
    view.show_now_playing(&playing(player(None, "p2", PLAYING)), &LIGHT);
    assert!(!view.now_playing_tapped(first, from));
    assert!(!view.media_tapped(first, MediaControl::Pause));
    assert_eq!(sent.borrow().len(), 1);
}

#[test]
fn a_quick_second_next_still_counts_after_the_first_changed_the_track() {
    // EVT-15
    let (mut view, sent) = view();
    let first = view
        .show_now_playing(&playing(player(None, "p1", PLAYING)), &LIGHT)
        .unwrap();
    assert!(view.media_tapped(first, MediaControl::Next));

    let mut next_track = player(None, "p1", PLAYING);
    next_track.notification.title = "Polar Night".into();
    view.show_now_playing(&playing(next_track), &LIGHT);
    assert!(view.media_tapped(first, MediaControl::Next));

    assert!(matches!(
        sent.borrow().as_slice(),
        [
            EventsIntent::ControlMedia(MediaControl::Next),
            EventsIntent::ControlMedia(MediaControl::Next)
        ]
    ));
}

#[test]
fn the_cards_buttons_send_only_what_the_player_offers() {
    // EVT-15
    let (mut view, sent) = view();
    let shown = view
        .show_now_playing(
            &playing(player(
                None,
                "p1",
                MediaPlayback {
                    playing: false,
                    can_previous: false,
                    can_next: false,
                },
            )),
            &LIGHT,
        )
        .unwrap();

    assert!(!view.media_tapped(shown, MediaControl::Previous));
    assert!(!view.media_tapped(shown, MediaControl::Next));
    assert!(view.media_tapped(shown, MediaControl::Play));

    assert!(matches!(
        sent.borrow().as_slice(),
        [EventsIntent::ControlMedia(MediaControl::Play)]
    ));
}

#[test]
fn the_card_never_prints_the_track() {
    // EVT-13
    let (mut view, _) = view();
    view.show_now_playing(&playing(player(Some(mail()), "p1", PLAYING)), &LIGHT);

    let printed = format!("{:?}", view.now_playing());

    assert!(printed.contains("Mail"));
    assert!(!printed.contains("Northern Lights"));
    assert!(!printed.contains("Aurora Quartet"));
}
