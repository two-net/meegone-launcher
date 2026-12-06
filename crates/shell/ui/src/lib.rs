//! Home shell UI (SRS 4.1). It puts the feature views together, connects each to its state
//! holder through the shell and places content one feature shows inside another (ADR 0002).
//! Only the shell depends on other features (ARCH-03).
//!
//! It also tells the host what to draw for the home views in each frame, as a [`HomeFrame`]:
//! where the carousel's views are, how the view indicator looks, how the content comes back
//! from an app, the home menu, the Applications grid, the pressed icon, the grid's cells as
//! apps come, go and move, a cell's long-press menu, the dragged icon, edit mode, the open
//! folder, search, the Events header, list and a notification's long-press menu, the
//! image-of-the-day card, the image details screen and the image's update status, Recent's
//! cards, the theme chosen and the cross-fade to a new theme, Settings' groups, first-run setup
//! and the home-app banner (ADR 0006 to ADR 0008, ADR 0010, ADR 0012 to ADR 0017, ADR 0019 to
//! ADR 0023, ADR 0031, ADR 0033, ADR 0035, ADR 0036).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

pub use meegone_apps_ui::{
    AppCategory, AppMenuFrame, AppMenuItem, AppsFrame, AppsNotice, Bounds, Cell, CellKey, FolderId,
    GridLayout, Surface, SurfaceCellsFrame,
};
use meegone_apps_ui::{AppsView, HiddenAppsSection};
use meegone_core_ui::motion::{DIALOG_ENTER_SCALE, MENU_ENTER_SCALE, MENU_LEAVE_SCALE, RISE_DP};
use meegone_core_ui::tokens::alpha;
use meegone_core_ui::{Dispatch, Latest, Rgb, Slot, View, tokens};
use meegone_events_ui::EventsView;
pub use meegone_events_ui::{
    EventsListMode, EventsMenuFrame, EventsRow, MediaControl, NotificationMenuItem, NowPlayingCard,
    RowTarget,
};
pub use meegone_lockimage_ui::{
    CardContent, CheckStatus, DailyImage, DetailsContent, PastAction, PastContent,
    PastImageContent, Preview, SetupImageContent, TodayEntry, UpdateStatus,
};
use meegone_lockimage_ui::{
    ImageCard, ImageDetailsScreen, ImageSettingsSection, ImageSetupStep, PastImagesScreen,
};
pub use meegone_recent_ui::{Age, RecentMode, RecentWindow, ShownCard};
use meegone_recent_ui::{RecentSettingsSection, RecentView};
pub use meegone_settings_ui::{
    AccessItem, AccessStatus, HomeTarget, SetupFrame, SetupStep, ThemeChoice,
};
use meegone_settings_ui::{HomeBanner, SettingsView, SetupView};
use meegone_shell_state::SetupMotionState;
pub use meegone_shell_state::{BADGE_ROWS, Failures, Feature, PresenceState, RECENT_ROWS};
use meegone_shell_state::{HomeShell, HomeView, MenuItem, SettingsGroup, ShellIntent};

type Outbox = Rc<RefCell<VecDeque<ShellIntent>>>;

/// The home menu as the host draws it (HOME-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuFrame {
    /// What it offers, in order.
    pub items: &'static [MenuItem],
    /// Where the finger was held, in whole pixels from the home views' top left, or `None` to
    /// centre it, when a screen reader opened it (A11Y-05).
    pub anchor: Option<(i32, i32)>,
}

/// How the Applications grid's cells come, go and move as apps are installed and removed, in
/// ten-thousandths (ANIM-21). Each cell says where it was, so the host knows which values apply
/// to it (ADR 0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridChangeFrame {
    /// The scale of a cell that just joined: 5 000 at first, 10 000 at rest.
    pub appear_scale: u16,
    /// Its opacity: 0 at first, 10 000 at rest.
    pub appear_alpha: u16,
    /// The scale of a cell that left: 10 000 at first, 5 000 at the end.
    pub leave_scale: u16,
    /// Its opacity: 10 000 at first, 0 at the end, when the host drops it.
    pub leave_alpha: u16,
    /// How far every other cell has come from its old place to its new one: 0 at first,
    /// 10 000 at rest.
    pub shift: u16,
}

/// What shows below the Events header (EVT-03, EVT-04, EVT-11, ADR 0020).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventsListFrame {
    pub mode: EventsListMode,
    /// Changes whenever the mode or the rows do: the host then reads the rows again with
    /// [`EventsView::rows`].
    pub revision: u32,
    /// The section header offers Clear: something shown can be cleared (EVT-07).
    pub clearable: bool,
}

/// What Recent shows below its title (REC-02, REC-03, REC-10, ADR 0023).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecentFrame {
    pub mode: RecentMode,
    /// Changes whenever the mode or the cards do: the host then reads the cards again with
    /// [`RecentView::cards`].
    pub revision: u32,
    /// How many cards each row holds (REC-05).
    pub columns: u8,
    /// How many rows of cards one phone screen shows: three, or two for bigger cards (REC-05).
    /// It also says which way screen readers can switch.
    pub rows_per_screen: u8,
    /// Screen readers can switch between more cards and bigger ones (A11Y-05).
    pub density_offered: bool,
    /// The cards' scale in ten-thousandths while two fingers pinch them; 10 000 otherwise
    /// (ANIM-17).
    pub scale: u16,
    /// Where the fingers first met, in whole pixels from the home views' top left: the cards
    /// scale about it.
    pub pivot: (i32, i32),
    /// Changes each time the cards start to reflow from where they are drawn to their places:
    /// after a pinch, whenever the density changes (ANIM-17), and after cards were removed
    /// (ANIM-18).
    pub reflow: u32,
    /// How far that reflow has come, from 0 to 10 000.
    pub reflow_progress: u16,
    /// Close mode and its motion (REC-07, ANIM-12).
    pub close: CloseFrame,
    /// Screen readers can enter close mode (A11Y-05).
    pub close_offered: bool,
    /// Changes each time apps are removed from Recent, so the host confirms it (REC-08,
    /// A11Y-08).
    pub removals: u32,
    /// The last removal was Clear all: the host says Recent was cleared, and that no app was
    /// stopped (REC-01, REC-08).
    pub removed_all: bool,
    /// How far the cards that left each row of the cards the host last read have gone, in
    /// ten-thousandths: they shrink and fade as it grows. 10 000 for a row no card left
    /// (ANIM-18).
    pub leave: [u16; RECENT_ROWS],
    /// The scale a leaving card shrinks to by the time it has gone, in ten-thousandths
    /// (ANIM-18).
    pub leave_scale: u16,
}

