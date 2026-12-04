package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Shader;
import android.view.View;

/**
 * Welcome's picture of MeeGone (ONB-01, ADR 0045): its three views as small cards fanned out,
 * Applications in front with its grid of icons, Events behind it on one side with its rows of
 * text, and Recent on the other with its cards. It is still: nothing loops (WCAG 2.2.2), and it
 * is drawn from the theme's colours and the wordmark's alone, so it follows the theme
 * (THEME-03). The words beside it say what it shows, so screen readers skip it.
 */
final class SetupHero extends View {
    private static final float HEIGHT_DP = 200f;
    /** A card, as drawn in front, and how much smaller and turned the two behind it are. */
    private static final float CARD_WIDTH_DP = 96f;
    private static final float CARD_HEIGHT_DP = 170f;
    private static final float CARD_CORNER_DP = 16f;
    private static final float BEHIND_SCALE = 0.88f;
    private static final float BEHIND_DEGREES = 9f;
    private static final float BEHIND_OFFSET_DP = 74f;
    private static final float INSET_DP = 10f;
    private static final float GAP_DP = 7f;

    private final Paint card = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint bar = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint tile = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF rect = new RectF();
    /** An app's tile, in the icons' squircle (ADR 0048). */
    private final Path shape = new Path();
    private final float density;
    private int[] stops = new int[0];

    SetupHero(Context context) {
        super(context);
        density = getResources().getDisplayMetrics().density;
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    /**
     * The theme's colours: the cards on the surface, their text as bars on the second surface,
     * their shadow, and the icons in the wordmark's {@code stops}.
     */
    void colour(Palette palette, int[] stops) {
        card.setColor(palette.surface);
        card.setShadowLayer(dp(10), 0, dp(4), palette.shadow);
        bar.setColor(palette.surface2);
        this.stops = stops.clone();
        invalidate();
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        setMeasuredDimension(getDefaultSize(getSuggestedMinimumWidth(), widthMeasureSpec),
                resolveSize(Math.round(dp(HEIGHT_DP)), heightMeasureSpec));
    }

    @Override
    protected void onDraw(Canvas canvas) {
        if (stops.length == 0) {
            return;
        }
        float width = dp(CARD_WIDTH_DP);
        float height = dp(CARD_HEIGHT_DP);
        // Fits the height it has, whatever the screen.
        float scale = Math.min(1f, (getHeight() - dp(16)) / height);
        float cx = getWidth() / 2f;
        float cy = getHeight() / 2f;
        boolean rtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        // Events before Applications in the carousel's order, and Recent after it (L10N-02).
        float events = rtl ? 1 : -1;
        drawCard(canvas, cx + events * dp(BEHIND_OFFSET_DP) * scale, cy,
                scale * BEHIND_SCALE, events * BEHIND_DEGREES, width, height, EVENTS);
        drawCard(canvas, cx - events * dp(BEHIND_OFFSET_DP) * scale, cy,
                scale * BEHIND_SCALE, -events * BEHIND_DEGREES, width, height, RECENT);
        drawCard(canvas, cx, cy, scale, 0, width, height, APPLICATIONS);
    }

    private static final int EVENTS = 0;
    private static final int APPLICATIONS = 1;
    private static final int RECENT = 2;

    private void drawCard(Canvas canvas, float cx, float cy, float scale, float degrees,
            float width, float height, int view) {
        canvas.save();
        canvas.translate(cx, cy);
        canvas.rotate(degrees);
        canvas.scale(scale, scale);
        canvas.translate(-width / 2, -height / 2);
        rect.set(0, 0, width, height);
        canvas.drawRoundRect(rect, dp(CARD_CORNER_DP), dp(CARD_CORNER_DP), card);
        float inset = dp(INSET_DP);
        float gap = dp(GAP_DP);
        float inner = width - 2 * inset;
        switch (view) {
            case EVENTS: {
                float[] lengths = {0.6f, 1f, 1f, 0.7f, 1f, 0.85f};
                float y = inset + dp(2);
                for (float length : lengths) {
                    rect.set(inset, y, inset + inner * length, y + dp(8));
                    canvas.drawRoundRect(rect, dp(4), dp(4), bar);
                    y += dp(8) + gap;
                }
                break;
            }
            case APPLICATIONS: {
                float size = (inner - 2 * gap) / 3;
                for (int row = 0; row < 4; row++) {
                    for (int column = 0; column < 3; column++) {
                        float x = inset + column * (size + gap);
                        float y = inset + row * (size + gap);
                        fill(row * 3 + column, x, y, size, size);
                        canvas.drawPath(AppIcons.shape(shape, x, y, size), tile);
                    }
                }
                break;
            }
            default: {
                float size = (inner - gap) / 2;
                float tall = dp(52);
                for (int at = 0; at < 4; at++) {
                    float x = inset + (at % 2) * (size + gap);
                    float y = inset + (at / 2) * (tall + gap);
                    fill(at + 1, x, y, size, tall);
                    rect.set(x, y, x + size, y + tall);
                    canvas.drawRoundRect(rect, dp(7), dp(7), tile);
                }
                break;
            }
        }
        canvas.restore();
    }

    /** An icon's fill: from one of the wordmark's colours to the next, across it. */
    private void fill(int at, float x, float y, float width, float height) {
        int from = stops[at % stops.length];
        int to = stops[(at + 1) % stops.length];
        tile.setShader(new LinearGradient(x, y, x + width, y + height, from, to,
                Shader.TileMode.CLAMP));
    }

    private float dp(float value) {
        return value * density;
    }
}
