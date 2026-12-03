package io.github.twonet.meegone;

import android.content.Context;
import android.content.res.Resources;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.LinearGradient;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Handler;
import android.os.Looper;
import android.text.Layout;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.TextPaint;
import android.text.style.CharacterStyle;
import android.text.style.StyleSpan;
import android.text.style.TypefaceSpan;
import android.text.style.UpdateAppearance;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.Switch;
import android.widget.TextView;
import java.util.Arrays;

/**
 * First-run setup (ONB-01, ADR 0036, ADR 0045). It covers the home views, in their background
 * colour, until it is finished: its steps lie side by side on a track, one screen wide each, and
 * the track slides from one to the next as the frame says (ANIM-31), with a dot for each step at
 * the top:
 *
 * <ol>
 *   <li>Welcome: a still picture of the three views, the wordmark, what MeeGone is, and Get
 *       started;
 *   <li>making MeeGone the default home app with the system's dialog, with Set as default home
 *       app and Not now (HOME-01);
 *   <li>the daily lock-screen image: today's image in a phone's frame, with the time over it as
 *       on a lock screen, its title and attribution (LEGAL-03), the switch, on until the user
 *       turns it off, Region, and Continue, which is what applies the switch (WALL-02);
 *   <li>notification access for Events and usage access for Recent, each on a card after one
 *       plain sentence saying what is read and why, with Allow and Not now (ONB-02).
 * </ol>
 *
 * <p>Only the steps on this run's path are laid out, in its order. It never asks about the theme
 * (ONB-05). The Rust app decides which step shows and moves on, skipping what is already done;
 * Back returns to the step before. Each step is a pane titled with its name and place, such as
 * "Welcome to MeeGone. Step 1 of 4", so screen readers announce it; only the step shown is
 * there for them and for a keyboard once the track rests. Each scrolls, so nothing overlaps at
 * large text sizes (A11Y-04). Every text the feed sent is set as plain text (SEC-02).
 *
 * <p>When setup ends it fades out, growing, as the frame says, while touches already go to the
 * home views under it (ANIM-32).
 */
final class SetupTrack extends Layer {
    // The steps, as setup_step_code in src/android.rs numbers them; -1 while none shows.
    static final int WELCOME = 0;
    static final int DEFAULT_HOME = 1;
    static final int LOCK_SCREEN_IMAGE = 2;
    static final int ACCESS = 3;
    private static final int STEPS = 4;
    // The image step's switch, as the frame's slot 152 gives it.
    static final int SWITCH_OFF = 0;
    static final int SWITCH_ON = 1;
    static final int SWITCH_UNAVAILABLE = 2;
    // The accesses put off with Not now, as bits of the frame's slot 151.
    static final int NOTIFICATIONS_PUT_OFF = 1;
    static final int USAGE_PUT_OFF = 2;
    // The fields of nativeSetupImage, mirrored in src/android.rs.
    private static final int TITLE = 0;
    private static final int ATTRIBUTION = 1;
    private static final int PREVIEW = 2;
    private static final int LOADING = 3;
    private static final int CLOCK = 4;
    private static final int IMAGE_FIELDS = 5;
    private static final String SET = "1";
    /** The access items on the last step, numbered as {@link AccessSettings} numbers them. */
    private static final int[] ACCESS_ITEMS = {AccessSettings.NOTIFICATIONS, AccessSettings.USAGE};
    private static final int[] ACCESS_TITLES = {
        R.string.access_notifications, R.string.access_usage,
    };
    private static final int[] ACCESS_WHY = {
        R.string.setup_notifications_why, R.string.setup_usage_why,
    };
    private static final int[] ACCESS_GLYPHS = {R.drawable.glyph_bell, R.drawable.glyph_clock};
    private static final int[] STEP_TITLES = {
        R.string.setup_welcome_title, R.string.setup_default_home_title, R.string.daily_image,
        R.string.setup_access_title,
    };

