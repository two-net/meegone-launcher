package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.text.Layout;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The top of Events (EVT-01, EVT-02, ADR 0019): today's weekday in large, thin type, the date
 * under it in light, secondary type, and, while an alarm is set, a chip on the surface with the
 * alarm glyph and its time, which opens the app that set it (ADR 0045).
 *
 * <p>The Rust app writes the text in the device's language and 12- or 24-hour setting (L10N-03),
 * and this view reads it again only when the frame's revision changes. It needs no notification
 * access (EVT-03).
 */
final class EventsHeader extends LinearLayout {
    // The fields of nativeEventsHeader, mirrored in src/android.rs: the weekday, the day and
    // month, and when the next alarm rings, or empty.
    static final int FIELDS = 3;
    /** The weekday and the date (ADR 0045); sp, so they scale with the system font size. */
    private static final float WEEKDAY_SP = 40f;
    private static final float DATE_SP = 21f;
    /** The alarm chip's text. */
    private static final float ALARM_SP = 13.5f;
    /** Thin for the weekday, light for the date (ADR 0045). */
    private static final int THIN = 200;
    private static final int LIGHT = 300;
    /** The side margins (SRS 5.2), inside the page's safe area. */
    private static final float MARGIN_DP = 16f;
    private static final float TOP_DP = 8f;
    /** The alarm chip: as tall as its text and padding, its glyph, and its corners. */
    private static final float CHIP_DP = 30f;
    private static final float GLYPH_DP = 16f;

    private final TextView weekday;
    private final TextView dayMonth;
    private final TextView alarm;
    private final GradientDrawable chip = new GradientDrawable();
    private Palette palette;

    EventsHeader(Context context, Runnable openAlarm) {
        super(context);
        float density = getResources().getDisplayMetrics().density;
        int margin = Math.round(MARGIN_DP * density);
        setOrientation(VERTICAL);
        setPadding(margin, Math.round(TOP_DP * density), margin, 0);

        // Screen readers read the date as one heading, e.g. "Tuesday, 17 November".
        LinearLayout date = new LinearLayout(context);
        date.setOrientation(VERTICAL);
        date.setScreenReaderFocusable(true);
        date.setAccessibilityHeading(true);
        weekday = large(context, WEEKDAY_SP, THIN);
        dayMonth = large(context, DATE_SP, LIGHT);
        date.addView(weekday, matchWidth());
        LayoutParams dateParams = matchWidth();
        dateParams.topMargin = Math.round(2 * density);
        date.addView(dayMonth, dateParams);
        addView(date, matchWidth());

        alarm = new TextView(context);
        alarm.setTextSize(TypedValue.COMPLEX_UNIT_SP, ALARM_SP);
        int target = Math.round(A11y.TARGET_DP * density);
        alarm.setMinHeight(target);
        alarm.setMinWidth(target);
        alarm.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        alarm.setPaddingRelative(Math.round(9 * density), 0, Math.round(12 * density), 0);
        alarm.setCompoundDrawablePadding(Math.round(7 * density));
        chip.setCornerRadius(CHIP_DP * density / 2f);
        alarm.setOnClickListener(view -> openAlarm.run());
        alarm.setAccessibilityDelegate(new AccessibilityDelegate() {
            @Override
            public void onInitializeAccessibilityNodeInfo(View host, AccessibilityNodeInfo info) {
                super.onInitializeAccessibilityNodeInfo(host, info);
                info.addAction(new AccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK,
                        getResources().getString(R.string.action_open_alarm)));
            }
        });
        alarm.setVisibility(GONE);
        LayoutParams alarmParams =
                new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        alarmParams.topMargin = Math.round(4 * density);
        addView(alarm, alarmParams);
    }

    /**
     * A line of the date. At large font sizes it wraps, hyphenating a long word, rather than
     * overlapping or being cut short (A11Y-04).
     */
    private static TextView large(Context context, float sp, int weight) {
        TextView text = new TextView(context);
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        text.setTypeface(Typeface.create(Typeface.DEFAULT, weight, false));
        text.setHyphenationFrequency(Layout.HYPHENATION_FREQUENCY_NORMAL);
        return text;
    }

    private static LayoutParams matchWidth() {
        return new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
    }

    /** Shows the header's {@link #FIELDS} fields; an empty one leaves its line out. */
    void fill(String[] fields) {
        boolean whole = fields != null && fields.length == FIELDS;
        show(weekday, whole ? fields[0] : "");
        show(dayMonth, whole ? fields[1] : "");
        String time = whole ? fields[2] : "";
        show(alarm, time.isEmpty() ? "" : getResources().getString(R.string.events_alarm, time));
    }

    private static void show(TextView line, String text) {
        line.setText(text);
        line.setVisibility(text.isEmpty() ? GONE : VISIBLE);
    }

    /**
     * The theme's colours (THEME-03): the weekday in the text colour, the date and the alarm in
     * the secondary, the alarm on the surface.
     */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        float density = getResources().getDisplayMetrics().density;
        weekday.setTextColor(palette.foreground);
        dayMonth.setTextColor(palette.dim);
        alarm.setTextColor(palette.dim);
        chip.setColor(palette.surface);
        // The chip is drawn its own height in the middle of the 48 dp target (A11Y-02).
        int inset = Math.max(0, Math.round((A11y.TARGET_DP - CHIP_DP) * density / 2f));
        alarm.setBackground(new RippleDrawable(SettingsRows.pressed(palette.foreground),
                new InsetDrawable(chip, 0, inset, 0, inset), null));
        // The inset drawable's padding replaced the chip's own.
        alarm.setPaddingRelative(Math.round(9 * density), 0, Math.round(12 * density), 0);
        Drawable glyph = Glyphs.tinted(getContext(), R.drawable.glyph_alarm, palette.dim);
        if (glyph != null) {
            int size = Math.round(GLYPH_DP * density);
            glyph.setBounds(0, 0, size, size);
        }
        alarm.setCompoundDrawablesRelative(glyph, null, null, null);
    }
}
