package io.github.twonet.meegone;

import android.content.Context;
import android.view.Gravity;
import android.widget.TextView;

/**
 * Pills floating at the foot of the home views (ADR 0045): edit mode's Done and Sort A–Z, or
 * close mode's Clear all. They rise in and sink away with the mode (ANIM-29); while they leave,
 * a touch goes to what is under them. Side by side in the middle, or one above the other at a
 * large font size (A11Y-04).
 */
final class PillBar extends Layer {
    private final ButtonRow row;
    private Palette palette;

    PillBar(Context context) {
        super(context);
        row = new ButtonRow(context);
        addView(row, new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT,
                Gravity.CENTER_HORIZONTAL));
        setVisibility(GONE);
    }

    /** Adds a pill labelled {@code label}, at the end, that does {@code tapped}. */
    TextView add(int label, Runnable tapped) {
        TextView pill = Pills.make(getContext(), label, Pills.BAR);
        pill.setOnClickListener(view -> tapped.run());
        row.addView(pill);
        return pill;
    }

    /**
     * Draws its pills in the theme's colours: the first {@link Pills#INVERTED}, the others
     * {@link Pills#GHOST}, each with the theme's shadow.
     */
    void colour(Palette palette) {
        if (palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        for (int i = 0; i < row.getChildCount(); i++) {
            TextView pill = (TextView) row.getChildAt(i);
            Pills.colour(pill, i == 0 ? Pills.INVERTED : Pills.GHOST, palette);
            palette.lift(pill, 4f);
        }
    }

    /**
     * Rises in and sinks away as the frame says: {@code progress} from 0 to 10 000 and past it
     * where it overshoots, {@code riseCentiDp} how far below its place it starts.
     */
    void present(int progress, boolean shown, int riseCentiDp) {
        if (!present(progress, shown)) {
            return;
        }
        float density = getResources().getDisplayMetrics().density;
        setAlpha(opacity(progress));
        setTranslationY((1f - progress / 10_000f) * riseCentiDp / 100f * density);
    }
}