    /** A step's title, light, and its body (ADR 0045). */
    private static final float TITLE_SP = 27f;
    private static final float BODY_SP = 15f;
    private static final float LEAD_SP = 17f;
    private static final int LIGHT = 300;
    private static final int SEMIBOLD = 600;
    /** A step's sides, its top below the dots, and its foot. */
    private static final float SIDE_DP = 26f;
    private static final float TOP_DP = 70f;
    private static final float FOOT_DP = 32f;
    private static final float DOTS_TOP_DP = 46f;
    private static final float DOT_DP = 7f;
    private static final float GAP_DP = 16f;
    /** How faint a dot away from its step is, and how much the step's own grows. */
    private static final float DOT_REST_ALPHA = 0.2f;
    private static final float DOT_ON_ALPHA = 0.8f;
    private static final float DOT_ON_SCALE = 1.2f;
    /** The default-home step's tile. */
    private static final float TILE_DP = 64f;
    /** The phone's frame around today's image, its ring, and the clock over it. */
    private static final float PHONE_WIDTH_DP = 132f;
    private static final float PHONE_HEIGHT_DP = 250f;
    private static final float PHONE_CORNER_DP = 20f;
    private static final float PHONE_RING_DP = 5f;
    private static final float CLOCK_SP = 30f;
    private static final int THIN = 200;
    /** How dark the top of the image is under the clock, fading out by 40 % of its height. */
    private static final float CLOCK_SHADE = 0.3f;
    /** An access's card, its glyph's box and the glyph. */
    private static final float CARD_CORNER_DP = 16f;
    private static final float GLYPH_BOX_DP = 40f;
    private static final float GLYPH_DP = 22f;

    /** What the user did here. */
    interface Listener {
        /** Get started on Welcome, or Continue on the image step. */
        void next();

        /** Set as default home app or Allow on {@code item}, numbered as {@link AccessSettings}. */
        void allow(int item);

        /** Not now on {@code item}, numbered as {@link AccessSettings} does. */
        void notNow(int item);

        /** The image step's switch was tapped. */
        void imageSwitched(boolean on);

        /** Region was tapped: its list opens. */
        void region();

        /** Today's preview as read at {@code revision}, or null. */
        byte[] preview(int revision);
    }

    private final Listener listener;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final float density;
    private final Scroll[] panes = new Scroll[STEPS];
    private final LinearLayout[] columns = new LinearLayout[STEPS];
    private final TextView[] titles = new TextView[STEPS];
    private final TextView[] bodies = new TextView[STEPS];
    private final LinearLayout dots;
    private final SetupHero hero;
    private final Wordmark wordmark;
    private final TextView lead;
    private final TextView getStarted;
    private final FrameLayout homeTile;
    private final GradientDrawable homeTileBox = new GradientDrawable();
    private final TextView makeDefault;
    private final TextView homeNotNow;
    private final TextView homeInstructions;
    private final FrameLayout phone;
    private final GradientDrawable phoneRing = new GradientDrawable();
    private final GradientDrawable phoneScreen = new GradientDrawable();
    private final ImageView previewImage;
    private final TextView clock;
    private final TextView loading;
    private final TextView imageTitle;
    private final TextView imageAttribution;
    private final Switch imageSwitch;
    private final TextView unavailable;
    private final SettingsRows.Select region;
    private final TextView imageNext;
    private final LinearLayout[] accessCards = new LinearLayout[ACCESS_ITEMS.length];
    private final GradientDrawable[] accessPlates = new GradientDrawable[ACCESS_ITEMS.length];
    private final FrameLayout[] accessGlyphs = new FrameLayout[ACCESS_ITEMS.length];
    private final GradientDrawable[] accessGlyphBoxes = new GradientDrawable[ACCESS_ITEMS.length];
    private final TextView[] accessTitles = new TextView[ACCESS_ITEMS.length];
    private final TextView[] accessWhy = new TextView[ACCESS_ITEMS.length];
    private final TextView[] accessStatus = new TextView[ACCESS_ITEMS.length];
    private final PillFlow[] accessButtons = new PillFlow[ACCESS_ITEMS.length];
    private final TextView[] accessNotNow = new TextView[ACCESS_ITEMS.length];
    private final TextView[] accessAllow = new TextView[ACCESS_ITEMS.length];
    private final TextView[] accessInstructions = new TextView[ACCESS_ITEMS.length];
    /** Whether each access is allowed, as last shown, for its status's colour. */
    private final boolean[] accessAllowed = new boolean[ACCESS_ITEMS.length];
    private int step = -1;
    /** The steps on the path, one bit each, and where the track is drawn, in thousandths. */
    private int path;
    private int track;
    /** The image step's revision as last read, or -1, and what its preview shows. */
    private int imageRevision = -1;
    private String previewOf = "";
    /** The image the preview should show, by its title and attribution, or "" for none. */
    private String wantedOf = "";
    private boolean decoding;
    private Palette palette;
    private int[] stops = new int[0];

