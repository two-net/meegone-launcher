package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.drawable.GradientDrawable;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;

/**
 * The menu over the home views (HOME-10, APPS-11, EVT-08, ADR 0045): a card in the surface
 * colour with the theme's shadow, 210 to 270 dp wide, its items each a glyph and its text, at
 * least 48 dp tall (A11Y-02). What removes something is in the danger colour. It grows in from
 * where it opens and shrinks a little as it leaves (ANIM-25); its items scroll inside it when
 * they don't all fit (A11Y-04).
 */
final class MenuCard extends Layer {
    private static final float MIN_WIDTH_DP = 210f;
    private static final float MAX_WIDTH_DP = 270f;
    private final GradientDrawable card = new GradientDrawable();
    private final LinearLayout list;
    private final ScrollView scroll;
    private final List<TextView> items = new ArrayList<>();
    private final List<ImageView> glyphs = new ArrayList<>();
    private final List<Integer> glyphIds = new ArrayList<>();
    private final List<Boolean> dangers = new ArrayList<>();
    private final List<View> dividers = new ArrayList<>();
    private Palette palette;

    MenuCard(Context context) {
        super(context);
        float density = getResources().getDisplayMetrics().density;
        card.setCornerRadius(16 * density);
        setBackground(card);
        setClipToOutline(true);
        // Touches on the card, between its items, stay there: none reaches an icon behind it.
        setClickable(true);
        A11y.notAButton(this);
        list = new LinearLayout(context);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(0, Math.round(6 * density), 0, Math.round(6 * density));
        scroll = new Scroll(context);
        scroll.setOverScrollMode(OVER_SCROLL_IF_CONTENT_SCROLLS);
        scroll.addView(list, new ScrollView.LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
        addView(scroll, new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT));
        setVisibility(GONE);
    }

    /** Its scrolling, which the theme colours. */
    ScrollView scroll() {
        return scroll;
    }

    /** Takes its items away, for the next menu's. */
    void clear() {
        list.removeAllViews();
        scroll.scrollTo(0, 0);
        items.clear();
        glyphs.clear();
        glyphIds.clear();
        dangers.clear();
        dividers.clear();
        palette = null;
    }

    /**
     * Adds an item: glyph {@code glyph}, a {@code R.drawable.glyph_*} or 0 for none, then
     * {@code text}, in the danger colour if {@code danger}. Returns its text.
     */
    TextView add(int glyph, CharSequence text, boolean danger, OnClickListener chosen) {
        Context context = getContext();
        float density = getResources().getDisplayMetrics().density;
        LinearLayout row = new LinearLayout(context);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(A11y.targetPx(this));
        row.setPaddingRelative(Math.round(18 * density), 0, Math.round(18 * density), 0);
        ImageView icon = new ImageView(context);
        // The item's text names it (A11Y-01).
        icon.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        int glyphPx = Math.round(20 * density);
        LinearLayout.LayoutParams iconParams = new LinearLayout.LayoutParams(glyphPx, glyphPx);
        iconParams.setMarginEnd(Math.round(14 * density));
        row.addView(icon, iconParams);
        icon.setVisibility(glyph != 0 ? VISIBLE : GONE);
        TextView item = new TextView(context);
        item.setText(text);
        item.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15);
        item.setSingleLine(true);
        item.setEllipsize(TextUtils.TruncateAt.END);
        item.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        item.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        row.addView(item, new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        // The row is the button, read by its text.
        row.setContentDescription(text);
        row.setFocusable(true);
        row.setOnClickListener(chosen);
        row.setMinimumWidth(Math.round(MIN_WIDTH_DP * density));
        list.addView(row, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        items.add(item);
        glyphs.add(icon);
        glyphIds.add(glyph);
        dangers.add(danger);
        return item;
    }

    /** A thin line, such as between an app's own items and its shortcuts. */
    void divider() {
        View divider = new View(getContext());
        divider.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        float density = getResources().getDisplayMetrics().density;
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, Math.max(1, Math.round(density)));
        params.topMargin = Math.round(6 * density);
        params.bottomMargin = Math.round(6 * density);
        list.addView(divider, params);
        dividers.add(divider);
    }

    /** Whether it has no items. */
    boolean isEmpty() {
        return items.isEmpty();
    }

    /** Its first item's row, which a screen reader moves to as it opens (A11Y-05). */
    View first() {
        return items.isEmpty() ? null : (View) items.get(0).getParent();
    }

    /**
     * Draws it in the theme's colours: the card in the surface colour with the theme's shadow,
     * the text in the text colour and the glyphs in the secondary one, or both in the danger
     * colour; a light wash when pressed.
     */
    void colour(Palette palette) {
        if (palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        card.setColor(palette.surface);
        palette.lift(this, 8f);
        for (int i = 0; i < items.size(); i++) {
            boolean danger = dangers.get(i);
            TextView item = items.get(i);
            item.setTextColor(danger ? palette.danger : palette.foreground);
            ((View) item.getParent()).setBackground(SettingsRows.ripple(palette.foreground));
            int glyph = glyphIds.get(i);
            if (glyph != 0) {
                glyphs.get(i).setImageDrawable(Glyphs.tinted(getContext(), glyph,
                        danger ? palette.danger : palette.dim));
            }
        }
        for (View divider : dividers) {
            divider.setBackgroundColor(palette.divider);
        }
    }

    /**
     * Measures it no wider than {@link #MAX_WIDTH_DP}, nor than {@code width}, and no taller
     * than {@code height}.
     */
    void measureWithin(int width, int height) {
        float density = getResources().getDisplayMetrics().density;
        int widest = Math.min(width, Math.round(MAX_WIDTH_DP * density));
        measure(MeasureSpec.makeMeasureSpec(Math.max(0, widest), MeasureSpec.AT_MOST),
                MeasureSpec.makeMeasureSpec(Math.max(0, height), MeasureSpec.AT_MOST));
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        float density = getResources().getDisplayMetrics().density;
        int widest = Math.round(MAX_WIDTH_DP * density);
        if (MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED
                || MeasureSpec.getSize(widthMeasureSpec) > widest) {
            widthMeasureSpec = MeasureSpec.makeMeasureSpec(widest, MeasureSpec.AT_MOST);
        }
        super.onMeasure(widthMeasureSpec, heightMeasureSpec);
    }

    /**
     * Grows in from, and shrinks towards, ({@code pivotX}, {@code pivotY}) in its own
     * coordinates, as the frame says: {@code progress} from 0 to 10 000, {@code scale} in
     * ten-thousandths.
     */
    void present(int progress, boolean shown, int scale, float pivotX, float pivotY) {
        if (!present(progress, shown)) {
            return;
        }
        setAlpha(opacity(progress));
        setPivotX(pivotX);
        setPivotY(pivotY);
        setScaleX(scale / 10_000f);
        setScaleY(scale / 10_000f);
    }
}
