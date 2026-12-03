package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.drawable.Drawable;

/**
 * MeeGone's own line glyphs (ADR 0045, ASSETS.md): 24 dp vector drawables drawn in one stroke,
 * tinted with a colour of the theme. Back and the leaving arrow mirror right to left
 * (L10N-02). A glyph never stands alone for what a control does: its text or its description
 * names it (A11Y-01).
 */
final class Glyphs {
    private Glyphs() {}

    /** Glyph {@code id}, a {@code R.drawable.glyph_*}, in {@code colour}. */
    static Drawable tinted(Context context, int id, int colour) {
        Drawable glyph = context.getDrawable(id);
        if (glyph == null) {
            return null;
        }
        glyph = glyph.mutate();
        glyph.setTint(colour);
        return glyph;
    }
}