/// Recent's close mode as the host draws it (REC-07, ANIM-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseFrame {
    /// Close mode is on: a tap on a ✕ removes its card, a tap on a card does nothing, and Clear
    /// all and the screen-reader actions are offered.
    pub on: bool,
    /// Every card's scale in ten-thousandths: 10 000 out of close mode, 9 200 in it.
    pub scale: u16,
    /// How far into close mode the cards are, from 0 to 10 000. Clear all fades with it.
    pub progress: u16,
    /// The ✕ scale, in ten-thousandths, of each row of cards. 0 while none shows, and a little
    /// over 10 000 as one pops in.
    pub badges: [u16; RECENT_ROWS],
}

/// The dragged icon, as the host draws it above everything (APPS-11, APPS-12, ADR 0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiftFrame {
    /// Where its cell is: the grid, or the open folder.
    pub surface: Surface,
    /// Its cell's place there now, which the host leaves as a gap; `None` once it has gone
    /// into a folder.
    pub cell: Option<usize>,
    /// Where its icon's centre is on screen, in whole pixels from the home views' top left.
    pub x: i32,
    pub y: i32,
    /// Its scale in ten-thousandths of the icon's size: 11 000 while lifted (ANIM-13), springing
    /// to edit mode's 9 200 as it settles, or shrinking into a folder's preview (ANIM-14).
    pub scale: u16,
    /// Its opacity, from 0 to 255: it fades into a folder whose preview is full.
    pub alpha: u8,
    /// The finger has lifted, and it is settling into its cell (ANIM-13).
    pub settling: bool,
    /// The finger has lifted over a folder or an app, and it is going into the folder
    /// (ANIM-14).
    pub merging: bool,
}

/// The icon a dragged app is held over, growing and pulsing (ANIM-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoverFrame {
    /// Its place in the grid's cells.
    pub cell: usize,
    /// Its icon's scale in ten-thousandths.
    pub scale: u16,
}

/// A folder taking in a dropped app (ANIM-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeFrame {
    /// The folder's place in the grid's cells.
    pub cell: usize,
    /// The preview slot the app goes into, left empty until it lands, if the preview has room.
    pub slot: Option<usize>,
    /// The folder was just made: its first app shrinks into slot 0 from full size as well.
    pub formed: bool,
    /// How far it has come, from 0 to 10 000.
    pub progress: u16,
}

/// The open folder's panel (FOLD-04, ANIM-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderFrame {
    /// The folder it shows, while it is open or closing.
    pub folder: FolderId,
    /// It is open, rather than closing: it takes touches.
    pub open: bool,
    /// The folder's place in the grid's cells, which it grows from and shrinks back into, or
    /// `None` if it has none.
    pub cell: Option<usize>,
    /// How far it has grown from the folder's icon, from 0 to 10 000.
    pub progress: u16,
}

/// The search field, and whether its results show (SRCH-01 to SRCH-05, ANIM-16). The results'
/// cells are in [`AppsFrame::results`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SearchFrame {
    /// Search is open, or springing open: the field takes the keyboard (SRCH-01). When it turns
    /// false the keyboard goes and the field empties.
    pub open: bool,
    /// How much of the field's band shows, in whole pixels: 0 hidden, the band's height open,
    /// and a little more while a pull stretches it (ANIM-16). The grid below an empty field
    /// moves down with it.
    pub reveal_px: i32,
    /// A finger is pulling the field, so the content below gets none of the gesture.
    pub pulling: bool,
    /// Something is typed: the results show instead of the grid (SRCH-02).
    pub results_shown: bool,
    /// Nothing matches what is typed: the host says so (SRCH-05)…
    pub nothing_found: bool,
    /// …and offers "Search the web for '…'" if this is set.
    pub web_offered: bool,
    /// Applications offers search, so screen readers can open it with an action (A11Y-05).
    pub offered: bool,
}

/// The folder whose new name the host asks the user for (FOLD-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenameFrame {
    pub folder: FolderId,
    /// Its place in the grid's cells, whose name the dialog starts with.
    pub cell: Option<usize>,
}

/// Edit mode as the host draws it (APPS-12, ANIM-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditFrame {
    /// Edit mode is on: a tap on a ✕ asks to uninstall, a tap on an icon does nothing, and
    /// Done and the screen-reader actions are offered.
    pub on: bool,
    /// Every cell's scale in ten-thousandths: 10 000 out of edit mode, 9 200 in it.
    pub scale: u16,
    /// How far into edit mode the cells are, from 0 to 10 000. Done fades with it.
    pub progress: u16,
    /// The grid's first visible row, which `badges[0]` is for.
    pub first_row: u16,
    /// The ✕ scale, in ten-thousandths, of each visible row from `first_row`; rows further
    /// down take the last one. 0 while none shows, and a little over 10 000 as one pops in.
    pub badges: [u16; BADGE_ROWS],
}

/// Where a card says a feature stopped working, with Restart MeeGone (ARCH-09, ADR 0043). The
/// host owns the cards, so none of the failed feature's own code runs to show them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoppedCards {
    /// Applications: at the bottom of the home views, in the home-app banner's place, while
    /// Applications shows with nothing over it. A tap on its last grid still opens an app.
    pub applications: bool,
    /// Events: at the top of its page, in place of its header and list.
    pub events: bool,
    /// Recent: at the top of its page, in place of its cards.
    pub recent: bool,
    /// The lock-screen image: in Events, where its card was, if it showed when the feature
    /// stopped and Events works.
    pub image_in_events: bool,
    /// The lock-screen image: in Settings, in place of its group.
    pub image_in_settings: bool,
    /// Settings: at the top of its screen, in place of Appearance, Home and Access.
    pub settings: bool,
}