    SetupTrack(Context context, Listener listener) {
        super(context);
        this.listener = listener;
        density = getResources().getDisplayMetrics().density;
        // Touches on it stay there.
        setClickable(true);
        A11y.notAButton(this);
        Resources res = getResources();

        int[] stepBodies = {
            R.string.setup_welcome_body, R.string.setup_default_home_body,
            R.string.setup_image_body, R.string.setup_access_body,
        };
        for (int at = 0; at < STEPS; at++) {
            Scroll pane = new Scroll(context);
            pane.setFillViewport(true);
            pane.setVisibility(GONE);
            LinearLayout column = new LinearLayout(context);
            column.setOrientation(LinearLayout.VERTICAL);
            int side = dp(SIDE_DP);
            column.setPadding(side, dp(TOP_DP), side, dp(FOOT_DP));
            pane.addView(column, new LayoutParams(
                    LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
            panes[at] = pane;
            columns[at] = column;
            addView(pane, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        }

        // 1. Welcome: the picture, the wordmark, what MeeGone is, and Get started.
        LinearLayout welcome = columns[WELCOME];
        hero = new SetupHero(context);
        welcome.addView(hero, matchWidth());
        wordmark = new Wordmark(context);
        LinearLayout.LayoutParams markParams = matchWidth();
        markParams.topMargin = dp(22);
        welcome.addView(wordmark, markParams);
        // The wordmark stands for Welcome's title, which the pane's title tells screen readers.
        lead = text(welcome, LEAD_SP, dp(8));
        lead.setText(R.string.setup_lead);
        bodies[WELCOME] = text(welcome, BODY_SP, dp(GAP_DP / 2));
        bodies[WELCOME].setText(stepBodies[WELCOME]);
        grow(welcome);
        getStarted = bigPill(welcome, R.string.setup_get_started);
        getStarted.setOnClickListener(view -> listener.next());

        // 2. The default home app.
        LinearLayout home = columns[DEFAULT_HOME];
        homeTile = new FrameLayout(context);
        homeTileBox.setCornerRadius(dp(18));
        homeTile.setBackground(homeTileBox);
        homeTile.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        ImageView homeGlyph = new ImageView(context);
        homeGlyph.setTag(R.drawable.glyph_home);
        homeTile.addView(homeGlyph, new FrameLayout.LayoutParams(dp(32), dp(32), Gravity.CENTER));
        LinearLayout.LayoutParams tileParams = new LinearLayout.LayoutParams(dp(TILE_DP),
                dp(TILE_DP));
        tileParams.topMargin = dp(30);
        tileParams.bottomMargin = dp(22);
        home.addView(homeTile, tileParams);
        heading(home, DEFAULT_HOME);
        bodies[DEFAULT_HOME] = text(home, BODY_SP, dp(10));
        bodies[DEFAULT_HOME].setText(stepBodies[DEFAULT_HOME]);
        homeInstructions = SettingsRows.note(home);
        grow(home);
        makeDefault = bigPill(home, R.string.setup_make_default);
        makeDefault.setOnClickListener(view -> listener.allow(AccessSettings.DEFAULT_HOME));
        homeNotNow = textButton(home, R.string.setup_not_now);
        homeNotNow.setOnClickListener(view -> listener.notNow(AccessSettings.DEFAULT_HOME));

        // 3. The daily lock-screen image.
        LinearLayout image = columns[LOCK_SCREEN_IMAGE];
        heading(image, LOCK_SCREEN_IMAGE);
        bodies[LOCK_SCREEN_IMAGE] = text(image, BODY_SP, dp(10));
        bodies[LOCK_SCREEN_IMAGE].setText(stepBodies[LOCK_SCREEN_IMAGE]);
        // The phone: a ring in the second surface colour, and the screen inside it.
        phone = new FrameLayout(context);
        // The title and attribution below say what it shows, so screen readers skip it.
        phone.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        int ring = dp(PHONE_RING_DP);
        phoneRing.setCornerRadius(dp(PHONE_CORNER_DP) + ring);
        phone.setBackground(phoneRing);
        phone.setPadding(ring, ring, ring, ring);
        FrameLayout screen = new FrameLayout(context);
        phoneScreen.setCornerRadius(dp(PHONE_CORNER_DP));
        screen.setBackground(phoneScreen);
        screen.setClipToOutline(true);
        phone.addView(screen, new FrameLayout.LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        previewImage = new ImageView(context);
        previewImage.setScaleType(ImageView.ScaleType.CENTER_CROP);
        screen.addView(previewImage, new FrameLayout.LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        View shade = new View(context);
        // As a lock screen darkens its top for the clock: black, fading out.
        shade.setBackground(new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
                new int[] {withAlpha(Color.BLACK, CLOCK_SHADE), withAlpha(Color.BLACK, 0)}));
        screen.addView(shade, new FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT,
                Math.round(dp(PHONE_HEIGHT_DP) * 0.4f), Gravity.TOP));
        clock = new TextView(context);
        clock.setTextSize(TypedValue.COMPLEX_UNIT_SP, CLOCK_SP);
        clock.setTypeface(Typeface.create(Typeface.DEFAULT, THIN, false));
        clock.setGravity(Gravity.CENTER_HORIZONTAL);
        clock.setMaxLines(1);
        // White over the image's darkened top, as the lock screen draws its clock.
        clock.setTextColor(Color.WHITE);
        FrameLayout.LayoutParams clockParams = new FrameLayout.LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT, Gravity.TOP);
        clockParams.topMargin = dp(22);
        screen.addView(clock, clockParams);
        // Until today's preview is decoded, or offline, it takes no room.
        phone.setVisibility(GONE);
        LinearLayout.LayoutParams phoneParams = new LinearLayout.LayoutParams(
                dp(PHONE_WIDTH_DP) + 2 * ring, dp(PHONE_HEIGHT_DP) + 2 * ring);
        phoneParams.gravity = Gravity.CENTER_HORIZONTAL;
        phoneParams.topMargin = dp(10);
        phoneParams.bottomMargin = dp(10);
        image.addView(phone, phoneParams);
        phone.setElevation(dp(8));
        loading = text(image, BODY_SP, dp(GAP_DP));
        loading.setText(R.string.image_past_loading);
        loading.setVisibility(GONE);
        imageTitle = text(image, SettingsRows.TEXT_SP, dp(GAP_DP / 2));
        imageTitle.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
        // LEGAL-03: in full, never cut short.
        imageAttribution = text(image, SettingsRows.NOTE_SP, dp(2));
        imageTitle.setVisibility(GONE);
        imageAttribution.setVisibility(GONE);
        LinearLayout options = new LinearLayout(context);
        options.setOrientation(LinearLayout.VERTICAL);
        image.addView(options, matchWidth());
        imageSwitch = SettingsRows.switchRow(options, R.string.daily_image);
        imageSwitch.setOnClickListener(view -> listener.imageSwitched(imageSwitch.isChecked()));
        unavailable = SettingsRows.note(options);
        region = SettingsRows.select(options, R.string.image_region, anchor -> listener.region());
        grow(image);
        imageNext = bigPill(image, R.string.setup_continue);
        imageNext.setOnClickListener(view -> listener.next());

        // 4. Access, each on its card after its one sentence (ONB-02).
        LinearLayout access = columns[ACCESS];
        heading(access, ACCESS);
        bodies[ACCESS] = text(access, BODY_SP, dp(10));
        bodies[ACCESS].setText(stepBodies[ACCESS]);
        for (int at = 0; at < ACCESS_ITEMS.length; at++) {
            int item = ACCESS_ITEMS[at];
            accessCard(access, at, item, res);
        }
        grow(access);

        dots = new LinearLayout(context);
        dots.setOrientation(LinearLayout.HORIZONTAL);
        dots.setGravity(Gravity.CENTER);
        // The pane's title says the step and its place.
        dots.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        for (int at = 0; at < STEPS; at++) {
            View dot = new View(context);
            GradientDrawable disc = new GradientDrawable();
            disc.setShape(GradientDrawable.OVAL);
            dot.setBackground(disc);
            LinearLayout.LayoutParams dotParams = new LinearLayout.LayoutParams(dp(DOT_DP),
                    dp(DOT_DP));
            dotParams.setMarginStart(dp(3));
            dotParams.setMarginEnd(dp(3));
            dots.addView(dot, dotParams);
        }
        FrameLayout.LayoutParams dotsParams = new FrameLayout.LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT, Gravity.TOP);
        dotsParams.topMargin = dp(DOTS_TOP_DP);
        addView(dots, dotsParams);
    }

    /** An access's card: its glyph, name and sentence, then Allow and Not now, or its answer. */
    private void accessCard(LinearLayout parent, int at, int item, Resources res) {
        Context context = parent.getContext();
        LinearLayout card = new LinearLayout(context);
        card.setOrientation(LinearLayout.HORIZONTAL);
        int pad = dp(14);
        card.setPadding(pad, pad, pad, pad);
        accessPlates[at] = new GradientDrawable();
        accessPlates[at].setCornerRadius(dp(CARD_CORNER_DP));
        card.setBackground(accessPlates[at]);
        accessGlyphs[at] = new FrameLayout(context);
        accessGlyphBoxes[at] = new GradientDrawable();
        accessGlyphBoxes[at].setCornerRadius(dp(12));
        accessGlyphs[at].setBackground(accessGlyphBoxes[at]);
        accessGlyphs[at].setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        ImageView glyph = new ImageView(context);
        glyph.setTag(ACCESS_GLYPHS[at]);
        accessGlyphs[at].addView(glyph, new FrameLayout.LayoutParams(dp(GLYPH_DP), dp(GLYPH_DP),
                Gravity.CENTER));
        card.addView(accessGlyphs[at], new LinearLayout.LayoutParams(dp(GLYPH_BOX_DP),
                dp(GLYPH_BOX_DP)));
        LinearLayout text = new LinearLayout(context);
        text.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams textParams = new LinearLayout.LayoutParams(0,
                LayoutParams.WRAP_CONTENT, 1f);
        textParams.setMarginStart(dp(12));
        card.addView(text, textParams);
        accessTitles[at] = text(text, SettingsRows.TEXT_SP, 0);
        accessTitles[at].setText(ACCESS_TITLES[at]);
        accessTitles[at].setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
        accessWhy[at] = text(text, SettingsRows.NOTE_SP, dp(2));
        accessWhy[at].setText(ACCESS_WHY[at]);
        accessStatus[at] = text(text, SettingsRows.NOTE_SP, dp(8));
        accessStatus[at].setVisibility(GONE);
        accessButtons[at] = new PillFlow(context);
        accessAllow[at] = Pills.make(context, R.string.access_allow, Pills.SMALL);
        accessNotNow[at] = Pills.make(context, R.string.setup_not_now, Pills.SMALL);
        accessButtons[at].addView(accessAllow[at]);
        accessButtons[at].addView(accessNotNow[at]);
        LinearLayout.LayoutParams buttonsParams = matchWidth();
        buttonsParams.topMargin = dp(4);
        text.addView(accessButtons[at], buttonsParams);
        String title = res.getString(ACCESS_TITLES[at]);
        // "Notification access: Allow" (A11Y-01).
        accessNotNow[at].setContentDescription(res.getString(
                R.string.access_button_description, title, res.getString(R.string.setup_not_now)));
        accessAllow[at].setContentDescription(res.getString(
                R.string.access_button_description, title, res.getString(R.string.access_allow)));
        accessNotNow[at].setOnClickListener(view -> listener.notNow(item));
        accessAllow[at].setOnClickListener(view -> listener.allow(item));
        LinearLayout.LayoutParams cardParams = matchWidth();
        cardParams.topMargin = dp(at == 0 ? GAP_DP : 10);
        parent.addView(card, cardParams);
        accessCards[at] = card;
        accessInstructions[at] = SettingsRows.note(parent);
    }

    /**
     * Shows step {@code step}, or none with -1, on the path whose steps are the bits of {@code
     * path}, with the track drawn at {@code track}, in thousandths of a place along it. Returns
     * whether the step changed, so the host can close a list that belonged to the step before.
     */
    boolean show(int step, int path, int track) {
        boolean changed = step != this.step;
        if (changed) {
            this.step = step;
            if (step >= 0) {
                panes[step].scrollTo(0, 0);
            }
            // Leaving, it stays as it was until it has gone.
            if (step >= 0 && step != LOCK_SCREEN_IMAGE) {
                forgetImage();
            }
        }
        if (step >= 0 && (path != this.path || track != this.track || changed)) {
            if (path != this.path) {
                this.path = path;
                title();
            }
            this.track = track;
            place();
        }
        return changed;
    }

    /** Titles each step on the path with its name and place, as screen readers announce it. */
    private void title() {
        int count = Integer.bitCount(path & (1 << STEPS) - 1);
        Resources res = getResources();
        int place = 0;
        for (int each = 0; each < STEPS; each++) {
            if ((path & 1 << each) != 0) {
                place++;
                panes[each].setAccessibilityPaneTitle(res.getString(R.string.setup_step_pane,
                        res.getString(STEP_TITLES[each]), place, count));
            }
        }
        for (int dot = 0; dot < STEPS; dot++) {
            dots.getChildAt(dot).setVisibility(dot < count ? VISIBLE : GONE);
        }
    }

    /** Lays the steps on the path out along the track, and the dots for them. */
    private void place() {
        float at = track / 1000f;
        int width = getWidth() - getPaddingLeft() - getPaddingRight();
        boolean rtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        int place = 0;
        for (int each = 0; each < STEPS; each++) {
            boolean onPath = (path & 1 << each) != 0;
            int dot = place;
            if (!onPath) {
                panes[each].setVisibility(GONE);
                continue;
            }
            float offset = place - at;
            // A step is drawn while any of it is on screen; at rest, only the one shown.
            boolean drawn = Math.abs(offset) < 1f;
            panes[each].setVisibility(drawn ? VISIBLE : INVISIBLE);
            panes[each].setTranslationX((rtl ? -offset : offset) * width);
            View view = dots.getChildAt(dot);
            float near = Math.max(0f, 1f - Math.abs(offset));
            view.setAlpha(DOT_REST_ALPHA + (DOT_ON_ALPHA - DOT_REST_ALPHA) * near);
            float scale = 1f + (DOT_ON_SCALE - 1f) * near;
            view.setScaleX(scale);
            view.setScaleY(scale);
            place++;
        }
    }

    @Override
    protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
        super.onSizeChanged(width, height, oldWidth, oldHeight);
        if (step >= 0) {
            post(this::place);
        }
    }

