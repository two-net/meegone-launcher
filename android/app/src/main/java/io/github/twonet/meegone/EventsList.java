package io.github.twonet.meegone;

import android.content.Context;
import android.content.res.Resources;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Bundle;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.text.NumberFormat;
import java.util.ArrayList;
import java.util.List;

/**
 * What Events shows below its header (EVT-03, EVT-04, EVT-09, EVT-11, ADR 0020): the card that
 * asks for notification access, "No new events", or a "Notifications" section with one row per
 * app, newest first, and Clear (EVT-07). Below the expanded group's row, each of its
 * notifications has a row of its own (EVT-06, ADR 0021).
 *
 * <p>The Rust app decides what shows and when the rows change; this view reads the rows again
 * only when the frame's revision changes. Each row says where it was in the rows last read, so a
 * row that stays keeps its view, a new one slides in, and one that went collapses where it was,
 * as far as the frame's progress says (ANIM-20).
 *
 * <p>A tap on a row opens its notification or expands its group, and a long-press, which {@link
 * HomeViews} times, opens its menu (EVT-08). Rows are named by their place in the rows last
 * read. Screen readers get the long-press as "Open menu", and a group's expanding as its own
 * actions (A11Y-05).
 *
 * <p>Rows hold what each newest notification says only to show it; nothing here logs it
 * (EVT-13).
 */
final class EventsList extends LinearLayout {
    // What shows below the header, the frame's slot 82, mirrored in src/android.rs.
    static final int NOTHING = 0;
    static final int EXPLAINER = 1;
    static final int EMPTY = 2;
    static final int LIST = 3;
    // The fields of one row in nativeEventsList, mirrored in events_row_fields in
    // src/android.rs: where it was, or -1; the app's name; flags; package, activity and profile
    // serial number for its icon; the marker's colour; the count; the title and the text; how
    // long ago, as a unit and a count; the name's and the count's colours; the first and second
    // actions' titles.
    static final int FIELDS = 16;
    /** The most actions a row offers (EVT-14). */
    private static final int ACTIONS = 2;
    /** The screen-reader actions for them, in order (A11Y-05). */
    private static final int[] ACTION_IDS = {
        R.id.action_notification_first, R.id.action_notification_second,
    };
    private static final int WORK = 1;
    /** One notification of the expanded group, below its group's row. */
    private static final int NOTIFICATION = 2;
    /** A group's row while its notifications show below it. */
    private static final int EXPANDED = 4;
    /** Body text (SRS 5.2). */
    private static final float BODY_SP = 15f;
    /** A card's lines (ADR 0045): the first, the count, the title, the text, a notification's age. */
    private static final float META_SP = 12.5f;
    private static final float COUNT_SP = 11f;
    private static final float TITLE_SP = 15f;
    private static final float TEXT_SP = 14f;
    private static final float ITEM_AGE_SP = 12f;
    /** Medium, for Clear. */
    private static final int MEDIUM = 500;
    private static final int SEMIBOLD = 600;
    private static final int BOLD = 700;
    /** The side margins (SRS 5.2), inside the page's safe area. */
    private static final float MARGIN_DP = 16f;
    private static final float ICON_DP = 36f;
    private static final float GAP_DP = 12f;
    /** A card's corners, and the gap between cards (ADR 0045). */
    private static final float CORNER_DP = 14f;
    private static final float ROW_GAP_DP = 8f;
    /** The accent stripe at a card's start, 12 dp from its top (EVT-09). */
    private static final float STRIPE_WIDTH_DP = 3f;
    private static final float STRIPE_HEIGHT_DP = 36f;
    /** The count's disc, and the chevron. */
    private static final float COUNT_DP = 18f;
    private static final float CHEVRON_DP = 18f;

    /** What the user does with the list. */
    interface Listener {
        /** Allow was tapped on the explainer card (EVT-03). */
        void allow();

        /** Clear was tapped on the section header (EVT-07). */
        void clear();