impl StoppedCards {
    /// One bit for each, in the order of the fields, for the host.
    pub fn bits(self) -> u8 {
        [
            self.applications,
            self.events,
            self.recent,
            self.image_in_events,
            self.image_in_settings,
            self.settings,
        ]
        .into_iter()
        .enumerate()
        .fold(0, |bits, (at, on)| bits | u8::from(on) << at)
    }
}

/// What the lock-screen image puts in a frame, all of it its own code (ARCH-09).
#[derive(Default)]
struct ImageParts {
    card_visible: bool,
    image_card: Option<u32>,
    image_details: Option<u32>,
    past_images: Option<u32>,
    image_status: Option<u32>,
    show_image_card: Option<bool>,
    use_mobile_data: Option<bool>,
    image_unavailable: bool,
    daily_image: Option<DailyImage>,
    update_now: Option<bool>,
    image_paused: bool,
    image_may_not_show: bool,
    image_off_actions: bool,
    region: Option<usize>,
    setup_image_switch: Option<DailyImage>,
    setup_image: Option<u32>,
}

/// What the host draws for the home views in one frame (ADR 0006).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeFrame {
    /// How far each view, in [`HomeView::ALL`] order, is drawn from where it fills the screen,
    /// in whole pixels. A view a full width or more away is off screen (HOME-02 to HOME-04).
    pub pages: [i32; 3],
    /// The view indicator's opacity, from 0 to 255 (HOME-09).
    pub indicator_alpha: u8,
    /// The segment the indicator highlights: the view nearest the carousel's position.
    pub indicator_selected: HomeView,
    /// The view on screen, or the one the carousel is settling on, which screen readers
    /// announce (A11Y-08).
    pub current: HomeView,
    /// The home content's scale in ten-thousandths: 10 000 at rest, from 9 400 while it comes
    /// back from an app (ANIM-09).
    pub content_scale: u16,
    /// The home content's opacity, from 0 to 255: 255 at rest (ANIM-09). The background stays
    /// opaque.
    pub content_alpha: u8,
    /// The Applications grid (APPS-01, APPS-02), with an app's long-press menu (APPS-11).
    pub apps: AppsFrame,
    /// The item of the current view under the finger, by its place in the view's cells or the
    /// open folder's (ANIM-10).
    pub pressed: Option<usize>,
    pub pressed_surface: Surface,
    /// The pressed item's icon scale in ten-thousandths: 10 000 at rest, 9 200 held (ANIM-10).
    pub press_scale: u16,
    /// The grid's cells as apps come and go (ANIM-21).
    pub grid_change: GridChangeFrame,
    /// The dragged icon, while one is lifted, settles into its cell or goes into a folder
    /// (APPS-11, APPS-12, ANIM-14).
    pub lifted: Option<LiftFrame>,
    /// The icon a dragged app is held over (ANIM-14).
    pub hover: Option<HoverFrame>,
    /// A folder taking in a dropped app (ANIM-14).
    pub merge: Option<MergeFrame>,
    /// The open folder's panel, while it is open or closing (FOLD-04, ANIM-15).
    pub folder: Option<FolderFrame>,
    /// The folder being renamed (FOLD-03).
    pub renaming: Option<RenameFrame>,
    /// Edit mode and its motion (APPS-12, ANIM-12).
    pub edit: EditFrame,
    /// The search field and its results (SRCH-01, ANIM-16).
    pub search: SearchFrame,
    /// Something is still moving or fading, so the host should draw another frame.
    pub animating: bool,
    /// The home menu, while it is open (HOME-10).
    pub menu: Option<MenuFrame>,
    /// The current view offers the home menu and nothing covers it, so screen readers can open
    /// it with an action (A11Y-05).
    pub menu_offered: bool,
    /// Settings covers the home views.
    pub settings_open: bool,
    /// The group Settings opened at, or `None` for its top.
    pub settings_group: Option<SettingsGroup>,
    /// Settings → Applications → Hidden apps (APPS-19): the list's revision, which changes
    /// whenever its apps do, or `None` while Applications isn't working, so Settings doesn't
    /// offer it (ARCH-09).
    pub hidden_apps: Option<u32>,
    /// The Events header (EVT-01, EVT-02): its revision, which changes whenever its text does,
    /// or `None` while Events isn't working, so it isn't drawn (ARCH-09).
    pub events_header: Option<u32>,
    /// The Now playing card between the Events header and the list (EVT-15, ADR 0051): its
    /// revision, which changes whenever the card does, or `None` while no player shows or
    /// Events isn't working (ARCH-09). The host reads it with [`EventsView::now_playing`].
    pub now_playing: Option<u32>,
    /// What shows below the Events header, or `None` while Events isn't working, so nothing
    /// does (ARCH-09).
    pub events_list: Option<EventsListFrame>,
    /// How far the Events list has come in showing rows that came and went, from 0 to 10 000
    /// (ANIM-20). Each row says where it was, so the host knows which came and which went.
    pub events_change: u16,
    /// A notification's or a group's long-press menu, while it is open over Events (EVT-08).
    /// A failed Events never shows it (ARCH-09).
    pub events_menu: Option<EventsMenuFrame>,
    /// The image-of-the-day card below the notifications (EVT-12): its revision, which changes
    /// whenever what it shows does, or `None` while it isn't shown: the daily image is off or
    /// has no image yet, the card is hidden, or the lock-screen image isn't working (ARCH-09).
    pub image_card: Option<u32>,
    /// How far the card's new thumbnail has faded in over the old one, from 0 to 10 000
    /// (ANIM-22).
    pub image_change: u16,
    /// How far the whole screen has faded from the theme it was drawn in to this frame's, from
    /// 0 to 10 000 (THEME-06, ANIM-19). The host fades a picture of the old screen out over
    /// the new one.
    pub theme_change: u16,
    /// Settings → Appearance → Theme (THEME-01): the theme chosen, or `None` while Settings
    /// isn't working, so it isn't offered (ARCH-09).
    pub theme_choice: Option<ThemeChoice>,
    /// The image details screen covers the home views (WALL-15).
    pub image_details_open: bool,
    /// What the image details screen shows: its revision, which changes whenever that does,
    /// or `None` while the screen isn't open (WALL-15, ADR 0031).
    pub image_details: Option<u32>,
    /// The past week's images cover the home views, over the details screen or Settings
    /// (WALL-17).
    pub past_images_open: bool,
    /// What the past week's screen shows: its revision, which changes whenever that does, or
    /// `None` while the screen isn't open (WALL-17, ADR 0032).
    pub past_images: Option<u32>,
    /// The daily image's status line, in Settings and on the details screen: its revision,
    /// which changes whenever it does, or `None` while the daily image is off or the
    /// lock-screen image isn't working (WALL-16, ARCH-09).
    pub image_status: Option<u32>,
    /// Settings → Lock-screen image → "Show card in Events" (EVT-12): whether it is on, or
    /// `None` while the lock-screen image isn't working, so Settings doesn't offer it
    /// (ARCH-09).
    pub show_image_card: Option<bool>,
    /// Settings → Lock-screen image → "Use mobile data" (WALL-04): whether it is on, or `None`
    /// while the lock-screen image isn't working, so Settings doesn't offer it (ARCH-09).
    pub use_mobile_data: Option<bool>,
    /// Settings → Lock-screen image shows "Daily image unavailable", with Try again: its checks
    /// have failed for 3 days (SRS 7.6, ADR 0029).
    pub image_unavailable: bool,
    /// Settings → Lock-screen image → "Daily lock-screen image": on, off, or unavailable with
    /// its reason (WALL-02, WALL-13); `None` while the lock-screen image isn't working
    /// (ARCH-09).
    pub daily_image: Option<DailyImage>,
    /// Settings → Lock-screen image → "Update now" (WALL-11): offered while the daily image is
    /// on, `Some(true)` while it is on its way.
    pub update_now: Option<bool>,
    /// Settings → Lock-screen image says someone else changed the lock screen, so daily
    /// updates are paused, with Resume (WALL-14, ADR 0030).
    pub image_paused: bool,
    /// Settings → Lock-screen image says the image may not appear on this device's lock
    /// screen (SRS C5, ADR 0030).
    pub image_may_not_show: bool,
    /// Settings → Lock-screen image offers "Reset lock screen to home wallpaper" and the
    /// system's wallpaper settings: the daily image is off (WALL-12).
    pub image_off_actions: bool,
    /// Settings → Recent → Time window (REC-11): the window chosen, or `None` while Recent isn't
    /// working, so Settings doesn't offer it (ARCH-09).
    pub recent_window: Option<RecentWindow>,
    /// What Recent shows, or `None` while Recent isn't working, so nothing does (ARCH-09).
    pub recent: Option<RecentFrame>,
    /// Settings → Home → "Home button opens" (HOME-06): the last view or Applications, or
    /// `None` while Settings isn't working, so it isn't offered (ARCH-09).
    pub home_target: Option<HomeTarget>,
    /// Settings → Home → Wrap-around (HOME-04), or `None` while Settings isn't working.
    pub wrap_around: Option<bool>,
    /// Settings → Access: each item's status, or `None` while Settings isn't working (SET-02).
    pub access: Option<AccessStatus>,
    /// Settings → Lock-screen image → Region: 0 for Automatic, otherwise 1 + the region's place
    /// in [`ImageSettingsSection::regions`], or `None` while the lock-screen image isn't
    /// working (WALL-05, ARCH-09).
    pub region: Option<usize>,
    /// Settings → About offers Reset launcher: every feature it resets works (SET-06).
    pub reset_offered: bool,
    /// Settings → About offers "Run setup again": Settings works and setup isn't showing
    /// (ADR 0047).
    pub setup_again_offered: bool,
    /// First-run setup, while it covers the home views, or `None` (ONB-01, ADR 0036). A failed
    /// Settings ends it (ARCH-09).
    pub setup: Option<SetupFrame>,
    /// The switch of setup's lock-screen image step, while setup shows that step and the
    /// lock-screen image works; otherwise the step offers Continue alone (ARCH-09).
    pub setup_image_switch: Option<DailyImage>,
    /// The revision of what setup's lock-screen image step shows, under the same conditions:
    /// the host reads [`ImageSetupStep::content`] again when it changes (ONB-01).
    pub setup_image: Option<u32>,
    /// The banner that offers to make MeeGone the default home app shows over the home views
    /// (ONB-04).
    pub home_banner: bool,
    /// The host draws the banner: it shows, or is still sliding away (ANIM-30).
    pub banner_drawn: bool,
    /// The features that have stopped working, which the host draws no more (ARCH-09,
    /// ADR 0043).
    pub failed: Failures,
    /// Where a card says a feature stopped working, with Restart MeeGone (ARCH-09, ADR 0043).
    pub stopped: StoppedCards,
    /// The home views' solid background (HOME-11, THEME-04).
    pub background: Rgb,
    /// Menus and Settings (THEME-03).
    pub surface: Rgb,
    /// Text, and the indicator's highlighted segment.
    pub foreground: Rgb,
    /// The indicator's other segments, and secondary text such as section headers.
    pub dim: Rgb,
    /// Hairlines, such as the one beside a section header (SRS 5.3).
    pub divider: Rgb,
    /// The dot on a newly installed app (APPS-07).
    pub accent: Rgb,
    /// The opacity of the black scrim behind an open folder, 0 to 255 (FOLD-04).
    pub scrim: u8,
    /// The colours ADR 0045 adds.
    pub palette: Palette,
    /// The opacity of each view's bar of the indicator, in [`HomeView::ALL`] order, from 0 to
    /// 255: the nearer the view, the brighter (HOME-09, ADR 0045).
    pub indicator_bars: [u8; 3],
    /// What comes and goes over the home views (ADR 0045).
    pub presences: PresenceFrame,
    /// In how many ms an age shown says something else, when the host sends
    /// [`ShellIntent::Tick`], or `None` while no age shows (ADR 0046).
    pub tick_in_ms: Option<u64>,
    /// Setup's track of steps, and setup leaving (ANIM-31, ANIM-32, ADR 0045).
    pub setup_motion: SetupMotionFrame,
    /// How many times setup has finished since MeeGone started: each time, the host says where
    /// the other views are (ONB-01, ADR 0045).
    pub setup_finishes: u16,
}