    /** Setup's opacity and scale as it leaves, in thousandths, or at rest (ANIM-32). */
    void leave(int alpha, int scale) {
        setAlpha(alpha / 1000f);
        setScaleX(scale / 1000f);
        setScaleY(scale / 1000f);
    }

    /** The scrolling pane of the step shown, or null. */
    Scroll scroll() {
        return step >= 0 ? panes[step] : null;
    }

    /** Every step's scrolling pane. */
    Scroll[] scrolls() {
        return panes.clone();
    }

    /** The written instructions below Set as default home app, or none with null (SRS 8.1). */
    void showDefaultHome(String instructions) {
        homeInstructions.setText(instructions);
        homeInstructions.setVisibility(instructions != null ? VISIBLE : GONE);
    }

    /**
     * The image step's switch, as the frame's slot 152 gives it, with {@code reason} below it
     * while unavailable (WALL-13), and the region chosen by name. With -1, the lock-screen image
     * isn't working, and the step offers Continue alone (ARCH-09).
     */
    void showImage(int switchState, String reason, String regionName) {
        boolean working = switchState >= 0;
        imageSwitch.setVisibility(working ? VISIBLE : GONE);
        region.setVisibility(working ? VISIBLE : GONE);
        imageSwitch.setChecked(switchState == SWITCH_ON);
        boolean usable = switchState == SWITCH_ON || switchState == SWITCH_OFF;
        imageSwitch.setEnabled(usable);
        imageSwitch.setAlpha(usable ? 1f : SettingsRows.DISABLED_ALPHA);
        unavailable.setText(reason);
        unavailable.setVisibility(reason != null ? VISIBLE : GONE);
        region.show(regionName);
        if (!working) {
            forgetImage();
        }
    }