        /** Row {@code index} of the rows last read was tapped, at {@code onScreen} (EVT-06). */
        void tapped(int index, Rect onScreen);

        /**
         * Action {@code action} of row {@code index} of the rows last read was tapped, its pill
         * at {@code onScreen}, or a screen reader chose it (EVT-14).
         */
        void actionTapped(int index, int action, Rect onScreen);

        /**
         * A screen reader asks for row {@code index}'s menu (A11Y-05). Returns whether it
         * opened.
         */
        boolean menuRequested(int index);
    }

    private final AppIcons icons;
    private final Listener listener;
    private final float density;
    private final AccessCard explainer;
    private final SectionHeader section;
    private final TextView clear;
    private final TextView empty;
    private final Rows rows;
    /** The rows as of the last fill, in order, without those going. */
    private final List<Row> shown = new ArrayList<>();
    /** The theme's colours as last applied, or null before the first frame. */
    private Palette palette;

    EventsList(Context context, AppIcons icons, Listener listener) {
        super(context);
        this.icons = icons;
        this.listener = listener;
        density = getResources().getDisplayMetrics().density;
        int margin = dp(MARGIN_DP);
        setOrientation(VERTICAL);
        setPadding(margin, dp(GAP_DP), margin, dp(MARGIN_DP));

        // EVT-03, ONB-02: one plain sentence, and a button to the system's screen.
        explainer = new AccessCard(context, R.drawable.glyph_bell, R.string.events_access_title,
                R.string.events_access_explainer, R.string.events_access_allow, listener::allow);
        addView(explainer, matchWidth());

        // The section header, with a hairline towards the end and Clear there (SRS 5.2, EVT-07).
        section = new SectionHeader(context, R.string.events_notifications);
        clear = new TextView(context);
        clear.setText(R.string.events_clear);
        clear.setContentDescription(getResources().getString(R.string.events_clear_description));
        clear.setTextSize(TypedValue.COMPLEX_UNIT_SP, BODY_SP);
        clear.setTypeface(Typeface.create(Typeface.DEFAULT, MEDIUM, false));
        clear.setGravity(Gravity.CENTER);
        clear.setMinHeight(dp(A11y.TARGET_DP));
        clear.setMinWidth(dp(A11y.TARGET_DP));
        clear.setPadding(dp(GAP_DP), 0, dp(GAP_DP), 0);
        clear.setOnClickListener(view -> listener.clear());
        clear.setVisibility(GONE);
        LayoutParams clearParams = wrap();
        clearParams.setMarginStart(dp(4));
        section.addView(clear, clearParams);
        addView(section, matchWidth());

        rows = new Rows(context);
        addView(rows, matchWidth());

        // EVT-11: a calm line, where the groups would be.
        empty = new TextView(context);
        empty.setText(R.string.events_empty);
        empty.setTextSize(TypedValue.COMPLEX_UNIT_SP, BODY_SP);
        empty.setGravity(Gravity.CENTER);
        empty.setMinHeight(dp(A11y.TARGET_DP));
        // A11Y-08: read when it appears, such as after Clear.
        empty.setAccessibilityLiveRegion(ACCESSIBILITY_LIVE_REGION_POLITE);
        LayoutParams emptyParams = matchWidth();
        emptyParams.topMargin = dp(MARGIN_DP);
        addView(empty, emptyParams);

        show(NOTHING);
    }

    /** Shows what the frame's slot 82 says shows. */
    void show(int mode) {
        setVisibility(mode == NOTHING ? GONE : VISIBLE);
        explainer.setVisibility(mode == EXPLAINER ? VISIBLE : GONE);
        section.setVisibility(mode == EMPTY || mode == LIST ? VISIBLE : GONE);
        // A group that went still collapses as the empty state shows.
        rows.setVisibility(mode == EMPTY || mode == LIST ? VISIBLE : GONE);
        empty.setVisibility(mode == EMPTY ? VISIBLE : GONE);
    }

    /** Offers Clear while something shown can be cleared, as the frame's slot 86 says. */
    void clearable(boolean offered) {
        clear.setVisibility(offered ? VISIBLE : GONE);
    }