/// The colours ADR 0045 adds to SRS 5.3's, as the host draws them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub surface_2: Rgb,
    pub on_accent: Rgb,
    pub danger: Rgb,
    pub on_danger: Rgb,
    pub switch_off: Rgb,
    /// The shadow under what floats, and its opacity from 0 to 255.
    pub shadow: (Rgb, u8),
    /// The ring around an icon on its Recent card, and its opacity from 0 to 255.
    pub icon_ring: (Rgb, u8),
    /// The stops of the wordmark's gradient on Welcome, each readable on the background.
    pub wordmark: [Rgb; 3],
}

/// Setup's motion as the host draws it, in thousandths (ANIM-31, ANIM-32, ADR 0045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetupMotionFrame {
    /// Where the track of steps is drawn, in thousandths of a place along setup's path.
    pub track: i32,
    /// Setup's opacity while it leaves, from 1000 to 0, or `None` while it isn't leaving.
    pub leaving: Option<u16>,
    /// Its scale while it leaves, from 1000 up.
    pub scale: u16,
}

impl SetupMotionFrame {
    fn of(state: &SetupMotionState) -> Self {
        let thousandths = |value: f64| (value * 1000.0).round();
        Self {
            track: thousandths(state.track) as i32,
            leaving: state
                .leaving
                .then(|| thousandths(state.alpha.clamp(0.0, 1.0)) as u16),
            scale: thousandths(state.scale.clamp(0.0, 60.0)) as u16,
        }
    }
}

