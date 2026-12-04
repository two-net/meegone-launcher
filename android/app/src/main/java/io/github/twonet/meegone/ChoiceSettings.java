package io.github.twonet.meegone;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.graphics.drawable.StateListDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.TextView;

/**
 * A Settings item that is one of a few choices (SET-02), as a segmented control under its title
 * (ADR 0045): Appearance → Theme, System, Light or Dark (THEME-01, ADR 0033), and Recent → Time
 * window, 12 hours, 24 hours or 3 days (REC-11, ADR 0026), each under its group's heading. Inside
 * a group with other items, such as Home → "Home button opens" (HOME-06, ADR 0035), it has no
 * heading of its own. A choice takes effect at once (SET-03).
 *
 * <p>The segments sit side by side on a track in the second surface colour, the chosen one on a
 * pill in the surface colour with its label in the accent. When a label doesn't fit its share of
 * the width, as at a large font size or in a long translation, they stack one above another
 * instead, so none is cut short (A11Y-04). They are radio buttons in a radio group either way, so
 * screen readers hear "24 hours, radio button, checked, 2 of 3" under the "Time window" heading
 * (A11Y-01), and each is a 48 dp target (A11Y-02).
 */
final class ChoiceSettings extends LinearLayout {
    /** A choice was made: one of the values the item was made with. */
    interface Choice {
        void chosen(int value);
    }

    private static final float LABEL_SP = 13.5f;
    /** The track's corners and the chosen pill's, the room around the pills, and between them. */
    private static final float TRACK_CORNER_DP = 12f;
    private static final float PILL_CORNER_DP = 9f;
    private static final float INSET_DP = 3f;
    private static final float GAP_DP = 2f;

    private final int[] values;
    /** The group's heading, or null inside a group that has its own. */
    private final TextView group;
    private final TextView title;
    private final Segments choices;
    private final RadioButton[] buttons;
    private final GradientDrawable track = new GradientDrawable();
    private final GradientDrawable[] pills;
    private Palette palette;

    /**
     * An item headed {@code group}, or 0 for none, and {@code title}, offering {@code values}
     * with the matching {@code labels}, string resources, as the Rust app numbers them.
     */
    ChoiceSettings(Context context, int group, int title, int[] values, int[] labels,
            Choice choice) {
        this(context, group, title, values, texts(context, labels), choice);
    }