    /** Row {@code index} of the rows last read, or null. */
    View rowAt(int index) {
        return index >= 0 && index < shown.size() ? shown.get(index) : null;
    }

    /**
     * The app's name on row {@code index} of the rows last read, as screen readers read it, with
     * "work" for a work-profile app (A11Y-01), or null.
     */
    String label(int index) {
        return index >= 0 && index < shown.size() ? shown.get(index).spoken : null;
    }

    /** Where {@code view} is in the rows last read, if it is one of them; otherwise -1. */
    int indexOfRow(View view) {
        return view instanceof Row ? shown.indexOf(view) : -1;
    }

    /**
     * Shows the rows in {@code fields}, {@link #FIELDS} each. A row that says where it was keeps
     * that view; the others are new and come in. Rows of the last fill that none keeps go, in
     * their place. Rows still going from an earlier change are dropped, as its motion starts
     * again.
     */
    void fill(String[] fields) {
        String[] all = fields == null ? new String[0] : fields;
        int count = all.length / FIELDS;
        for (int i = rows.getChildCount() - 1; i >= 0; i--) {
            if (((Row) rows.getChildAt(i)).role == Row.GOING) {
                rows.removeViewAt(i);
            }
        }
        Row[] before = shown.toArray(new Row[0]);
        boolean[] kept = new boolean[before.length];
        List<Row> next = new ArrayList<>();
        for (int i = 0; i < count; i++) {
            int from = parseInt(all[i * FIELDS], -1);
            Row row;
            if (from >= 0 && from < before.length && !kept[from]) {
                kept[from] = true;
                row = before[from];
                row.role = Row.STAYING;
            } else {
                row = new Row(getContext());
                row.role = Row.COMING;
                row.share = 0f;
            }
            row.bind(all, i * FIELDS);
            next.add(row);
        }
        // A notification's row hangs below the row before it, its group's or another of its
        // notifications'.
        for (int i = 0; i < next.size(); i++) {
            next.get(i).join(i + 1 < next.size() && next.get(i + 1).notification);
        }
        // In order: the rows that stay keep theirs, so each one that goes stays among them where
        // it was, and new ones come in where they are.
        List<Row> order = new ArrayList<>();
        int was = 0;
        for (Row row : next) {
            if (row.role == Row.STAYING) {
                int place = indexOf(before, row);
                for (; was < place; was++) {
                    goingAt(before, kept, was, order);
                }
                was = place + 1;
            }
            order.add(row);
        }
        for (; was < before.length; was++) {
            goingAt(before, kept, was, order);
        }
        rows.removeAllViews();
        for (Row row : order) {
            rows.addView(row);
            row.icon(icons);
        }
        shown.clear();
        shown.addAll(next);
        paint();
    }

    private static void goingAt(Row[] before, boolean[] kept, int place, List<Row> order) {
        if (!kept[place]) {
            Row going = before[place];
            going.role = Row.GOING;
            // Screen readers and touches no longer reach it (A11Y-01).
            going.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
            going.setClickable(false);
            order.add(going);
        }
    }

    private static int indexOf(Row[] rows, Row row) {
        for (int i = 0; i < rows.length; i++) {
            if (rows[i] == row) {
                return i;
            }
        }
        return -1;
    }

    /**
     * Draws the rows {@code progress} of the way through their change, from 0 to 10 000
     * (ANIM-20): a new row slides down into its full height and fades in, a row that went
     * collapses and fades out, and is dropped at the end.
     */
    void move(int progress) {
        float at = Math.min(1f, Math.max(0f, progress / 10_000f));
        boolean changed = false;
        for (int i = rows.getChildCount() - 1; i >= 0; i--) {
            Row row = (Row) rows.getChildAt(i);
            float share;
            if (row.role == Row.COMING) {
                share = at;
            } else if (row.role == Row.GOING) {
                share = 1f - at;
            } else {
                share = 1f;
            }
            if (at >= 1f) {
                if (row.role == Row.GOING) {
                    rows.removeViewAt(i);
                    changed = true;
                    continue;
                }
                row.role = Row.STAYING;
            }
            if (row.share != share) {
                row.share = share;
                changed = true;
            }
            row.turning(at);
        }
        if (changed) {
            rows.requestLayout();
        }
    }