    /**
     * Today's image as read at {@code revision}: its title, attribution and preview, and the
     * time over it. The time moves on each minute; the preview is decoded again only when the
     * image changes.
     */
    void fillImage(int revision, String[] fields) {
        if (fields == null || fields.length < IMAGE_FIELDS || revision == imageRevision) {
            return;
        }
        imageRevision = revision;
        String title = fields[TITLE];
        imageTitle.setText(title);
        imageAttribution.setText(fields[ATTRIBUTION]);
        imageTitle.setVisibility(title.isEmpty() ? GONE : VISIBLE);
        imageAttribution.setVisibility(title.isEmpty() ? GONE : VISIBLE);
        loading.setVisibility(SET.equals(fields[LOADING]) && title.isEmpty() ? VISIBLE : GONE);
        clock.setText(fields[CLOCK]);
        String of = title + '\n' + fields[ATTRIBUTION];
        if (!SET.equals(fields[PREVIEW])) {
            wantedOf = "";
            previewOf = "";
            previewImage.setImageDrawable(null);
            phone.setVisibility(GONE);
        } else {
            wantedOf = of;
            if (!of.equals(previewOf) || previewImage.getDrawable() == null) {
                decode(revision, of);
            }
        }
    }

    /**
     * The access step: each item allowed, put off with Not now, or still asked, and the written
     * instructions below the item at {@code instructed}, numbered as {@link AccessSettings}
     * does, or none.
     */
    void showAccess(boolean notifications, boolean usage, int putOff, int instructed,
            String instructions) {
        boolean[] allowed = {notifications, usage};
        boolean[] declined = {
            (putOff & NOTIFICATIONS_PUT_OFF) != 0, (putOff & USAGE_PUT_OFF) != 0,
        };
        for (int at = 0; at < ACCESS_ITEMS.length; at++) {
            boolean answered = allowed[at] || declined[at];
            accessButtons[at].setVisibility(answered ? GONE : VISIBLE);
            accessStatus[at].setVisibility(answered ? VISIBLE : GONE);
            accessStatus[at].setText(allowed[at] ? R.string.setup_allowed : R.string.setup_put_off);
            accessAllowed[at] = allowed[at];
            boolean here = ACCESS_ITEMS[at] == instructed && instructions != null && !answered;
            accessInstructions[at].setText(here ? instructions : null);
            accessInstructions[at].setVisibility(here ? VISIBLE : GONE);
        }
        paintAccess();
    }