/// How far each thing that comes and goes over the home views has come in, in ten-thousandths:
/// 0 gone, 10 000 all the way in, a little past it where its easing overshoots (ADR 0045). The
/// host draws each while it is above 0 or [`PresenceFrame::shown`] says it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PresenceFrame {
    pub menu: u16,
    pub settings: u16,
    pub details: u16,
    pub past: u16,
    pub dialog: u16,
    pub dialog_scrim: u16,
    pub toast: u16,
    pub edit_pills: u16,
    pub close_pills: u16,
    pub banner: u16,
    /// Which of them show, or are coming, rather than leaving, as bits in the order above from
    /// 1 for the menu: what is leaving takes no touches (ANIM-03).
    pub shown: u16,
    /// The menu's and the dialog card's scale, in ten-thousandths: they grow in and shrink a
    /// little as they leave (ANIM-25, ANIM-27).
    pub menu_scale: u16,
    pub dialog_scale: u16,
    /// How far below its place a pill or a brief message starts and ends, in hundredths of a
    /// dp: the host moves it by this times what is left of its way (ANIM-28, ANIM-29).
    pub rise_centi_dp: u16,
}

impl PresenceFrame {
    fn of(presences: &meegone_shell_state::Presences) -> Self {
        let all = [
            presences.menu,
            presences.settings,
            presences.details,
            presences.past,
            presences.dialog,
            presences.dialog_scrim,
            presences.toast,
            presences.edit_pills,
            presences.close_pills,
            presences.banner,
        ];
        let progress = |presence: PresenceState| scale(presence.progress);
        Self {
            menu: progress(presences.menu),
            settings: progress(presences.settings),
            details: progress(presences.details),
            past: progress(presences.past),
            dialog: progress(presences.dialog),
            dialog_scrim: progress(presences.dialog_scrim),
            toast: progress(presences.toast),
            edit_pills: progress(presences.edit_pills),
            close_pills: progress(presences.close_pills),
            banner: progress(presences.banner),
            shown: all.iter().enumerate().fold(0, |bits, (bit, presence)| {
                bits | u16::from(presence.shown) << bit
            }),
            menu_scale: scale(grown(presences.menu, MENU_ENTER_SCALE, MENU_LEAVE_SCALE)),
            dialog_scale: scale(grown(presences.dialog, DIALOG_ENTER_SCALE, 1.0)),
            rise_centi_dp: (RISE_DP * 100.0).round() as u16,
        }
    }
}

/// The scale of something that grows in from `enter` and shrinks to `leave` as it goes.
fn grown(presence: PresenceState, enter: f64, leave: f64) -> f64 {
    let from = if presence.shown { enter } else { leave };
    from + (1.0 - from) * presence.progress
}

pub struct ShellView {
    outbox: Outbox,
    apps: AppsView,
    events: EventsView,
    recent: RecentView,
    settings: SettingsView,
    hidden_apps: HiddenAppsSection,
    image_card: ImageCard,
    image_details: ImageDetailsScreen,
    past_images: PastImagesScreen,
    image_settings: ImageSettingsSection,
    recent_settings: RecentSettingsSection,
    setup: SetupView,
    image_setup: ImageSetupStep,
    home_banner: HomeBanner,
    /// The image of the day's card showed in Events as of the last frame the lock-screen image
    /// worked, so its stopped card takes its place only then (ADR 0043).
    image_card_shown: bool,
}

