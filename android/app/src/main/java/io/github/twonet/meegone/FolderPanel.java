package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Rect;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.text.InputFilter;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.function.IntConsumer;

/**
 * An open folder (FOLD-04, ADR 0015, ADR 0045): a black scrim over the Applications grid, and a
 * floating panel in the surface colour with 22 dp corners, centred in the safe area. The panel
 * is four of the grid's cells wide, with the folder's name above its own {@link AppsGrid}, and
 * as tall as its rows, up to what fits; then its grid scrolls.
 *
 * <p>The name is a field: a tap on it, or Rename folder in the folder's menu, lets the user type
 * a new one, at most {@link #MAX_NAME} characters (FOLD-03, ADR 0047). The keyboard's Done, a
 * tap elsewhere or the folder closing keeps what was typed. A folder the user hasn't named shows
 * its apps' shared category, or "Folder", as the field's hint, so that name is never saved
 * (FOLD-07). Screen readers hear it as an editable field named so (A11Y-01).
 *
 * <p>It is inside the Applications page, so it moves with it, and the home views find what is
 * under a finger in it as for the grid. It grows from the folder's icon as it opens and shrinks
 * back into it as it closes, as far as the frame says (ANIM-15). Only while it is open does it
 * take touches: a tap outside the panel closes it, and goes nowhere else. While it closes,
 * touches reach the grid below.
 */
final class FolderPanel extends FrameLayout {
    /** The longest name a folder takes, as {@code MAX_FOLDER_NAME} in the Rust app. */
    static final int MAX_NAME = 24;
    /** The user named {@code folder} {@code name}. */
    interface Renamed {
        void renamed(int folder, String name);
    }

    private static final float CORNER_DP = 22f;
    private static final float ELEVATION_DP = 12f;
    private static final float SIDE_DP = 8f;
    private static final float TOP_DP = 10f;
    private static final float BOTTOM_DP = 8f;
    private static final float NAME_SP = 19f;
    private static final float NAME_CORNER_DP = 10f;
    private static final float NAME_INSET_DP = 20f;
    private static final int LIGHT = 300;
    /** How far the panel stays from the safe area's edges. */
    private static final float MARGIN_DP = 16f;
    private static final float WHOLE = 10_000f;

    private final View scrim;
    private final LinearLayout panel;
    private final GradientDrawable card;
    /** The name's field, and its plate, which shows while the user types. */
    private final EditText name;
    private final GradientDrawable plate;
    private final Renamed renamed;
    private final AppsGrid grid;
    /** Where the folder's grid is: the Applications grid, whose cells set the panel's width. */
    private final AppsGrid apps;
    private final IntConsumer closed;
    private final int margin;
    private final int sides;
    private final int touchSlop;
    /** The panel's place, as reported to the Rust app, from the home views' top left. */
    private final Rect bounds = new Rect();
    /** The folder's icon, which the panel grows from, in this view's coordinates. */
    private final Rect from = new Rect();

    /** The folder shown, open or closing, or -1. */
    private int folder = -1;
    private boolean open;
    private float progress;
    private int scrimAlpha;
    private Palette palette;
    /** The user is typing the name, and the name as kept. */
    private boolean editing;
    /** The name is letting go of the focus, which Android may hand straight back. */
    private boolean lettingGo;
    private String kept = "";
    /** The name the panel's title says to screen readers, or null before the first folder. */
    private String paneTitle;
    /** The folder the Rust app last said is being renamed, or -1. */
    private int renamingShown = -1;
    /** A touch outside the panel: where it went down, and whether it is still a tap. */
    private float downX;
    private float downY;
    private boolean tapping;
    private View screen;

    /**
     * {@code grid} is the folder's own grid, and {@code apps} the Applications grid. {@code
     * renameRequested} and {@code closed} take the folder's id; {@code renamed} is told what
     * was typed, after the frame is drawn.
     */
    FolderPanel(Context context, AppsGrid grid, AppsGrid apps, IntConsumer renameRequested,
            Renamed renamed, IntConsumer closed) {
        super(context);
        this.grid = grid;
        this.apps = apps;
        this.renamed = renamed;
        this.closed = closed;
        float density = getResources().getDisplayMetrics().density;
        margin = Math.round(MARGIN_DP * density);
        sides = Math.round(SIDE_DP * density);
        touchSlop = ViewConfiguration.get(context).getScaledTouchSlop();
        setVisibility(GONE);
        // The scrim covers the whole page, the safe area's padding included.
        setClipToPadding(false);

        scrim = new View(context);
        scrim.setBackgroundColor(Color.BLACK);
        scrim.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        addView(scrim, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));

        // Touches on the panel, between its cells, stay there: none closes it.
        panel = new LinearLayout(context) {
            @Override
            public boolean onTouchEvent(MotionEvent event) {
                return true;
            }
        };
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(sides, Math.round(TOP_DP * density), sides,
                Math.round(BOTTOM_DP * density));
        card = new GradientDrawable();
        card.setCornerRadius(CORNER_DP * density);
        panel.setBackground(card);
        panel.setClipToOutline(true);