    /** The icons arrived or changed: each row shows its own. */
    void refreshIcons() {
        for (int i = 0; i < rows.getChildCount(); i++) {
            ((Row) rows.getChildAt(i)).icon(icons);
        }
    }

    /** The theme's colours (THEME-03). */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        explainer.colour(palette);
        paint();
    }

    private void paint() {
        if (palette == null) {
            return;
        }
        section.colour(palette.dim, palette.divider);
        clear.setTextColor(palette.accent);
        clear.setBackground(SettingsRows.ripple(palette.foreground));
        empty.setTextColor(palette.dim);
        for (int i = 0; i < rows.getChildCount(); i++) {
            ((Row) rows.getChildAt(i)).colour(palette);
        }
    }

    private int dp(float value) {
        return Math.round(value * density);
    }

    private static LayoutParams matchWidth() {
        return new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
    }

    private static LayoutParams wrap() {
        return new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
    }

    private static int parseInt(String field, int otherwise) {
        try {
            return Integer.parseInt(field);
        } catch (NumberFormatException e) {
            return otherwise;
        }
    }

    private static long parseLong(String field) {
        try {
            return Long.parseLong(field);
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    /**
     * The rows, one under another, each taking its {@link Row#share} of its height and of the
     * gap below it. A row coming in shows its bottom first, so it slides down from above; a row
     * going is cut off from below, so it collapses.
     */
    private static final class Rows extends ViewGroup {
        private final Rect clip = new Rect();

        Rows(Context context) {
            super(context);
        }

        @Override
        protected void onMeasure(int widthSpec, int heightSpec) {
            int width = MeasureSpec.getSize(widthSpec);
            int childWidth = MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY);
            int childHeight = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED);
            int height = 0;
            for (int i = 0; i < getChildCount(); i++) {
                Row row = (Row) getChildAt(i);
                row.measure(childWidth, childHeight);
                height += slot(row) + gap(row);
            }
            setMeasuredDimension(width, resolveSize(height, heightSpec));
        }

        @Override
        protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
            int width = right - left;
            int y = 0;
            for (int i = 0; i < getChildCount(); i++) {
                Row row = (Row) getChildAt(i);
                int full = row.getMeasuredHeight();
                int slot = slot(row);
                row.layout(0, y, width, y + full);
                if (slot >= full) {
                    row.setTranslationY(0);
                    row.setClipBounds(null);
                } else if (row.role == Row.GOING) {
                    row.setTranslationY(0);
                    clip.set(0, 0, width, slot);
                    row.setClipBounds(clip);
                } else {
                    row.setTranslationY(slot - full);
                    clip.set(0, full - slot, width, full);
                    row.setClipBounds(clip);
                }
                row.setAlpha(row.share);
                y += slot + gap(row);
            }
        }

        private static int slot(Row row) {
            return Math.round(row.getMeasuredHeight() * row.share);
        }

        private static int gap(Row row) {
            return Math.round(row.gapBelow * row.share);
        }
    }

    /**
     * One app's group (EVT-04), a card on the surface with 14 dp corners (ADR 0045): its accent
     * stripe (EVT-09), icon, a first line with the app's name, the count and how long ago, its
     * newest notification's title and text in at most two lines, and a chevron that turns as a
     * group of several expands. Or one notification of the expanded group, joined below it
     * (EVT-06): its title with how long ago, and its text. A row that stands for one notification
     * offers its actions as pills under its text (EVT-14). Screen readers read either as one
     * item, with the actions as its own (A11Y-01, A11Y-05).
     */
    private final class Row extends LinearLayout {
        static final int STAYING = 0;
        static final int COMING = 1;
        static final int GOING = 2;

        private final GradientDrawable card = new GradientDrawable();
        private final Paint stripe = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint rule = new Paint();
        private final RectF stripeAt = new RectF();
        private final LinearLayout main;
        private final ImageView image;
        private final LinearLayout meta;
        private final TextView name;
        private final TextView count;
        private final GradientDrawable countDisc = new GradientDrawable();
        private final TextView age;
        private final LinearLayout titleLine;
        private final TextView title;
        private final TextView itemAge;
        private final TextView message;
        private final ImageView chevron;
        private final LinearLayout actionRow;
        private final TextView[] pills = new TextView[ACTIONS];
        int role = STAYING;
        /** How much of its height it takes, from 0 to 1 (ANIM-20). */
        float share = 1f;
        /** The gap below it, in px: none while the next row is joined to it. */
        int gapBelow;
        String label = "";
        /** The app's name as screen readers read it (A11Y-01). */
        String spoken = "";
        private long profile;
        private String packageName = "";
        private String activity = "";
        private String said = "";
        private String titleText = "";
        private String text = "";
        private final String[] actions = new String[ACTIONS];
        private int offered;
        private boolean notification;
        private boolean expanded;
        private boolean joinedBelow;
        private int notifications = 1;
        /** The chevron's turn as the change started and as it ends, in degrees (ANIM-20). */
        private float turnFrom;
        private float turnTo;

        Row(Context context) {
            super(context);
            setOrientation(VERTICAL);
            setMinimumHeight(dp(A11y.TARGET_DP));
            setScreenReaderFocusable(true);
            setWillNotDraw(false);
            // The stripe stays inside the card's corners.
            setClipToOutline(true);
            // Not long-clickable: HomeViews times the long-press, so Android starts no second
            // timer (ADR 0013).
            setOnClickListener(view -> tapped());

            main = new LinearLayout(context);
            main.setOrientation(HORIZONTAL);
            addView(main, matchWidth());

            image = new ImageView(context);
            image.setScaleType(ImageView.ScaleType.FIT_CENTER);
            image.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            LayoutParams imageParams = new LayoutParams(dp(ICON_DP), dp(ICON_DP));
            imageParams.setMarginEnd(dp(GAP_DP));
            main.addView(image, imageParams);

            LinearLayout texts = new LinearLayout(context);
            texts.setOrientation(VERTICAL);
            main.addView(texts, new LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f));

            // The app's name, the count and how long ago, in one line: a long name gives way to
            // the other two.
            meta = new LinearLayout(context) {
                @Override
                protected void onMeasure(int widthSpec, int heightSpec) {
                    int others = 0;
                    int unspecified = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED);
                    for (View other : new View[] {count, age}) {
                        if (other.getVisibility() != GONE) {
                            other.measure(unspecified, unspecified);
                            others += other.getMeasuredWidth() + dp(6);
                        }
                    }
                    int room = Math.max(0, MeasureSpec.getSize(widthSpec) - others);
                    if (name.getMaxWidth() != room) {
                        name.setMaxWidth(room);
                    }
                    super.onMeasure(widthSpec, heightSpec);
                }
            };
            meta.setOrientation(HORIZONTAL);
            meta.setGravity(Gravity.CENTER_VERTICAL);
            meta.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
            name = line(context, META_SP);
            name.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
            meta.addView(name, new LayoutParams(LayoutParams.WRAP_CONTENT,
                    LayoutParams.WRAP_CONTENT, 0f));
            count = line(context, COUNT_SP);
            count.setTypeface(Typeface.create(Typeface.DEFAULT, BOLD, false));
            count.setGravity(Gravity.CENTER);
            count.setMinWidth(dp(COUNT_DP));
            count.setMinHeight(dp(COUNT_DP));
            count.setPadding(dp(5), 0, dp(5), 0);
            countDisc.setCornerRadius(dp(COUNT_DP) / 2f);
            count.setBackground(countDisc);
            LayoutParams countParams = wrap();
            countParams.setMarginStart(dp(6));
            meta.addView(count, countParams);
            age = line(context, META_SP);
            age.setGravity(Gravity.END);
            LayoutParams ageParams = new LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f);
            ageParams.setMarginStart(dp(6));
            meta.addView(age, ageParams);
            texts.addView(meta, matchWidth());

            titleLine = new LinearLayout(context);
            titleLine.setOrientation(HORIZONTAL);
            titleLine.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
            title = line(context, TITLE_SP);
            title.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
            titleLine.addView(title, new LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f));
            itemAge = line(context, ITEM_AGE_SP);
            LayoutParams itemAgeParams = wrap();
            itemAgeParams.setMarginStart(dp(GAP_DP));
            itemAgeParams.gravity = Gravity.TOP;
            titleLine.addView(itemAge, itemAgeParams);
            LayoutParams titleParams = matchWidth();
            titleParams.topMargin = dp(1);
            texts.addView(titleLine, titleParams);

            message = line(context, TEXT_SP);
            message.setSingleLine(false);
            message.setMaxLines(2);
            message.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            texts.addView(message, matchWidth());

            // The actions it offers, as ghost pills (EVT-14), in the app's order: a screen
            // reader reaches them after the row, as a keyboard does (A11Y-06).
            actionRow = new LinearLayout(context);
            actionRow.setOrientation(HORIZONTAL);
            for (int i = 0; i < ACTIONS; i++) {
                int action = i;
                TextView pill = Pills.make(context, 0, Pills.SMALL);
                pill.setSingleLine(true);
                pill.setEllipsize(TextUtils.TruncateAt.END);
                pill.setOnClickListener(view -> actionTapped(action, view));
                LayoutParams pillParams = wrap();
                pillParams.setMarginEnd(dp(8));
                actionRow.addView(pill, pillParams);
                pills[i] = pill;
            }
            LayoutParams actionParams = matchWidth();
            actionParams.topMargin = dp(4);
            texts.addView(actionRow, actionParams);

            chevron = new ImageView(context);
            chevron.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            LayoutParams chevronParams = new LayoutParams(dp(CHEVRON_DP), dp(CHEVRON_DP));
            chevronParams.setMarginStart(dp(8));
            chevronParams.topMargin = dp(18);
            main.addView(chevron, chevronParams);

            stripe.setStyle(Paint.Style.FILL);
            rule.setStrokeWidth(Math.max(1f, density));
        }

        private TextView line(Context context, float sp) {
            TextView line = new TextView(context);
            line.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
            line.setSingleLine(true);
            line.setEllipsize(TextUtils.TruncateAt.END);
            line.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            return line;
        }

        /** Takes on the row whose fields start at {@code at}. */
        void bind(String[] fields, int at) {
            Resources res = getResources();
            label = field(fields, at + 1);
            int flags = parseInt(field(fields, at + 2), 0);
            boolean work = (flags & WORK) != 0;
            boolean wasExpanded = expanded;
            notification = (flags & NOTIFICATION) != 0;
            expanded = (flags & EXPANDED) != 0;
            packageName = field(fields, at + 3);
            activity = field(fields, at + 4);
            profile = parseLong(field(fields, at + 5));
            // The Rust app always sends the colours; without one, nothing shows.
            int marker = parseInt(field(fields, at + 6), 0);
            stripe.setColor(marker);
            countDisc.setColor(marker);
            notifications = Math.max(1, parseInt(field(fields, at + 7), 1));
            titleText = field(fields, at + 8);
            text = field(fields, at + 9);
            int unit = parseInt(field(fields, at + 10), Ages.JUST_NOW);
            int ago = parseInt(field(fields, at + 11), 0);
            name.setTextColor(parseInt(field(fields, at + 12), 0));
            count.setTextColor(parseInt(field(fields, at + 13), 0));
            offered = 0;
            for (int i = 0; i < ACTIONS; i++) {
                String action = field(fields, at + 14 + i);
                actions[i] = action;
                if (!action.isEmpty() && offered == i) {
                    offered++;
                }
            }

            // A group's row, or a notification's joined below it.
            image.setVisibility(notification ? GONE : VISIBLE);
            meta.setVisibility(notification ? GONE : VISIBLE);
            chevron.setVisibility(notification ? GONE : expandable() ? VISIBLE : INVISIBLE);
            int start = notification ? dp(MARGIN_DP + ICON_DP + GAP_DP) : dp(MARGIN_DP);
            int vertical = dp(notification ? 8 : GAP_DP);
            main.setPaddingRelative(start, vertical, dp(notification ? MARGIN_DP : GAP_DP),
                    vertical);
            name.setText(label);
            // In the locale's digits, such as ٣ in Arabic (L10N-03); only for a group of
            // several.
            count.setText(NumberFormat.getIntegerInstance().format(notifications));
            count.setVisibility(expandable() ? VISIBLE : GONE);
            String brief = Ages.ago(res, unit, ago, false);
            age.setText(brief);
            itemAge.setText(brief);
            itemAge.setVisibility(notification ? VISIBLE : GONE);
            title.setText(titleText);
            boolean titled = !titleText.isEmpty() || notification;
            titleLine.setVisibility(titled ? VISIBLE : GONE);
            message.setText(text);
            message.setVisibility(text.isEmpty() ? GONE : VISIBLE);
            for (int i = 0; i < ACTIONS; i++) {
                pills[i].setText(actions[i]);
                pills[i].setVisibility(i < offered ? VISIBLE : GONE);
                pills[i].setEnabled(role != GOING);
            }
            actionRow.setVisibility(offered > 0 ? VISIBLE : GONE);
            main.setPaddingRelative(main.getPaddingStart(), main.getPaddingTop(),
                    main.getPaddingEnd(), offered > 0 ? vertical / 2 : vertical);

            // The chevron turns from where it was to where it goes, with the rows (ANIM-20).
            turnFrom = role == COMING ? turn(expanded) : turn(wasExpanded);
            turnTo = turn(expanded);
            chevron.setRotation(turnFrom);

            said = said();
            String app = A11y.appName(res, label, work);
            spoken = app;
            String description;
            if (notification) {
                description = said.isEmpty() ? app : said;
            } else if (expanded) {
                description = res.getQuantityString(R.plurals.events_group_expanded_description,
                        notifications, app, notifications);
            } else {
                description = res.getQuantityString(R.plurals.events_group_description,
                        notifications, app, notifications, said);
            }
            description = res.getString(R.string.events_row_age, description,
                    Ages.ago(res, unit, ago, true));
            A11y.describe(this, description, expandable()
                    ? res.getString(expanded ? R.string.events_expanded : R.string.events_collapsed)
                    : null);
            setClickable(role != GOING);
        }

        private float turn(boolean open) {
            return open ? 180f : 0f;
        }

        /** The chevron {@code at} of the way through the rows' change, from 0 to 1. */
        void turning(float at) {
            chevron.setRotation(turnFrom + (turnTo - turnFrom) * at);
        }

        /**
         * Joins the card to the rows above and below it: a notification's row hangs below its
         * group's, and the last of them closes the card.
         */
        void join(boolean below) {
            joinedBelow = below;
            float corner = dp(CORNER_DP);
            float top = notification ? 0f : corner;
            float bottom = below ? 0f : corner;
            card.setCornerRadii(new float[] {top, top, top, top, bottom, bottom, bottom, bottom});
            gapBelow = below ? 0 : dp(ROW_GAP_DP);
            invalidateOutline();
            invalidate();
        }

        /** A group of several, which a tap expands or collapses rather than opens. */
        private boolean expandable() {
            return !notification && notifications > 1;
        }

        /** The title and the text, either alone if the other is empty. */
        private String said() {
            if (titleText.isEmpty() || text.isEmpty()) {
                return titleText.isEmpty() ? text : titleText;
            }
            return getResources().getString(R.string.events_title_text, titleText, text);
        }

        private void tapped() {
            int index = shown.indexOf(this);
            if (index < 0 || role == GOING) {
                return;
            }
            int[] at = new int[2];
            getLocationOnScreen(at);
            listener.tapped(index, new Rect(at[0], at[1], at[0] + getWidth(),
                    at[1] + getHeight()));
        }

        /** Action {@code action}'s pill was tapped, or a screen reader chose it (EVT-14). */
        private void actionTapped(int action, View pill) {
            int index = shown.indexOf(this);
            if (index < 0 || role == GOING || action >= offered) {
                return;
            }
            int[] at = new int[2];
            pill.getLocationOnScreen(at);
            listener.actionTapped(index, action, new Rect(at[0], at[1], at[0] + pill.getWidth(),
                    at[1] + pill.getHeight()));
        }

        void icon(AppIcons icons) {
            Drawable icon = icons.get(profile, packageName, activity);
            image.setImageDrawable(icon);
        }

        void colour(Palette palette) {
            card.setColor(palette.surface);
            setBackground(new RippleDrawable(SettingsRows.pressed(palette.foreground), card,
                    null));
            rule.setColor(palette.divider);
            age.setTextColor(palette.dim);
            itemAge.setTextColor(palette.dim);
            title.setTextColor(palette.foreground);
            message.setTextColor(palette.dim);
            chevron.setImageDrawable(
                    Glyphs.tinted(getContext(), R.drawable.glyph_chevron, palette.dim));
            for (TextView pill : pills) {
                Pills.colour(pill, Pills.GHOST, palette);
            }
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            boolean rtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
            if (notification) {
                // A hairline between the notifications of the card.
                canvas.drawLine(0, 0, getWidth(), 0, rule);
                return;
            }
            // The app's accent, at the card's start (EVT-09).
            float width = dp(STRIPE_WIDTH_DP);
            float top = dp(GAP_DP);
            float left = rtl ? getWidth() - width : 0f;
            stripeAt.set(left, top, left + width, top + dp(STRIPE_HEIGHT_DP));
            canvas.drawRoundRect(stripeAt, width, width, stripe);
        }

        // A tap opens or expands, the long-press's menu is an action, and so is each of the
        // notification's actions (A11Y-05, EVT-14).
        @Override
        public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
            super.onInitializeAccessibilityNodeInfo(info);
            if (role == GOING) {
                return;
            }
            int click = expandable()
                    ? (expanded ? R.string.action_collapse : R.string.action_expand)
                    : R.string.action_open_notification;
            info.addAction(new AccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK,
                    getResources().getString(click)));
            if (expandable()) {
                info.addAction(expanded
                        ? AccessibilityAction.ACTION_COLLAPSE
                        : AccessibilityAction.ACTION_EXPAND);
            }
            info.setLongClickable(true);
            info.addAction(new AccessibilityAction(AccessibilityNodeInfo.ACTION_LONG_CLICK,
                    getResources().getString(R.string.action_app_menu)));
            for (int i = 0; i < offered; i++) {
                info.addAction(new AccessibilityAction(ACTION_IDS[i], actions[i]));
            }
        }

        @Override
        public boolean performAccessibilityAction(int action, Bundle arguments) {
            if (role != GOING) {
                if (action == AccessibilityNodeInfo.ACTION_LONG_CLICK) {
                    int index = shown.indexOf(this);
                    return index >= 0 && listener.menuRequested(index);
                }
                if ((action == AccessibilityNodeInfo.ACTION_EXPAND && expandable() && !expanded)
                        || (action == AccessibilityNodeInfo.ACTION_COLLAPSE && expanded)) {
                    tapped();
                    return true;
                }
                for (int i = 0; i < offered; i++) {
                    if (action == ACTION_IDS[i]) {
                        actionTapped(i, pills[i]);
                        return true;
                    }
                }
            }
            return super.performAccessibilityAction(action, arguments);
        }
    }

    private static String field(String[] fields, int at) {
        String value = at < fields.length ? fields[at] : null;
        return value == null ? "" : value;
    }
}