    /** The Region row's dropdown, which the list of regions opens at (WALL-05). */
    View regionRow() {
        return region.value;
    }

    /**
     * The theme's colours (THEME-03), and the wordmark's gradient, {@code stops}, each readable
     * on the background.
     */
    void colour(Palette palette, int[] stops) {
        if (palette == null || palette.equals(this.palette) && Arrays.equals(stops, this.stops)) {
            return;
        }
        this.palette = palette;
        this.stops = stops.clone();
        int foreground = palette.foreground;
        int dim = palette.dim;
        setBackgroundColor(palette.background);
        for (int at = 0; at < STEPS; at++) {
            if (titles[at] != null) {
                titles[at].setTextColor(foreground);
            }
            bodies[at].setTextColor(dim);
            GradientDrawable disc = (GradientDrawable) dots.getChildAt(at).getBackground();
            disc.setColor(foreground);
        }
        hero.colour(palette, stops);
        wordmark.colour(foreground, stops);
        lead.setTextColor(foreground);
        for (TextView pill : new TextView[] {getStarted, makeDefault, imageNext}) {
            Pills.colour(pill, Pills.FILLED, palette);
        }
        SettingsRows.colourButton(homeNotNow, palette);
        homeTileBox.setColor(palette.accent);
        tint((ImageView) homeTile.getChildAt(0), palette.onAccent);
        homeInstructions.setTextColor(foreground);
        phoneRing.setColor(palette.surface2);
        phoneScreen.setColor(palette.surface2);
        clock.setShadowLayer(dp(4), 0, dp(1), withAlpha(Color.BLACK, CLOCK_SHADE));
        loading.setTextColor(dim);
        imageTitle.setTextColor(foreground);
        imageAttribution.setTextColor(dim);
        SettingsRows.colourSwitch(imageSwitch, palette);
        unavailable.setTextColor(dim);
        region.colour(palette);
        for (int at = 0; at < ACCESS_ITEMS.length; at++) {
            accessPlates[at].setColor(palette.surface);
            accessGlyphBoxes[at].setColor(palette.surface2);
            tint((ImageView) accessGlyphs[at].getChildAt(0), foreground);
            accessTitles[at].setTextColor(foreground);
            accessWhy[at].setTextColor(dim);
            accessInstructions[at].setTextColor(foreground);
            Pills.colour(accessAllow[at], Pills.FILLED, palette);
            Pills.colour(accessNotNow[at], Pills.GHOST, palette);
        }
        paintAccess();
    }