impl ShellView {
    pub fn new(shell: &mut HomeShell) -> Self {
        let outbox = Outbox::default();

        // The lock-screen image shows its card in Events, its section in Settings and its own
        // screens, the details and the past week. All read the latest image state, which the
        // shell keeps current.
        let image = Latest::new(shell.lockimage().state());
        shell.subscribe_lockimage({
            let image = image.clone();
            move |state| image.set(Arc::clone(state))
        });

        // The shell keeps a handle on each for the host (ADR 0022, ADR 0031, ADR 0032).
        let image_card = ImageCard::new(image.clone(), dispatch(&outbox, ShellIntent::LockImage));
        let image_details =
            ImageDetailsScreen::new(image.clone(), dispatch(&outbox, ShellIntent::LockImage));
        let past_images =
            PastImagesScreen::new(image.clone(), dispatch(&outbox, ShellIntent::LockImage));
        let image_settings =
            ImageSettingsSection::new(image.clone(), dispatch(&outbox, ShellIntent::LockImage));
        let image_setup = ImageSetupStep::new(image, dispatch(&outbox, ShellIntent::LockImage));

        let mut events = EventsView::new(dispatch(&outbox, ShellIntent::Events));
        events.add_card(Box::new(image_card.clone()));

        // Applications shows its Hidden apps section in Settings (APPS-19). It reads the latest
        // Applications state, which the shell keeps current, and comes before the lock-screen
        // image's, in SET-02's order.
        let apps_state = Latest::new(shell.apps().state());
        shell.subscribe_apps({
            let apps_state = apps_state.clone();
            move |state| apps_state.set(Arc::clone(state))
        });
        let hidden_apps = HiddenAppsSection::new(apps_state, dispatch(&outbox, ShellIntent::Apps));

        // Recent shows its time window in Settings (REC-11), after Applications' group and
        // before the lock-screen image's, in SET-02's order. It reads the latest Recent state,
        // which the shell keeps current.
        let recent_state = Latest::new(shell.recent().state());
        shell.subscribe_recent({
            let recent_state = recent_state.clone();
            move |state| recent_state.set(Arc::clone(state))
        });
        let recent_settings =
            RecentSettingsSection::new(recent_state, dispatch(&outbox, ShellIntent::Recent));

        let mut settings = SettingsView::new(dispatch(&outbox, ShellIntent::Settings));
        settings.add_section(Box::new(hidden_apps.clone()));
        settings.add_section(Box::new(recent_settings.clone()));
        settings.add_section(Box::new(image_settings.clone()));

        // Setup shows the lock-screen image's step as its third (ONB-01, ADR 0036).
        let mut setup = SetupView::new(dispatch(&outbox, ShellIntent::Settings));
        setup.set_image_step(Box::new(image_setup.clone()));

        // Settings and setup offers to make MeeGone the default home app on the home views
        // (ONB-04).
        let settings_state = Latest::new(shell.settings().state());
        shell.subscribe_settings({
            let settings_state = settings_state.clone();
            move |state| settings_state.set(Arc::clone(state))
        });
        let home_banner = HomeBanner::new(settings_state, dispatch(&outbox, ShellIntent::Settings));

        Self {
            apps: AppsView::new(dispatch(&outbox, ShellIntent::Apps)),
            recent: RecentView::new(dispatch(&outbox, ShellIntent::Recent)),
            events,
            settings,
            hidden_apps,
            image_card,
            image_details,
            past_images,
            image_settings,
            recent_settings,
            setup,
            image_setup,
            home_banner,
            image_card_shown: false,
            outbox,
        }
    }

    /// The intents the views sent since the last call, in order, for the shell to apply.
    pub fn take_intents(&self) -> Vec<ShellIntent> {
        self.outbox.borrow_mut().drain(..).collect()
    }

