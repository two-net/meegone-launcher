package io.github.twonet.meegone;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.graphics.drawable.RippleDrawable;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.style.ForegroundColorSpan;
import android.text.style.RelativeSizeSpan;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.Spinner;
import android.widget.Switch;
import android.widget.TextView;
import java.util.function.Consumer;

/**
 * The rows every group of Settings is made of, so the groups look and read alike (SET-02,
 * ADR 0035, ADR 0045): a group's heading, a switch with or without a line that explains it, an
 * action, a note, a message with a button at its end, a title with its value below, and a title
 * with a dropdown at its end. Each is added to the end of a vertical group, and coloured with the
 * theme by the methods at the end (THEME-03). Rows are at least {@link #ROW_DP} tall.
 */
final class SettingsRows {
    /** A group's heading: small capitals, spaced out (ADR 0045). */
    static final float GROUP_SP = 12f;
    static final float GROUP_SPACING_EM = 0.1f;
    static final float TEXT_SP = 15.5f;
    static final float NOTE_SP = 13f;
    static final float ROW_DP = 54f;
    static final float GAP_DP = 16f;
    static final int MEDIUM = 500;
    static final int SEMIBOLD = 600;
    /** How faint a control that takes no input is drawn. */
    static final float DISABLED_ALPHA = 0.38f;
    /** A switch: a 48 × 28 dp track, and a 22 dp thumb 3 dp inside it (ADR 0045). */
    private static final float TRACK_WIDTH_DP = 48f;
    private static final float TRACK_HEIGHT_DP = 28f;
    private static final float THUMB_DP = 22f;
    private static final float THUMB_INSET_DP = 3f;
    /** The room between a switch's text and its track. */
    private static final float SWITCH_GAP_DP = 14f;
    /** A dropdown: its corners, and the share of the row it may take at most. */
    private static final float SELECT_CORNER_DP = 10f;
    private static final float SELECT_SHARE = 0.56f;

    private SettingsRows() {}

    /** Space above a group, between it and the one before. */
    static void startGroup(LinearLayout group) {
        group.setOrientation(LinearLayout.VERTICAL);
        group.setPadding(0, px(group, GAP_DP), 0, 0);
    }

    /** A group's heading, such as "Home", which screen readers can jump to. */
    static TextView heading(LinearLayout group, int text) {
        TextView heading = new TextView(group.getContext());
        heading.setText(text);
        heading.setTextSize(TypedValue.COMPLEX_UNIT_SP, GROUP_SP);
        heading.setAllCaps(true);
        heading.setLetterSpacing(GROUP_SPACING_EM);
        heading.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
        heading.setPadding(0, px(group, 2), 0, px(group, 8));
        heading.setAccessibilityHeading(true);
        group.addView(heading, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        return heading;
    }

    /**
     * An option that is on or off, its own label, so screen readers hear "Wrap-around, switch,
     * on" (A11Y-01).
     */
    static Switch switchRow(LinearLayout group, int label) {
        return switchRow(group, label, 0);
    }

    /**
     * As above, with {@code summary}, or 0 for none, in smaller text below the label, read with
     * it: "Wrap-around, Swipe past Recent to reach Events, switch, on" (A11Y-01).
     */
    static Switch switchRow(LinearLayout group, int label, int summary) {
        Toggle row = new Toggle(group.getContext(), label, summary);
        row.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP);
        row.setMinHeight(px(group, ROW_DP));
        int gap = px(group, 11);
        row.setPadding(0, gap, 0, gap);
        styleSwitch(row);
        group.addView(row, fill());
        return row;
    }

