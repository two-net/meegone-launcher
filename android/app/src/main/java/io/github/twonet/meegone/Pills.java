package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.widget.TextView;

/**
 * MeeGone's pill buttons (SRS 5.2, ADR 0045). A pill is drawn smaller than its touch target,
 * which is at least 48 dp each way (A11Y-02). Its label is in one of the pairings the Rust app's
 * tests hold to 4.5:1, also while it is pressed (A11Y-03):
 *
 * <ul>
 *   <li>{@link #FILLED}: the label on the accent, for what a screen asks of the user, such as
 *       Allow;
 *   <li>{@link #GHOST}: the text colour on the raised surface, for the other choices;
 *   <li>{@link #INVERTED}: the background's colour on the text colour, floating at the foot of
 *       the views, such as Done.
 * </ul>
 */
final class Pills {
    static final int FILLED = 0;
    static final int GHOST = 1;
    static final int INVERTED = 2;
    /** Sizes: in a row of choices, a small one, one across the screen, and at the foot. */
    static final int NORMAL = 0;
    static final int SMALL = 1;
    static final int BIG = 2;
    static final int BAR = 3;
    private static final float[] TEXT_SP = {14f, 13.5f, 16f, 15f};
    /** How tall each size is drawn, inside its 48 dp target. */
    private static final float[] HEIGHT_DP = {40f, 36f, 48f, 44f};
    private static final float[] SIDE_DP = {18f, 14f, 18f, 24f};
    /** Space each side of a pill at the foot, between it and the next. */
    private static final float[] GAP_DP = {0f, 0f, 0f, 5f};
    private static final int SEMIBOLD = 600;

    private Pills() {}

    /** A pill of {@code size} labelled {@code label}, a string resource, or unlabelled for 0. */
    static TextView make(Context context, int label, int size) {
        TextView pill = new TextView(context);
        if (label != 0) {
            pill.setText(label);
        }
        pill.setTag(R.id.pill_size, size);
        pill.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP[size]);
        pill.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
        pill.setGravity(Gravity.CENTER);
        pill.setSingleLine(false);
        pill.setMaxLines(2);
        int target = A11y.targetPx(pill);
        pill.setMinHeight(target);
        pill.setMinimumHeight(target);
        pill.setMinWidth(target);
        pill.setMinimumWidth(target);
        pad(pill);
        return pill;
    }

    /** Draws {@code pill} as {@code style} in the theme's colours (THEME-03). */
    static void colour(TextView pill, int style, Palette palette) {
        int fill;
        int text;
        switch (style) {
            case FILLED:
                fill = palette.accent;
                text = palette.onAccent;
                break;
            case INVERTED:
                fill = palette.foreground;
                text = palette.background;
                break;
            default:
                fill = palette.surface2;
                text = palette.foreground;
                break;
        }
        float density = pill.getResources().getDisplayMetrics().density;
        int size = size(pill);
        int target = A11y.targetPx(pill);
        int inset = Math.max(0, (target - Math.round(HEIGHT_DP[size] * density)) / 2);
        int gap = Math.round(GAP_DP[size] * density);
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(fill);
        shape.setCornerRadius(HEIGHT_DP[size] * density / 2f);
        // The press is a wash of the label's colour, which keeps its contrast (A11Y-03).
        pill.setBackground(new RippleDrawable(SettingsRows.pressed(text),
                new InsetDrawable(shape, gap, inset, gap, inset), null));
        pill.setTextColor(text);
        // The inset drawable's padding replaced the pill's own.
        pad(pill);
    }

    private static int size(TextView pill) {
        Object size = pill.getTag(R.id.pill_size);
        return size instanceof Integer ? (Integer) size : NORMAL;
    }

    private static void pad(TextView pill) {
        float density = pill.getResources().getDisplayMetrics().density;
        int size = size(pill);
        int side = Math.round((SIDE_DP[size] + GAP_DP[size]) * density);
        int edge = Math.round(4 * density);
        pill.setPaddingRelative(side, edge, side, edge);
    }
}
