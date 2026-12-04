package io.github.twonet.meegone;

import android.content.Context;
import android.view.View;
import android.view.ViewGroup;

/**
 * Pills side by side from the start, wrapping to a new line when the next one doesn't fit, so a
 * large font size or a long translation never squeezes or cuts one (A11Y-04, ADR 0045). A
 * right-to-left layout mirrors them (L10N-02). Screen readers and a keyboard go through them in
 * the order they were added, whatever the lines.
 *
 * <p>Each pill keeps its 48 dp target (A11Y-02); the gap between lines is what the targets leave
 * around the drawn pills, and the gap between pills in a line is {@link #GAP_DP}.
 */
final class PillFlow extends ViewGroup {
    private static final float GAP_DP = 8f;
    private final int gap;

    PillFlow(Context context) {
        super(context);
        gap = Math.round(GAP_DP * getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        int width = MeasureSpec.getSize(widthSpec);
        int unbounded = MeasureSpec.getMode(widthSpec) == MeasureSpec.UNSPECIFIED
                ? Integer.MAX_VALUE
                : width;
        int childWidth = MeasureSpec.makeMeasureSpec(
                unbounded == Integer.MAX_VALUE ? 0 : unbounded,
                unbounded == Integer.MAX_VALUE ? MeasureSpec.UNSPECIFIED : MeasureSpec.AT_MOST);
        int childHeight = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED);
        int x = 0;
        int lineHeight = 0;
        int height = 0;
        int widest = 0;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            child.measure(childWidth, childHeight);
            int w = child.getMeasuredWidth();
            if (x > 0 && x + gap + w > unbounded) {
                height += lineHeight;
                x = 0;
                lineHeight = 0;
            }
            x += (x > 0 ? gap : 0) + w;
            widest = Math.max(widest, x);
            lineHeight = Math.max(lineHeight, child.getMeasuredHeight());
        }
        height += lineHeight;
        setMeasuredDimension(resolveSize(widest, widthSpec), resolveSize(height, heightSpec));
    }

    @Override
    protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        int width = right - left;
        boolean rtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        int x = 0;
        int y = 0;
        int lineHeight = 0;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            int w = child.getMeasuredWidth();
            int h = child.getMeasuredHeight();
            if (x > 0 && x + gap + w > width) {
                y += lineHeight;
                x = 0;
                lineHeight = 0;
            }
            int start = x + (x > 0 ? gap : 0);
            int l = rtl ? width - start - w : start;
            child.layout(l, y, l + w, y + h);
            x = start + w;
            lineHeight = Math.max(lineHeight, h);
        }
    }
}