    /**
     * Draws {@code row}'s switch as a 48 × 28 dp track with a round thumb, coloured by {@link
     * #colourSwitch}. The switch is twice its thumb's width plus the track's padding wide, and
     * moves the thumb by the rest, so the thumb reports half the track less that padding as its
     * width, and draws its knob centred in it: the knob rests the same way inside each end
     * (ADR 0045).
     */
    static void styleSwitch(Switch row) {
        int trackWidth = px(row, TRACK_WIDTH_DP);
        int trackHeight = px(row, TRACK_HEIGHT_DP);
        int inset = px(row, THUMB_INSET_DP);
        int thumb = px(row, THUMB_DP);
        GradientDrawable track = new GradientDrawable();
        track.setShape(GradientDrawable.RECTANGLE);
        track.setCornerRadius(trackHeight / 2f);
        track.setSize(trackWidth, trackHeight);
        track.setPadding(inset, 0, inset, 0);
        GradientDrawable knob = new GradientDrawable();
        knob.setShape(GradientDrawable.OVAL);
        knob.setSize(thumb, thumb);
        LayerDrawable thumbDrawable = new LayerDrawable(new Drawable[] {knob});
        int width = (trackWidth - 2 * inset) / 2;
        int side = width + 2 * inset - thumb;
        int vertical = (trackHeight - thumb) / 2;
        thumbDrawable.setLayerInset(0, side / 2, vertical, side - side / 2, vertical);
        thumbDrawable.setPadding(inset, 0, inset, 0);
        row.setTrackDrawable(track);
        row.setThumbDrawable(thumbDrawable);
        row.setSwitchMinWidth(px(row, TRACK_WIDTH_DP));
        row.setShowText(false);
        row.setSwitchPadding(px(row, SWITCH_GAP_DP));
    }

    /** A line of smaller text below the row it explains, hidden until it applies. */
    static TextView note(LinearLayout group) {
        TextView note = new TextView(group.getContext());
        note.setTextSize(TypedValue.COMPLEX_UNIT_SP, NOTE_SP);
        note.setVisibility(LinearLayout.GONE);
        group.addView(note, fill());
        return note;
    }

    /** A paragraph of plain text, such as the privacy notice. */
    static TextView paragraph(LinearLayout group, int text) {
        TextView paragraph = new TextView(group.getContext());
        paragraph.setText(text);
        paragraph.setTextSize(TypedValue.COMPLEX_UNIT_SP, NOTE_SP);
        int gap = px(group, GAP_DP);
        paragraph.setPadding(0, gap / 2, 0, gap / 2);
        group.addView(paragraph, fill());
        return paragraph;
    }

