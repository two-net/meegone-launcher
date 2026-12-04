package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Insets;
import android.graphics.Rect;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.text.Editable;
import android.text.InputType;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.function.Consumer;

/**
 * App search (SRCH-01 to SRCH-05, ADR 0016): a field in a pill at the top of the Applications
 * page, search's results in their own {@link AppsGrid} below it, and what shows when nothing
 * matches.
 *
 * <p>The field is a 44 dp pill in a 48 dp bar, with the search glyph before it and Cancel, which
 * closes search, after it (SRCH-04, ADR 0045). When nothing matches, the web search is a card
 * with the search glyph (SRCH-05).
 *
 * <p>The field sits in a band below the safe area's top. It shows as far as the frame says the
 * band is pulled down, sliding in and fading with the pull (ANIM-16); the Applications grid below
 * moves down with it. While the field is out of sight this view is invisible, but still laid out,
 * so the results grid reports where the band is. Each change of the field's text goes to the
 * Rust app at once (SRCH-02), and the keyboard's action key, or a hardware Enter, launches the
 * first result or searches the web (SRCH-03, SRCH-05).
 *
 * <p>The field owns its text while the user types. It takes the keyboard when search opens, and
 * lets it go and empties when search closes. Only after a configuration change, such as a new
 * density, made a new one does it take the text back from the Rust app; a theme change keeps the
 * field as it is (THEME-06, ADR 0033). The results scroll above the keyboard: their
 * grid's bottom padding is the larger of the safe area and the keyboard.
 */
final class SearchPanel extends FrameLayout {
    private static final float FIELD_DP = 48f;
    /** The pill inside the bar, and the glyphs. */
    private static final float PILL_DP = 44f;
    private static final float GLYPH_DP = 20f;
    private static final float GLYPH_START_DP = 14f;
    private static final float CANCEL_SIDE_DP = 12f;
    private static final float WEB_CORNER_DP = 14f;
    private static final float WEB_SP = 15f;
    private static final int MEDIUM = 600;
    /** Room above and below the field, inside its band. */
    private static final float GAP_DP = 8f;
    /** The field's sides, from the safe area's, as the grid's cells. */
    private static final float MARGIN_DP = 16f;
    private static final float TEXT_SP = 16f;
    private static final float NONE_SP = 16f;
    /** How far below the band the empty result's text starts. */
    private static final float NONE_TOP_DP = 24f;

    private final EditText field;
    /** The pill: the search glyph, the field and Cancel. */
    private final LinearLayout bar;
    private final ImageView glyph;
    private final TextView cancel;
    private final GradientDrawable pill;
    private final GradientDrawable webCard;
    private final AppsGrid results;
    /** What shows when nothing matches: a line saying so and, if offered, a web search. */
    private final LinearLayout nothing;
    private final TextView none;
    private final TextView web;
    private final int gap;
    private final int margin;
    private final int noneTop;
    /** The band, from the safe area's top to just below the field, from this view's top. */
    private int bandTop;
    private int bandBottom;
    /** The band on screen, as reported to the Rust app with the results grid's layout. */
    private final Rect band = new Rect();
    private Insets safe = Insets.NONE;
    private int keyboard;
    private View screen;
    /** The field's text is being set from here, not typed: it isn't sent. */
    private boolean muted;
    private int foreground = -1;
    private int dim = -1;
    private int surface = -1;
    private int accent = -1;