    /** An access's answer: Allowed in the accent, or put off in the secondary text colour. */
    private void paintAccess() {
        if (palette == null) {
            return;
        }
        for (int at = 0; at < ACCESS_ITEMS.length; at++) {
            accessStatus[at].setTextColor(accessAllowed[at] ? palette.accent : palette.dim);
            accessStatus[at].setTypeface(Typeface.create(Typeface.DEFAULT,
                    accessAllowed[at] ? SEMIBOLD : 400, false));
        }
    }

    /** Shows the glyph tagged on {@code view} in {@code colour}. */
    private void tint(ImageView view, int colour) {
        if (view.getTag() instanceof Integer) {
            view.setImageDrawable(Glyphs.tinted(getContext(), (Integer) view.getTag(), colour));
        }
    }

    /** Decodes today's preview, as large as the phone's frame, behind the scenes. */
    private void decode(int revision, String of) {
        if (decoding) {
            return;
        }
        byte[] jpeg = listener.preview(revision);
        if (jpeg == null) {
            return;
        }
        decoding = true;
        int boxWidth = dp(PHONE_WIDTH_DP);
        int boxHeight = dp(PHONE_HEIGHT_DP);
        ImageCard.DECODER.execute(() -> {
            Bitmap bitmap = ImageCard.decode(jpeg, boxWidth, boxHeight);
            main.post(() -> decoded(revision, of, bitmap));
        });
    }

    private void decoded(int revision, String of, Bitmap bitmap) {
        decoding = false;
        if (bitmap == null || step != LOCK_SCREEN_IMAGE || imageRevision < 0) {
            // Unreadable, or the step changed meanwhile.
            return;
        }
        if (!of.equals(wantedOf)) {
            // The image changed while this one was read: read the one shown now.
            if (!wantedOf.isEmpty()) {
                decode(imageRevision, wantedOf);
            }
            return;
        }
        previewOf = of;
        previewImage.setImageBitmap(bitmap);
        phone.setVisibility(VISIBLE);
    }

    /** Lets today's preview go once the image step has gone (PERF-07). */
    void forgetImage() {
        if (imageRevision < 0 && previewImage.getDrawable() == null) {
            return;
        }
        imageRevision = -1;
        wantedOf = "";
        previewOf = "";
        previewImage.setImageDrawable(null);
        phone.setVisibility(GONE);
    }