    /** A whole row that does something when tapped, such as "Update now", hidden until offered. */
    static TextView action(LinearLayout group, int label) {
        TextView action = new TextView(group.getContext());
        action.setText(label);
        action.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP);
        action.setGravity(Gravity.CENTER_VERTICAL);
        action.setMinHeight(px(group, ROW_DP));
        action.setVisibility(LinearLayout.GONE);
        group.addView(action, fill());
        return action;
    }

    /** A message with a button at its end, such as Try again, hidden until it applies. */
    static LinearLayout withAction(LinearLayout group, TextView text, TextView button, int label) {
        LinearLayout row = new LinearLayout(group.getContext());
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(px(group, ROW_DP));
        row.setVisibility(LinearLayout.GONE);
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP);
        row.addView(text, new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        button(button, label);
        row.addView(button, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        group.addView(row, fill());
        return row;
    }

    /** A text button of at least 48 dp each way (A11Y-02), drawn in the accent. */
    static void button(TextView button, int label) {
        if (label != 0) {
            button.setText(label);
        }
        button.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP);
        button.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
        button.setGravity(Gravity.CENTER);
        int target = A11y.targetPx(button);
        button.setMinHeight(target);
        button.setMinWidth(target);
        int gap = px(button, GAP_DP);
        button.setPadding(gap, 0, gap, 0);
    }

    /**
     * A row with a title and its value below, such as "Version" and "0.1.0". Tapped, it does
     * what {@code tapped} says; otherwise screen readers read it as one piece of text.
     */
    static LinearLayout titled(LinearLayout group, TextView title, TextView value, int label,
            Runnable tapped) {
        LinearLayout row = new LinearLayout(group.getContext());
        row.setOrientation(LinearLayout.VERTICAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(px(group, ROW_DP));
        int gap = px(group, GAP_DP);
        row.setPadding(0, gap / 2, 0, gap / 2);
        title.setText(label);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP);
        value.setTextSize(TypedValue.COMPLEX_UNIT_SP, NOTE_SP);
        row.addView(title, fill());
        row.addView(value, fill());
        if (tapped != null) {
            row.setOnClickListener(view -> tapped.run());
        } else {
            // Read as one by screen readers, but no stop for a keyboard, where it does nothing
            // (A11Y-06).
            row.setScreenReaderFocusable(true);
        }
        group.addView(row, fill());
        return row;
    }

    /**
     * A row with a title at its start and, at its end, its value on a dropdown in the second
     * surface colour, such as "Region" and "Automatic (United Kingdom)" (WALL-05, ADR 0045). The
     * whole row is the target, read as "Region, Automatic (United Kingdom)"; tapped, it does what
     * {@code tapped} says, given the dropdown to open the list at. The value wraps rather than
     * being cut short (A11Y-04).
     */
    static Select select(LinearLayout group, int label, Consumer<TextView> tapped) {
        Context context = group.getContext();
        Select row = new Select(context);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(px(group, ROW_DP));
        int gap = px(group, 8);
        row.setPadding(0, gap, 0, gap);
        row.title.setText(label);
        row.title.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP);
        row.addView(row.title, new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.value.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f);
        int side = px(group, 10);
        row.value.setPadding(side, px(group, 8), side, px(group, 8));
        row.value.setCompoundDrawablePadding(px(group, 4));
        row.value.setBackground(row.box);
        row.box.setCornerRadius(px(group, SELECT_CORNER_DP));
        LinearLayout.LayoutParams valueParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        valueParams.setMarginStart(px(group, 14));
        row.addView(row.value, valueParams);
        // Neither part is a stop of its own: the row is the one target.
        row.value.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        row.title.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        row.setOnClickListener(view -> tapped.accept(row.value));
        group.addView(row, fill());
        return row;
    }

    /** A row made by {@link #select}: its title, and its value on the dropdown. */
    static final class Select extends LinearLayout {
        final TextView title;
        final TextView value;
        final GradientDrawable box = new GradientDrawable();

        Select(Context context) {
            super(context);
            title = new TextView(context);
            value = new TextView(context);
        }

        @Override
        protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
            int width = MeasureSpec.getSize(widthMeasureSpec);
            if (width > 0) {
                value.setMaxWidth(Math.round(width * SELECT_SHARE));
            }
            super.onMeasure(widthMeasureSpec, heightMeasureSpec);
        }

        /** Screen readers say it is a dropdown list (A11Y-01). */
        @Override
        public CharSequence getAccessibilityClassName() {
            return Spinner.class.getName();
        }

        /** Shows {@code text} as the value, read with the title (A11Y-01). */
        void show(CharSequence text) {
            if (!text.toString().contentEquals(value.getText())) {
                value.setText(text);
                setContentDescription(title.getText() + ", " + text);
            }
        }

        /** The theme's colours: the value on the second surface, with a chevron (THEME-03). */
        void colour(Palette palette) {
            title.setTextColor(palette.foreground);
            value.setTextColor(palette.foreground);
            box.setColor(palette.surface2);
            setBackground(ripple(palette.foreground));
            int chevron = px(this, 16);
            Drawable glyph =
                    Glyphs.tinted(getContext(), R.drawable.glyph_chevron, palette.foreground);
            if (glyph != null) {
                glyph.setBounds(0, 0, chevron, chevron);
            }
            value.setCompoundDrawablesRelative(null, null, glyph, null);
        }
    }

    /** The press ripple in the theme's foreground, not the device theme's (THEME-03). */
    static RippleDrawable ripple(int foreground) {
        return new RippleDrawable(pressed(foreground), null, new ColorDrawable(Color.WHITE));
    }

    /**
     * The colour of every press: the theme's foreground at 12 %, {@code PRESSED_PERCENT} in the
     * Rust app's tokens. It shows only under the finger, so it isn't held to a contrast ratio
     * (A11Y-03, ADR 0038). Focus alone draws no wash, which would stay under a keyboard's focus
     * for as long as it rests there: the focus ring shows it instead (A11Y-06, ADR 0039).
     */
    static ColorStateList pressed(int foreground) {
        int press = (foreground & 0x00FFFFFF) | 0x1F000000;
        int[][] states = {
            {android.R.attr.state_pressed}, {android.R.attr.state_focused}, {},
        };
        return new ColorStateList(states, new int[] {press, foreground & 0x00FFFFFF, press});
    }

    /**
     * A switch row in the theme's colours (THEME-03): the track in the accent when on and the
     * off colour when off, and the thumb on the accent's text colour when on and the secondary
     * text colour when off, so on and off differ in more than colour (A11Y-03, ADR 0045).
     */
    static void colourSwitch(Switch row, Palette palette) {
        int[][] states = {{android.R.attr.state_checked}, {}};
        row.setTextColor(palette.foreground);
        row.setBackground(ripple(palette.foreground));
        // The drawables styleSwitch made, coloured by state as the switch passes it on.
        if (row.getTrackDrawable() instanceof GradientDrawable) {
            ((GradientDrawable) row.getTrackDrawable()).setColor(new ColorStateList(states,
                    new int[] {palette.accent, palette.switchOff}));
        }
        if (row.getThumbDrawable() instanceof LayerDrawable
                && ((LayerDrawable) row.getThumbDrawable()).getDrawable(0)
                        instanceof GradientDrawable) {
            ((GradientDrawable) ((LayerDrawable) row.getThumbDrawable()).getDrawable(0))
                    .setColor(new ColorStateList(states,
                            new int[] {palette.onAccent, palette.dim}));
        }
        if (row instanceof Toggle) {
            ((Toggle) row).colour(palette.dim);
        }
    }

    /** A button or an action in the accent, or dim while it takes no input (THEME-03). */
    static void colourButton(TextView button, int foreground, int dim, int accent) {
        button.setTextColor(button.isEnabled() ? accent : dim);
        button.setBackground(ripple(foreground));
    }

    /** As above, from the theme's palette. */
    static void colourButton(TextView button, Palette palette) {
        colourButton(button, palette.foreground, palette.dim, palette.accent);
    }

    private static LinearLayout.LayoutParams fill() {
        return new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
    }

    private static int px(android.view.View view, float dp) {
        return Math.round(dp * view.getResources().getDisplayMetrics().density);
    }

    /** A switch whose text is its label and, below it, an optional line that explains it. */
    private static final class Toggle extends Switch {
        private final CharSequence label;
        private final CharSequence summary;
        private int summaryColour;

        Toggle(Context context, int label, int summary) {
            super(context);
            this.label = context.getText(label);
            this.summary = summary != 0 ? context.getText(summary) : null;
            show();
        }

        void colour(int dim) {
            if (summary != null && dim != summaryColour) {
                summaryColour = dim;
                show();
            }
        }

        private void show() {
            if (summary == null) {
                setText(label);
                return;
            }
            SpannableStringBuilder text = new SpannableStringBuilder(label).append('\n');
            int start = text.length();
            text.append(summary);
            text.setSpan(new RelativeSizeSpan(NOTE_SP / TEXT_SP), start, text.length(),
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            if (summaryColour != 0) {
                text.setSpan(new ForegroundColorSpan(summaryColour), start, text.length(),
                        Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            setText(text);
        }
    }
}