        name = new EditText(context);
        name.setTextSize(TypedValue.COMPLEX_UNIT_SP, NAME_SP);
        name.setTypeface(Typeface.create(Typeface.DEFAULT, LIGHT, false));
        name.setGravity(Gravity.CENTER);
        name.setSingleLine(true);
        name.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_WORDS);
        name.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        name.setFilters(new InputFilter[] {new InputFilter.LengthFilter(MAX_NAME)});
        name.setSelectAllOnFocus(true);
        name.setMinHeight(Math.round(A11y.TARGET_DP * density));
        name.setPadding(sides, 0, sides, 0);
        plate = new GradientDrawable();
        plate.setCornerRadius(NAME_CORNER_DP * density);
        name.setBackground(plate);
        name.setOnFocusChangeListener((view, focused) -> {
            if (focused) {
                // Only an open folder is renamed, and focus handed straight back as the name
                // lets go of it isn't the user starting to type.
                if (folder >= 0 && open && !editing && !lettingGo) {
                    editing = true;
                    renameRequested.accept(folder);
                }
            } else {
                keep();
            }
            colourName();
        });
        name.setOnEditorActionListener((view, action, event) -> {
            if (action != EditorInfo.IME_ACTION_DONE) {
                return false;
            }
            finishTyping();
            return true;
        });
        LinearLayout.LayoutParams nameAt = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        int inset = Math.round(NAME_INSET_DP * density) - sides;
        nameAt.setMargins(inset, 0, inset, Math.round(6 * density));
        panel.addView(name, nameAt);
        panel.addView(grid, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        addView(panel, new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT));
    }

    /** The view the screen's coordinates start from: the home views. */
    void setScreen(View screen) {
        this.screen = screen;
    }

    /** Keeps the panel inside the safe area (HOME-11). */
    void setSafeArea(Insets safe) {
        setPadding(safe.left, safe.top, safe.right, safe.bottom);
    }

    /**
     * Draws the frame's folder: {@code folder}, or -1 for none, {@code open} or closing, {@code
     * progress} ten-thousandths of the way from its icon, {@code icon}, which may be empty, with
     * its {@code label} as kept, "" for none, its {@code title} as it shows, and the name it
     * shows {@code unnamed}, when its own is cleared (FOLD-07). While {@code renaming} is this
     * folder, its name takes the keyboard (FOLD-03). {@code scrim} is the scrim's full opacity, 0
     * to 255.
     */
    void apply(int folder, boolean open, int progress, Rect icon, String label, String title,
            String unnamed, int renaming, int scrim, Palette palette) {
        if (!palette.equals(this.palette)) {
            this.palette = palette;
            card.setColor(palette.surface);
            palette.lift(panel, ELEVATION_DP);
            name.setTextColor(palette.foreground);
            // Its cursor and selection in the accent. The name is selected as it takes the
            // focus, and on the device's own light highlight the dark theme's white text
            // couldn't be read (A11Y-03).
            Themed.textField(name, palette.accent);
            colourName();
        }
        if (folder < 0 || !open) {
            // Closing or gone: what was typed is kept, and the keyboard goes.
            this.open = false;
            if (editing || name.hasFocus()) {
                finishTyping();
            }
        }
        if (folder < 0) {
            this.folder = -1;
            this.open = false;
            tapping = false;
            renamingShown = -1;
            setVisibility(GONE);
            return;
        }
        boolean opened = folder != this.folder;
        this.folder = folder;
        this.open = open;
        this.progress = progress / WHOLE;
        scrimAlpha = scrim;
        if (!icon.isEmpty()) {
            from.set(icon);
        }
        if (title != null) {
            // The hint is the name a cleared field gives: it shows as the title of a folder the
            // user hasn't named, and dimmed while a name is typed. The field has none until the
            // first folder opens.
            CharSequence hint = name.getHint();
            if (unnamed != null && (hint == null || !unnamed.contentEquals(hint))) {
                name.setHint(unnamed);
            }
            if (!title.equals(paneTitle)) {
                paneTitle = title;
                panel.setAccessibilityPaneTitle(
                        getResources().getString(R.string.folder_pane, title));
            }
            // What the user types stays until it is kept.
            String shown = label == null ? "" : label;
            if (!editing && (opened || !shown.equals(kept))) {
                kept = shown;
                name.setText(shown);
            }
        }
        if (opened || getVisibility() != VISIBLE) {
            setVisibility(VISIBLE);
            requestLayout();
        }
        if (renaming != renamingShown) {
            renamingShown = renaming;
            if (renaming == folder && open && !name.hasFocus()) {
                // Rename folder, from its menu: the name, selected, takes the keyboard.
                name.post(() -> {
                    if (this.open && this.folder == renaming && name.requestFocus()) {
                        name.selectAll();
                        Keyboards.show(name);
                    }
                });
            }
        }
        grow();
    }

    /** The name's plate shows while it is typed in; its hint is dimmed only then. */
    private void colourName() {
        if (palette == null) {
            return;
        }
        boolean focused = name.hasFocus();
        plate.setColor(palette.surface2);
        plate.setAlpha(focused ? 255 : 0);
        name.setHintTextColor(focused ? palette.dim : palette.foreground);
    }

    /** The keyboard's Done, or the folder closing: what was typed is kept, and the keyboard goes. */
    private void finishTyping() {
        keep();
        Keyboards.hide(name);
        // Out of touch mode, Android hands the focus on to the window's first view that takes
        // it, which may be this field again. A keyboard's focus moves on to the open folder's
        // apps instead (A11Y-06); a closing folder's name ignores the focus coming back, and
        // loses it as the folder goes.
        if (name.hasFocus() && !(open && folder >= 0 && grid.requestFocus())) {
            lettingGo = true;
            try {
                name.clearFocus();
            } finally {
                lettingGo = false;
            }
        }
        colourName();
    }

    /** Tells the Rust app what was typed, once per time the user typed. */
    private void keep() {
        if (!editing) {
            return;
        }
        editing = false;
        int named = folder;
        String typed = name.getText().toString();
        kept = typed.trim();
        if (named >= 0) {
            renamed.renamed(named, typed);
        }
    }

    /** Places the panel {@link #progress} of the way from the folder's icon to its own place. */
    private void grow() {
        scrim.setAlpha(progress * scrimAlpha / 255f);
        int width = panel.getWidth();
        int height = panel.getHeight();
        if (width == 0 || height == 0 || from.isEmpty()) {
            panel.setAlpha(progress);
            return;
        }
        float still = 1f - progress;
        float scale = from.width() / (float) width;
        panel.setPivotX(width / 2f);
        panel.setPivotY(height / 2f);
        panel.setScaleX(scale + (1f - scale) * progress);
        panel.setScaleY(scale + (1f - scale) * progress);
        panel.setTranslationX(still * (from.exactCenterX() - (panel.getLeft() + width / 2f)));
        panel.setTranslationY(still * (from.exactCenterY() - (panel.getTop() + height / 2f)));
        panel.setAlpha(progress);
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        int width = MeasureSpec.getSize(widthMeasureSpec);
        int height = MeasureSpec.getSize(heightMeasureSpec);
        setMeasuredDimension(width, height);
        scrim.measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY));
        int room = Math.max(0, width - getPaddingLeft() - getPaddingRight() - 2 * margin);
        int cell = apps.cellWidth();
        // Four of the grid's cells, so its icons and the folder's line up (FOLD-04).
        int cells = cell > 0 ? Math.min(4 * cell, room - 2 * sides) : room - 2 * sides;
        int tall = Math.max(0, height - getPaddingTop() - getPaddingBottom() - 2 * margin);
        panel.measure(MeasureSpec.makeMeasureSpec(Math.max(0, cells) + 2 * sides,
                        MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(tall, MeasureSpec.AT_MOST));
    }

    @Override
    protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        scrim.layout(0, 0, right - left, bottom - top);
        int width = panel.getMeasuredWidth();
        int height = panel.getMeasuredHeight();
        int areaLeft = getPaddingLeft();
        int areaTop = getPaddingTop();
        int areaWidth = right - left - getPaddingLeft() - getPaddingRight();
        int areaHeight = bottom - top - getPaddingTop() - getPaddingBottom();
        int x = areaLeft + (areaWidth - width) / 2;
        int y = areaTop + (areaHeight - height) / 2;
        panel.layout(x, y, x + width, y + height);
        // The Rust app takes an icon dragged out of this rect to the grid (FOLD-05).
        int[] at = AppsGrid.offsetIn(panel, screen);
        bounds.set(at[0], at[1], at[0] + width, at[1] + height);
        grid.setPanel(bounds);
        grow();
    }

    // Only an open folder takes touches; while it closes, they reach the grid below.
    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        if (!open || getVisibility() != VISIBLE) {
            tapping = false;
            return false;
        }
        return super.dispatchTouchEvent(event);
    }

    // A tap outside the panel closes the folder (FOLD-04). Touches on the panel never get here.
    @Override
    public boolean onTouchEvent(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downX = event.getX();
                downY = event.getY();
                tapping = true;
                break;
            case MotionEvent.ACTION_MOVE:
                tapping &= Math.hypot(event.getX() - downX, event.getY() - downY) <= touchSlop;
                break;
            case MotionEvent.ACTION_UP:
                if (tapping && folder >= 0) {
                    closed.accept(folder);
                }
                tapping = false;
                break;
            default:
                tapping = false;
        }
        return true;
    }

    /** The folder's name, for the debug build's accessibility audit (ADR 0038). */
    TextView auditName() {
        return name;
    }
}