    /** A step's title, large and light, read as a heading. */
    private void heading(LinearLayout parent, int step) {
        TextView title = text(parent, TITLE_SP, 0);
        title.setText(STEP_TITLES[step]);
        title.setTypeface(Typeface.create(Typeface.DEFAULT, LIGHT, false));
        title.setAccessibilityHeading(true);
        titles[step] = title;
    }

    /** A line of text, {@code top} below the one before. */
    private TextView text(LinearLayout parent, float sp, int top) {
        TextView text = new TextView(parent.getContext());
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        // SEC-02: what the feed sent is only ever text.
        text.setLinksClickable(false);
        LinearLayout.LayoutParams params = matchWidth();
        params.topMargin = top;
        parent.addView(text, params);
        return text;
    }

    /** Room that grows, so a step's buttons sit at its foot when there is space. */
    private void grow(LinearLayout parent) {
        View space = new View(parent.getContext());
        parent.addView(space, new LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, dp(GAP_DP),
                1f));
    }

    /** A step's way forward: a big filled pill, the step's whole width. */
    private TextView bigPill(LinearLayout parent, int label) {
        TextView pill = Pills.make(parent.getContext(), label, Pills.BIG);
        LinearLayout.LayoutParams params = matchWidth();
        params.topMargin = dp(GAP_DP);
        parent.addView(pill, params);
        return pill;
    }

    /** A text button in the accent, centred below the step's pill. */
    private TextView textButton(LinearLayout parent, int label) {
        TextView button = new TextView(parent.getContext());
        SettingsRows.button(button, label);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        params.gravity = Gravity.CENTER_HORIZONTAL;
        params.topMargin = dp(6);
        parent.addView(button, params);
        return button;
    }

    private int dp(float value) {
        return Math.round(value * density);
    }

    /** {@code colour} at {@code share} of full opacity. */
    private static int withAlpha(int colour, float share) {
        return (colour & 0x00FFFFFF) | Math.round(share * 255) << 24;
    }

    private static LinearLayout.LayoutParams matchWidth() {
        return new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
    }

    /**
     * The wordmark, "MeeGone": thin, with "Gone", the part the string marks bold, semibold and
     * in a gradient of MeeGone's colours, each made readable on the background (ADR 0045). It
     * stays on one line, smaller if it must, and reads as plain text.
     */
    private static final class Wordmark extends TextView {
        private static final float SIZE_SP = 52f;
        private static final float MIN_SP = 28f;
        private final Gradient gradient = new Gradient();
        private int start;
        private int end;
        private int[] stops = new int[0];

        Wordmark(Context context) {
            super(context);
            setTypeface(Typeface.create(Typeface.DEFAULT, THIN, false));
            setLetterSpacing(-0.02f);
            setMaxLines(1);
            setTextSize(TypedValue.COMPLEX_UNIT_SP, SIZE_SP);
            setAutoSizeTextTypeUniformWithConfiguration(Math.round(MIN_SP), Math.round(SIZE_SP),
                    2, TypedValue.COMPLEX_UNIT_SP);
            CharSequence source = context.getText(R.string.setup_wordmark);
            SpannableStringBuilder text = new SpannableStringBuilder(source.toString());
            start = 0;
            end = text.length();
            if (source instanceof Spanned) {
                Spanned spanned = (Spanned) source;
                for (StyleSpan bold : spanned.getSpans(0, spanned.length(), StyleSpan.class)) {
                    start = spanned.getSpanStart(bold);
                    end = spanned.getSpanEnd(bold);
                }
            }
            text.setSpan(new TypefaceSpan(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false)),
                    start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            text.setSpan(gradient, start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            setText(text);
        }

        void colour(int foreground, int[] stops) {
            setTextColor(foreground);
            this.stops = stops.clone();
            shade();
        }

        @Override
        protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
            super.onLayout(changed, left, top, right, bottom);
            shade();
        }

        /** Spreads the gradient across "Gone" as it is laid out. */
        private void shade() {
            Layout layout = getLayout();
            if (layout == null || stops.length < 2) {
                return;
            }
            float from = layout.getPrimaryHorizontal(start);
            float to = end >= getText().length()
                    ? layout.getLineRight(0)
                    : layout.getPrimaryHorizontal(end);
            if (to <= from) {
                return;
            }
            gradient.shader = new LinearGradient(from, 0, to, 0, stops, null,
                    Shader.TileMode.CLAMP);
            invalidate();
        }
    }

    /** Draws the text it covers in its shader, once it has one. */
    private static final class Gradient extends CharacterStyle implements UpdateAppearance {
        Shader shader;

        @Override
        public void updateDrawState(TextPaint paint) {
            if (shader != null) {
                paint.setShader(shader);
            }
        }
    }
}