    /** As above, with each label written out, such as one with a number in it (L10N-03). */
    ChoiceSettings(Context context, int group, int title, int[] values, CharSequence[] labels,
            Choice choice) {
        super(context);
        this.values = values.clone();
        setOrientation(VERTICAL);
        if (group != 0) {
            SettingsRows.startGroup(this);
            this.group = SettingsRows.heading(this, group);
        } else {
            this.group = null;
        }
        this.title = new TextView(context);
        this.title.setText(title);
        this.title.setTextSize(TypedValue.COMPLEX_UNIT_SP, SettingsRows.TEXT_SP);
        this.title.setAccessibilityHeading(true);
        this.title.setId(generateViewId());
        LayoutParams titleParams = new LayoutParams(
                LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        titleParams.topMargin = dp(11);
        addView(this.title, titleParams);

        choices = new Segments(context);
        choices.setId(generateViewId());
        int edge = dp(INSET_DP) - dp(GAP_DP / 2);
        choices.setPadding(edge, 0, edge, 0);
        track.setCornerRadius(dp(TRACK_CORNER_DP));
        choices.setBackground(track);
        this.title.setLabelFor(choices.getId());
        buttons = new RadioButton[values.length];
        pills = new GradientDrawable[values.length];
        for (int i = 0; i < values.length; i++) {
            RadioButton button = new RadioButton(context);
            button.setId(generateViewId());
            button.setText(labels[i]);
            button.setButtonDrawable(null);
            button.setGravity(Gravity.CENTER);
            button.setTextAlignment(TEXT_ALIGNMENT_CENTER);
            button.setTextSize(TypedValue.COMPLEX_UNIT_SP, LABEL_SP);
            button.setTypeface(Typeface.create(Typeface.DEFAULT, SettingsRows.MEDIUM, false));
            button.setMinHeight(A11y.targetPx(button));
            button.setMinimumHeight(A11y.targetPx(button));
            int side = dp(8);
            button.setPadding(side, 0, side, 0);
            int value = values[i];
            // A click, unlike a change of state, comes only from the user.
            button.setOnClickListener(view -> choice.chosen(value));
            buttons[i] = button;
            pills[i] = new GradientDrawable();
            pills[i].setCornerRadius(dp(PILL_CORNER_DP));
            choices.addView(button);
        }
        choices.lay(HORIZONTAL);
        LayoutParams choicesParams = new LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
        choicesParams.topMargin = dp(8);
        choicesParams.bottomMargin = dp(11);
        addView(choices, choicesParams);
    }

    private static CharSequence[] texts(Context context, int[] labels) {
        CharSequence[] texts = new CharSequence[labels.length];
        for (int i = 0; i < labels.length; i++) {
            texts[i] = context.getText(labels[i]);
        }
        return texts;
    }

    private int dp(float value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    /**
     * Checks the value the Rust app says is chosen. A tap checks its button at once, so this
     * also puts the check back when the choice couldn't be saved.
     */
    void show(int value) {
        int checked = -1;
        for (int i = 0; i < values.length; i++) {
            if (values[i] == value) {
                checked = buttons[i].getId();
            }
        }
        if (choices.getCheckedRadioButtonId() != checked) {
            if (checked == -1) {
                choices.clearCheck();
            } else {
                choices.check(checked);
            }
        }
    }

    /**
     * The theme's colours (THEME-03), down to the press ripple, which would otherwise come from
     * the device's theme rather than MeeGone's: the labels in the primary text colour on the
     * track, and the chosen one in the accent on its pill (A11Y-03).
     */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        if (group != null) {
            group.setTextColor(palette.dim);
        }
        title.setTextColor(palette.foreground);
        track.setColor(palette.surface2);
        int[][] states = {{android.R.attr.state_checked}, {}};
        ColorStateList labels = new ColorStateList(states,
                new int[] {palette.accent, palette.foreground});
        int across = dp(GAP_DP / 2);
        int down = dp(INSET_DP);
        for (int i = 0; i < buttons.length; i++) {
            pills[i].setColor(palette.surface);
            StateListDrawable chosen = new StateListDrawable();
            chosen.addState(new int[] {android.R.attr.state_checked},
                    new InsetDrawable(pills[i], across, down, across, down));
            GradientDrawable mask = new GradientDrawable();
            mask.setCornerRadius(dp(PILL_CORNER_DP));
            mask.setColor(palette.foreground);
            buttons[i].setBackground(new RippleDrawable(SettingsRows.pressed(palette.foreground),
                    chosen, new InsetDrawable(mask, across, down, across, down)));
            buttons[i].setTextColor(labels);
        }
    }

    /**
     * The radio group that lays its buttons side by side, each an equal share of the width, while
     * every label fits its share, and one above another otherwise.
     */
    private static final class Segments extends RadioGroup {
        Segments(Context context) {
            super(context);
        }

        @Override
        protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
            int count = getChildCount();
            if (count > 0 && MeasureSpec.getMode(widthMeasureSpec) != MeasureSpec.UNSPECIFIED) {
                int share = (MeasureSpec.getSize(widthMeasureSpec) - getPaddingLeft()
                        - getPaddingRight()) / count;
                int unbounded = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED);
                boolean fits = true;
                for (int i = 0; i < count; i++) {
                    View child = getChildAt(i);
                    child.measure(unbounded, unbounded);
                    fits &= child.getMeasuredWidth() <= share;
                }
                lay(fits ? HORIZONTAL : VERTICAL);
            }
            super.onMeasure(widthMeasureSpec, heightMeasureSpec);
        }

        /** Lays the buttons out side by side, sharing the width, or stacked, each full width. */
        void lay(int orientation) {
            if (getOrientation() == orientation && getChildAt(0) != null
                    && getChildAt(0).getLayoutParams() instanceof RadioGroup.LayoutParams
                    && ((RadioGroup.LayoutParams) getChildAt(0).getLayoutParams()).weight
                            == (orientation == HORIZONTAL ? 1f : 0f)) {
                return;
            }
            setOrientation(orientation);
            for (int i = 0; i < getChildCount(); i++) {
                RadioGroup.LayoutParams params = orientation == HORIZONTAL
                        ? new RadioGroup.LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f)
                        : new RadioGroup.LayoutParams(
                                LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
                getChildAt(i).setLayoutParams(params);
            }
        }
    }
}