    /**
     * {@code results} is search's own grid. {@code changed} takes the field's text after each
     * change, {@code submitted} runs on the action key, {@code webSearched} on "Search the web"
     * and {@code cancelled} on Cancel.
     */
    SearchPanel(Context context, AppsGrid results, Consumer<String> changed, Runnable submitted,
            Runnable webSearched, Runnable cancelled) {
        super(context);
        this.results = results;
        float density = getResources().getDisplayMetrics().density;
        gap = Math.round(GAP_DP * density);
        margin = Math.round(MARGIN_DP * density);
        noneTop = Math.round(NONE_TOP_DP * density);
        setVisibility(INVISIBLE);
        setClipToPadding(false);

        addView(results, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        results.setVisibility(INVISIBLE);

        nothing = new LinearLayout(context);
        nothing.setOrientation(LinearLayout.VERTICAL);
        nothing.setGravity(Gravity.CENTER_HORIZONTAL);
        nothing.setVisibility(GONE);
        none = new TextView(context);
        none.setText(R.string.search_none);
        none.setTextSize(TypedValue.COMPLEX_UNIT_SP, NONE_SP);
        none.setGravity(Gravity.CENTER);
        // Read out as it appears (A11Y-08).
        none.setAccessibilityLiveRegion(ACCESSIBILITY_LIVE_REGION_POLITE);
        nothing.addView(none, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        web = new TextView(context);
        web.setTextSize(TypedValue.COMPLEX_UNIT_SP, WEB_SP);
        web.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        web.setSingleLine(true);
        web.setEllipsize(TextUtils.TruncateAt.MIDDLE);
        web.setMinHeight(Math.round(FIELD_DP * density));
        web.setPaddingRelative(Math.round(16 * density), 0, Math.round(16 * density), 0);
        web.setCompoundDrawablePadding(Math.round(12 * density));
        webCard = new GradientDrawable();
        webCard.setCornerRadius(WEB_CORNER_DP * density);
        web.setOnClickListener(view -> webSearched.run());
        LinearLayout.LayoutParams webParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        webParams.topMargin = gap;
        nothing.addView(web, webParams);
        addView(nothing, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT,
                Gravity.TOP));

        field = new EditText(context);
        field.setSingleLine(true);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_FILTER
                | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        field.setImeOptions(EditorInfo.IME_ACTION_GO | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        field.setHint(R.string.search_hint);
        field.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP);
        field.setMinHeight(Math.round(FIELD_DP * density));
        field.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        field.setPaddingRelative(Math.round(8 * density), 0, Math.round(4 * density), 0);
        field.setBackground(null);

        bar = new LinearLayout(context);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setMinimumHeight(Math.round(FIELD_DP * density));
        pill = new GradientDrawable();
        pill.setCornerRadius(PILL_DP * density / 2f);
        int inset = Math.round((FIELD_DP - PILL_DP) * density / 2f);
        bar.setBackground(new InsetDrawable(pill, 0, inset, 0, inset));
        bar.setVisibility(INVISIBLE);
        glyph = new ImageView(context);
        // The field's hint says what it is for.
        glyph.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        int glyphPx = Math.round(GLYPH_DP * density);
        LinearLayout.LayoutParams glyphAt = new LinearLayout.LayoutParams(glyphPx, glyphPx);
        glyphAt.setMarginStart(Math.round(GLYPH_START_DP * density));
        bar.addView(glyph, glyphAt);
        bar.addView(field, new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        cancel = new TextView(context);
        cancel.setText(R.string.search_cancel);
        cancel.setTextSize(TypedValue.COMPLEX_UNIT_SP, TEXT_SP);
        cancel.setTypeface(Typeface.create(Typeface.DEFAULT, MEDIUM, false));
        cancel.setGravity(Gravity.CENTER);
        cancel.setSingleLine(true);
        cancel.setMinHeight(Math.round(FIELD_DP * density));
        cancel.setMinWidth(Math.round(A11y.TARGET_DP * density));
        int cancelSide = Math.round(CANCEL_SIDE_DP * density);
        cancel.setPadding(cancelSide, 0, cancelSide, 0);
        cancel.setOnClickListener(view -> cancelled.run());
        bar.addView(cancel, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        field.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable text) {
                if (!muted) {
                    changed.accept(text.toString());
                }
            }
        });
        field.setOnEditorActionListener((view, action, event) -> {
            boolean enter = event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER;
            if (action == EditorInfo.IME_ACTION_GO || enter) {
                // A hardware Enter sends a down and an up; only the down submits (A11Y-06).
                if (event == null || event.getAction() == KeyEvent.ACTION_DOWN) {
                    submitted.run();
                }
                return true;
            }
            return false;
        });
        addView(bar, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT,
                Gravity.TOP));
    }

    /** The view the screen's coordinates start from: the home views. */
    void setScreen(View screen) {
        this.screen = screen;
    }

    /**
     * Keeps the field inside the safe area (HOME-11), and the results above the keyboard, which
     * is {@code keyboard} px tall, or 0 while it is hidden.
     */
    void setInsets(Insets safe, int keyboard) {
        if (safe.equals(this.safe) && keyboard == this.keyboard) {
            return;
        }
        this.safe = safe;
        this.keyboard = keyboard;
        LayoutParams params = (LayoutParams) bar.getLayoutParams();
        params.topMargin = safe.top + gap;
        params.leftMargin = safe.left + margin;
        params.rightMargin = safe.right + margin;
        bar.setLayoutParams(params);
        LayoutParams nothingParams = (LayoutParams) nothing.getLayoutParams();
        nothingParams.leftMargin = safe.left + margin;
        nothingParams.rightMargin = safe.right + margin;
        nothing.setLayoutParams(nothingParams);
        padResults();
    }

    /** The results start below the band, and end above the bars or the keyboard. */
    private void padResults() {
        results.setSafeArea(Insets.of(safe.left, bandBottom > 0 ? bandBottom : safe.top,
                safe.right, Math.max(safe.bottom, keyboard)));
    }

    @Override
    protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        super.onLayout(changed, left, top, right, bottom);
        int newTop = safe.top;
        int newBottom = bar.getBottom() + gap;
        if (newTop != bandTop || newBottom != bandBottom) {
            bandTop = newTop;
            bandBottom = newBottom;
            padResults();
            LayoutParams params = (LayoutParams) nothing.getLayoutParams();
            params.topMargin = bandBottom + noneTop;
            nothing.setLayoutParams(params);
        }
        // The Rust app measures the pull against the band (ANIM-16).
        int[] at = AppsGrid.offsetIn(this, screen);
        band.set(at[0], at[1] + bandTop, at[0] + right - left, at[1] + bandBottom);
        results.setPanel(band);
    }

    /** How tall the band is, in px: how far the field shows when search is open. */
    private int bandHeight() {
        return Math.max(1, bandBottom - bandTop);
    }

    /**
     * Draws the frame's search: {@code open} or not, the band showing {@code reveal} px, the
     * results or the grid below, and, when {@code nothingFound}, that nothing matches, with a
     * web search if {@code webOffered} (SRCH-05).
     */
    void apply(boolean open, int reveal, boolean resultsShown, boolean nothingFound,
            boolean webOffered, int foreground, int dim, int surface, int accent) {
        colour(foreground, dim, surface, accent);
        // Screen readers announce search once it is open, not while it is being pulled
        // (A11Y-08).
        CharSequence pane = open ? getResources().getString(R.string.search_action) : null;
        if (!TextUtils.equals(pane, getAccessibilityPaneTitle())) {
            setAccessibilityPaneTitle(pane);
        }
        boolean shown = open || reveal > 0;
        setVisibility(shown ? VISIBLE : INVISIBLE);
        bar.setVisibility(shown ? VISIBLE : INVISIBLE);
        float height = bandHeight();
        bar.setTranslationY(reveal - height);
        bar.setAlpha(Math.max(0f, Math.min(1f, reveal / height)));
        results.setVisibility(resultsShown ? VISIBLE : INVISIBLE);
        nothing.setVisibility(nothingFound ? VISIBLE : GONE);
        web.setVisibility(webOffered ? VISIBLE : GONE);
        if (webOffered) {
            String query = field.getText().toString().trim();
            String text = getResources().getString(R.string.search_web, query);
            if (!text.contentEquals(web.getText())) {
                web.setText(text);
            }
        }
    }

    private void colour(int foreground, int dim, int surface, int accent) {
        if (foreground == this.foreground && dim == this.dim && surface == this.surface
                && accent == this.accent) {
            return;
        }
        this.foreground = foreground;
        this.dim = dim;
        this.surface = surface;
        this.accent = accent;
        pill.setColor(surface);
        field.setTextColor(foreground);
        field.setHintTextColor(dim);
        Themed.textField(field, accent);
        glyph.setImageDrawable(Glyphs.tinted(getContext(), R.drawable.glyph_search, dim));
        cancel.setTextColor(accent);
        cancel.setBackground(SettingsRows.ripple(foreground));
        none.setTextColor(dim);
        web.setTextColor(foreground);
        webCard.setColor(surface);
        web.setBackground(new RippleDrawable(SettingsRows.pressed(foreground), webCard, null));
        web.setCompoundDrawablesRelativeWithIntrinsicBounds(
                sized(Glyphs.tinted(getContext(), R.drawable.glyph_search, accent)), null, null,
                null);
    }

    /**
     * Search opened: the field takes the keyboard (SRCH-01). {@code text}, if not null, is what
     * it says, as after a configuration change made this view anew.
     */
    void focus(String text) {
        if (text != null && !text.contentEquals(field.getText())) {
            muted = true;
            field.setText(text);
            field.setSelection(field.length());
            muted = false;
        }
        field.requestFocus();
        // Once the field is attached and focused, the keyboard rises.
        field.post(this::showKeyboard);
    }

    private void showKeyboard() {
        Keyboards.show(field);
    }

    /**
     * A hardware keyboard typed {@code text} on Applications, which opened search (SRCH-01,
     * A11Y-06): it goes into the field, as if typed there.
     */
    void type(String text) {
        field.append(text);
        field.setSelection(field.length());
    }

    /** Search closed: the keyboard goes, and the field empties without telling anyone. */
    void dismiss() {
        Keyboards.hide(field);
        field.clearFocus();
        muted = true;
        field.setText("");
        muted = false;
    }

    /** The first result's icon on the screen, which a launch grows from, or an empty rect. */
    Rect firstIcon() {
        AppCell first = results.cellAt(0);
        return first != null && first.isShown() ? first.iconOnScreen() : new Rect();
    }

    /** {@code glyph} at the glyphs' size, or null. */
    private Drawable sized(Drawable glyph) {
        if (glyph != null) {
            int px = Math.round(GLYPH_DP * getResources().getDisplayMetrics().density);
            glyph.setBounds(0, 0, px, px);
        }
        return glyph;
    }

    /** The field, for the debug build's accessibility audit (ADR 0038). */
    EditText auditField() {
        return field;
    }
}