    /// What the host draws for the home views now, in the current theme (THEME-03). The
    /// Applications grid takes on its latest cells.
    pub fn frame(&mut self, shell: &HomeShell) -> HomeFrame {
        let tokens = tokens(shell.theme().state().theme);
        let state = shell.state();
        let apps_state = shell.apps().state();
        let mut apps = self.apps.frame(&apps_state);
        // A failed Applications' last grid follows the user's scrolling, which the shell keeps
        // (ADR 0043).
        if let Some(px) = shell.grid_scroll_px() {
            apps.scroll_px = px.round().clamp(0.0, f64::from(i32::MAX)) as i32;
        }
        // A failed Applications can't close its menu, so the home is never left covered by it
        // (ARCH-09).
        if !state.app_menu_open {
            apps.menu = None;
        }
        let in_grid = |key: &CellKey| self.apps.place_of(Surface::Grid, key);
        let lift = &state.lift;
        let lifted = lift.key.as_ref().map(|key| LiftFrame {
            surface: lift.surface,
            cell: self.apps.place_of(lift.surface, key),
            x: lift.x.round() as i32,
            y: lift.y.round() as i32,
            scale: scale(lift.scale),
            alpha: (lift.alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            settling: lift.settling,
            merging: lift.merging,
        });
        let hover = state.hover.key.as_ref().and_then(|key| {
            Some(HoverFrame {
                cell: in_grid(key)?,
                scale: scale(state.hover.scale),
            })
        });
        let merge = state.merge.folder.and_then(|folder| {
            Some(MergeFrame {
                cell: in_grid(&CellKey::Folder(folder))?,
                slot: state.merge.slot,
                formed: state.merge.formed,
                progress: ten_thousandths(state.merge.progress),
            })
        });
        let folder = state.folder.folder.map(|folder| FolderFrame {
            folder,
            open: state.folder.open && state.folder_open,
            cell: in_grid(&CellKey::Folder(folder)),
            progress: ten_thousandths(state.folder.progress),
        });
        let renaming = state.renaming.map(|folder| RenameFrame {
            folder,
            cell: in_grid(&CellKey::Folder(folder)),
        });
        let mode = &state.mode;
        // A failed Applications never shows search (ARCH-09): the shell's field closes with it.
        let open = state.search.open;
        let search = SearchFrame {
            open,
            reveal_px: state.search.reveal_px.round() as i32,
            pulling: state.search.pulling,
            results_shown: open && apps.has_query,
            nothing_found: open && apps.nothing_found,
            web_offered: open && apps.nothing_found && apps.web_search_offered,
            offered: state.search_offered(),
        };
        // Setup's lock-screen image step, drawn while the lock-screen image works (ARCH-09).
        let image_step = shell
            .settings()
            .state()
            .setup
            .is_some_and(|setup| setup.step == SetupStep::LockScreenImage)
            && shell.setup_shown();
        // Each feature's part of the frame is its own code, so a bug in it stops that feature
        // alone, which then shows nothing but its card (ARCH-09, ADR 0043).
        let events_store = shell.events();
        let (events_header, now_playing, events_list, events_menu) = events_store
            .contain(|| {
                let events = events_store.state();
                let header = self.events.show_header(&events);
                let now_playing = self.events.show_now_playing(&events, tokens);
                let revision = self.events.show_list(&events, tokens);
                let list = EventsListFrame {
                    mode: self.events.mode(),
                    revision,
                    clearable: self.events.clearable(),
                };
                // After the list, so the menu opens at its row among the rows just made.
                let menu = state
                    .events_menu_open
                    .then(|| self.events.menu(&events))
                    .flatten();
                (Some(header), now_playing, Some(list), menu)
            })
            .unwrap_or_default();
        let image = shell.lockimage().contain(|| {
            let card_visible = self.image_card.is_visible();
            let settings = &self.image_settings;
            ImageParts {
                card_visible,
                image_card: card_visible.then(|| self.image_card.revision()),
                // The shell opens the screen only while the lock-screen image works and has an
                // image, and closes it once it hasn't.
                image_details: state
                    .image_details_open
                    .then(|| self.image_details.revision()),
                // Open only while the lock-screen image works and its daily image is on.
                past_images: state.past_images_open.then(|| self.past_images.revision()),
                image_status: settings
                    .update_status()
                    .is_some()
                    .then(|| settings.status_revision()),
                show_image_card: Some(settings.show_card()),
                use_mobile_data: Some(settings.use_mobile_data()),
                image_unavailable: settings.daily_image_unavailable(),
                daily_image: Some(settings.daily_image()),
                update_now: settings.update_now_offered().then(|| settings.updating()),
                image_paused: settings.paused(),
                image_may_not_show: settings.may_not_show(),
                image_off_actions: settings.off_actions_offered(),
                region: Some(settings.region_choice()),
                setup_image_switch: image_step.then(|| self.image_setup.switch()).flatten(),
                setup_image: image_step.then(|| self.image_setup.revision()),
            }
        });
        // Its card in Events gives way to the stopped card only where it showed.
        if let Some(image) = &image {
            self.image_card_shown = image.card_visible;
        }
        let image = image.unwrap_or_default();
        let recent_store = shell.recent();
        let (recent_window, recent) = recent_store
            .contain(|| {
                let revision = self.recent.show_cards(&recent_store.state(), tokens);
                let pinch = &state.pinch;
                let recent = RecentFrame {
                    mode: self.recent.mode(),
                    revision,
                    columns: self.recent.columns(),
                    rows_per_screen: self.recent.rows_per_screen(),
                    density_offered: state.density_offered,
                    scale: pinch_scale(pinch.scale),
                    pivot: (pinch.pivot_x.round() as i32, pinch.pivot_y.round() as i32),
                    reflow: pinch.reflow,
                    reflow_progress: ten_thousandths(pinch.progress),
                    close: CloseFrame {
                        on: state.close.on,
                        scale: scale(state.close.scale),
                        progress: ten_thousandths(state.close.progress),
                        badges: std::array::from_fn(|row| scale(state.close.badges[row])),
                    },
                    close_offered: state.close_offered,
                    removals: recent_store.state().removals,
                    removed_all: recent_store.state().cleared,
                    leave: state.recent_change.leave.map(ten_thousandths),
                    leave_scale: scale(state.recent_change.leave_scale),
                };
                (Some(self.recent_settings.window()), Some(recent))
            })
            .unwrap_or_default();
        let settings_store = shell.settings();
        let (theme_choice, home_target, wrap_around, access, setup) = settings_store
            .contain(|| {
                let settings = settings_store.state();
                (
                    Some(settings.theme),
                    Some(settings.home_target),
                    Some(settings.wrap_around),
                    Some(AccessStatus::of(&settings)),
                    shell
                        .setup_shown()
                        .then(|| SetupFrame::of(&settings))
                        .flatten(),
                )
            })
            .unwrap_or_default();
        let failed = shell.failures();
        let stopped = StoppedCards {
            applications: shell.applications_card_shown(),
            events: failed.contains(Feature::Events),
            recent: failed.contains(Feature::Recent),
            image_in_events: failed.contains(Feature::LockScreenImage)
                && self.image_card_shown
                && !failed.contains(Feature::Events),
            image_in_settings: failed.contains(Feature::LockScreenImage),
            settings: failed.contains(Feature::Settings),
        };
        HomeFrame {
            pages: HomeView::ALL.map(|view| state.page_offset_px(view).round() as i32),
            indicator_alpha: (state.carousel.indicator.clamp(0.0, 1.0) * 255.0).round() as u8,
            indicator_selected: state.nearest_view(),
            current: state.current,
            content_scale: (state.return_home.scale.clamp(0.0, 1.0) * 10_000.0).round() as u16,
            content_alpha: (state.return_home.alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            apps,
            pressed: state.press.item,
            pressed_surface: state.press.surface,
            // A spring back overshoots full size a little.
            press_scale: scale(state.press.scale),
            grid_change: GridChangeFrame {
                appear_scale: ten_thousandths(state.grid_change.appear_scale),
                appear_alpha: ten_thousandths(state.grid_change.appear_alpha),
                leave_scale: ten_thousandths(state.grid_change.leave_scale),
                leave_alpha: ten_thousandths(state.grid_change.leave_alpha),
                shift: ten_thousandths(state.grid_change.shift),
            },
            lifted,
            hover,
            merge,
            folder,
            renaming,
            edit: EditFrame {
                on: mode.on,
                scale: scale(mode.scale),
                progress: ten_thousandths(mode.progress),
                first_row: u16::try_from(mode.first_row).unwrap_or(u16::MAX),
                badges: mode.badges.map(scale),
            },
            search,
            animating: state.carousel.animating
                || state.return_home.animating
                || state.press.animating
                || state.grid_change.animating
                || state.lift.animating
                || mode.animating
                || state.folder.animating
                || state.search.animating
                || state.events_change.animating
                || state.image_change.animating
                || state.theme_change.animating
                || state.pinch.animating
                || state.close.animating
                || state.recent_change.animating
                || state.presences.animating()
                || state.setup_motion.animating,
            menu: state.menu.map(|menu| MenuFrame {
                items: menu.items,
                anchor: menu
                    .anchor
                    .map(|(x, y)| (x.round() as i32, y.round() as i32)),
            }),
            menu_offered: state.menu_offered(),
            settings_open: state.settings_open,
            settings_group: state.settings_group,
            hidden_apps: shell.apps_ready().then(|| self.hidden_apps.revision()),
            events_header,
            now_playing,
            events_list,
            events_change: ten_thousandths(state.events_change.progress),
            events_menu,
            image_card: image.image_card,
            image_change: ten_thousandths(state.image_change.progress),
            theme_change: ten_thousandths(state.theme_change.progress),
            theme_choice,
            image_details_open: state.image_details_open,
            image_details: image.image_details,
            past_images_open: state.past_images_open,
            past_images: image.past_images,
            image_status: image.image_status,
            show_image_card: image.show_image_card,
            use_mobile_data: image.use_mobile_data,
            image_unavailable: image.image_unavailable,
            daily_image: image.daily_image,
            update_now: image.update_now,
            image_paused: image.image_paused,
            image_may_not_show: image.image_may_not_show,
            image_off_actions: image.image_off_actions,
            recent_window,
            recent,
            home_target,
            wrap_around,
            access,
            region: image.region,
            reset_offered: shell.reset_offered(),
            setup_again_offered: shell.setup_again_offered(),
            setup,
            setup_image_switch: image.setup_image_switch,
            setup_image: image.setup_image,
            // It slides out as it stops being offered, but goes at once when something covers
            // its place (ANIM-30).
            home_banner: shell.banner_shown(),
            banner_drawn: shell.banner_drawn(),
            failed,
            stopped,
            background: tokens.background,
            surface: tokens.surface,
            foreground: tokens.text_primary,
            dim: tokens.text_secondary,
            divider: tokens.divider,
            accent: tokens.accent,
            scrim: (u16::from(tokens.scrim_percent.min(100)) * 255 / 100) as u8,
            palette: Palette {
                surface_2: tokens.surface_2,
                on_accent: tokens.on_accent,
                danger: tokens.danger,
                on_danger: tokens.on_danger,
                switch_off: tokens.switch_off,
                shadow: (Rgb::hex(0x000000), alpha(tokens.shadow_percent)),
                icon_ring: (tokens.icon_ring, alpha(tokens.icon_ring_percent)),
                wordmark: tokens.wordmark(),
            },
            indicator_bars: HomeView::ALL.map(|view| {
                let near = (1.0 - state.carousel.distance(state.current, view)).clamp(0.0, 1.0);
                let rest = f64::from(tokens.indicator_rest_percent) / 100.0;
                ((rest + (1.0 - rest) * near) * 255.0).round() as u8
            }),
            presences: PresenceFrame::of(&state.presences),
            tick_in_ms: shell.next_tick_ms(),
            setup_motion: SetupMotionFrame::of(&state.setup_motion),
            setup_finishes: settings_store
                .contain(|| settings_store.state().setup_finishes)
                .unwrap_or_default(),
        }
    }

    /// Draws what is on screen in the current theme (THEME-03). The views' own drawing is the
    /// host's (ADR 0006), so nothing here runs a feature's code that could fail.
    pub fn render(&mut self, shell: &HomeShell) {
        let tokens = tokens(shell.theme().state().theme);
        if shell.setup_shown() {
            self.setup.render(&shell.settings().state(), tokens);
            return;
        }
        if shell.state().past_images_open {
            // The host draws the past week's images from `past_images` (ADR 0032).
            return;
        }
        if shell.state().settings_open {
            self.settings.render(&shell.settings().state(), tokens);
            return;
        }
        if shell.state().image_details_open {
            // The host draws the image details screen from `image_details` (ADR 0031).
            return;
        }
        match shell.state().current {
            HomeView::Events => self.events.render(&shell.events().state(), tokens),
            HomeView::Applications => self.apps.render(&shell.apps().state(), tokens),
            HomeView::Recent => self.recent.render(&shell.recent().state(), tokens),
        }
        self.home_banner.render(tokens);
    }

    pub fn apps(&self) -> &AppsView {
        &self.apps
    }

    pub fn events(&self) -> &EventsView {
        &self.events
    }

    pub fn recent(&self) -> &RecentView {
        &self.recent
    }

    pub fn settings(&self) -> &SettingsView {
        &self.settings
    }

    /// Settings → Applications → Hidden apps (APPS-19). Offered only while
    /// [`HomeFrame::hidden_apps`] is.
    pub fn hidden_apps(&self) -> &HiddenAppsSection {
        &self.hidden_apps
    }

    /// The image-of-the-day card in Events (EVT-12). Shown only while
    /// [`HomeFrame::image_card`] is.
    pub fn image_card(&self) -> &ImageCard {
        &self.image_card
    }

    /// The image details screen (WALL-15). Shown only while [`HomeFrame::image_details`] is.
    pub fn image_details(&self) -> &ImageDetailsScreen {
        &self.image_details
    }

    /// The past week's images (WALL-17). Shown only while [`HomeFrame::past_images`] is.
    pub fn past_images(&self) -> &PastImagesScreen {
        &self.past_images
    }

    /// Settings → Lock-screen image (SET-02). Offered only while
    /// [`HomeFrame::show_image_card`] is.
    pub fn image_settings(&self) -> &ImageSettingsSection {
        &self.image_settings
    }

    /// Settings → Recent → Time window (REC-11). Offered only while
    /// [`HomeFrame::recent_window`] is.
    pub fn recent_settings(&self) -> &RecentSettingsSection {
        &self.recent_settings
    }

    /// First-run setup (ONB-01). Shown only while [`HomeFrame::setup`] is.
    pub fn setup(&self) -> &SetupView {
        &self.setup
    }

    /// Setup's lock-screen image step (ONB-01). Shown only while [`HomeFrame::setup_image`] is.
    pub fn image_setup(&self) -> &ImageSetupStep {
        &self.image_setup
    }

    /// Shown over the home views while [`HomeFrame::home_banner`] is, never over setup,
    /// Settings or a menu (ONB-04).
    pub fn home_banner(&self) -> &HomeBanner {
        &self.home_banner
    }
}

/// A value from 0 to 1 in ten-thousandths.
fn ten_thousandths(value: f64) -> u16 {
    (value.clamp(0.0, 1.0) * 10_000.0).round() as u16
}

/// A scale in ten-thousandths. Springs and pops go a little past their ends.
fn scale(value: f64) -> u16 {
    (value.clamp(0.0, 1.5) * 10_000.0).round() as u16
}

/// A pinch's scale in ten-thousandths: the cards stretch a little past either density's size.
fn pinch_scale(value: f64) -> u16 {
    (value.clamp(0.1, 3.0) * 10_000.0).round() as u16
}

/// A dispatcher that queues a view's intents, wrapped for the shell.
fn dispatch<I: 'static>(outbox: &Outbox, wrap: fn(I) -> ShellIntent) -> Dispatch<I> {
    let outbox = Rc::clone(outbox);
    Dispatch::new(move |intent| outbox.borrow_mut().push_back(wrap(intent)))
}
