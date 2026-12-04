package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The card that asks for special access (ONB-02): the view's glyph on an accent tile, a title,
 * one plain sentence saying what MeeGone reads and why, and a filled pill that opens the
 * system's access screen. It sits on the surface colour with 16 dp corners (ADR 0045). Events
 * asks for notification access with it (EVT-03, ADR 0020), and Recent for usage access (REC-02,
 * ADR 0023).
 */
final class AccessCard extends LinearLayout {
    private static final float TITLE_SP = 17f;
    private static final float BODY_SP = 14f;
    private static final int SEMIBOLD = 600;
    private static final float PADDING_DP = 20f;
    private static final float CORNER_DP = 16f;
    /** The glyph's tile, and the glyph on it. */
    private static final float TILE_DP = 42f;
    private static final float TILE_CORNER_DP = 12f;
    private static final float GLYPH_DP = 22f;

    private final GradientDrawable card = new GradientDrawable();
    private final GradientDrawable tile = new GradientDrawable();
    private final int glyphId;
    private final ImageView glyph;
    private final TextView title;
    private final TextView sentence;
    private final TextView allow;
    private Palette palette;

    /**
     * A card with {@code glyph} on its tile, saying {@code heading} and {@code explainer}, whose
     * {@code button} runs {@code allowed}.
     */
    AccessCard(Context context, int glyph, int heading, int explainer, int button,
            Runnable allowed) {
        super(context);
        float density = getResources().getDisplayMetrics().density;
        int padding = Math.round(PADDING_DP * density);
        setOrientation(VERTICAL);
        setPadding(padding, padding, padding, padding - Math.round(4 * density));
        card.setCornerRadius(CORNER_DP * density);
        setBackground(card);

        glyphId = glyph;
        this.glyph = new ImageView(context);
        // The title says what the card is about.
        this.glyph.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        tile.setCornerRadius(TILE_CORNER_DP * density);
        this.glyph.setBackground(tile);
        int inset = Math.round((TILE_DP - GLYPH_DP) / 2f * density);
        this.glyph.setPadding(inset, inset, inset, inset);
        int tilePx = Math.round(TILE_DP * density);
        LayoutParams tileParams = new LayoutParams(tilePx, tilePx);
        tileParams.bottomMargin = Math.round(12 * density);
        addView(this.glyph, tileParams);

        title = new TextView(context);
        title.setText(heading);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, TITLE_SP);
        title.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
        title.setAccessibilityHeading(true);
        LayoutParams titleParams =
                new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
        titleParams.bottomMargin = Math.round(6 * density);
        addView(title, titleParams);

        sentence = new TextView(context);
        sentence.setText(explainer);
        sentence.setTextSize(TypedValue.COMPLEX_UNIT_SP, BODY_SP);
        LayoutParams sentenceParams =
                new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
        sentenceParams.bottomMargin = Math.round(12 * density);
        addView(sentence, sentenceParams);

        allow = Pills.make(context, button, Pills.NORMAL);
        allow.setOnClickListener(view -> allowed.run());
        LayoutParams allowParams =
                new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        allowParams.gravity = Gravity.START;
        addView(allow, allowParams);
    }

    /** The theme's colours (THEME-03): OnAccent on the accent for the tile and the pill. */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        card.setColor(palette.surface);
        tile.setColor(palette.accent);
        glyph.setImageDrawable(Glyphs.tinted(getContext(), glyphId, palette.onAccent));
        title.setTextColor(palette.foreground);
        sentence.setTextColor(palette.dim);
        Pills.colour(allow, Pills.FILLED, palette);
    }
}
