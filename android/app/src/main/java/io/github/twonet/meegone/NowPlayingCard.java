package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.TextUtils;
import android.util.Log;
import android.util.TypedValue;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewOutlineProvider;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The Now playing card, between the Events header and the notifications (EVT-15, ADR 0051): a
 * card in the surface colour with 14 dp corners and the player's accent stripe, as a group's
 * row has (EVT-09, ADR 0045), the track's art, or the player's icon when it has none, the track
 * and its artist on a line each, and Previous, Play or Pause, and Next, the first and last only
 * when the player offers them. A tap opens the player. When the text would be squeezed beside
 * the buttons, as on a narrow phone or with large text, the buttons go below it (A11Y-04).
 *
 * <p>The Rust app decides whether the card shows and what it says; this view reads it again only
 * when the frame's revision changes. It comes and goes as the notifications' rows do, as far as
 * the frame's progress says (ANIM-20). The art comes from the player's media session through the
 * bridge, scaled off the main thread; it stays in memory only, and the old art shows until the
 * new is ready (EVT-13).
 */
final class NowPlayingCard extends FrameLayout {
    private static final String TAG = "MeeGone";
    // The fields of nativeNowPlaying, mirrored in src/android.rs: the player's notification key,
    // the app's name, flags, package, launcher activity, profile serial number, the marker's
    // colour, the track and its artist.
    static final int FIELDS = 9;
    private static final int KEY = 0;
    private static final int LABEL = 1;
    private static final int FLAGS = 2;
    private static final int PACKAGE = 3;
    private static final int ACTIVITY = 4;
    private static final int PROFILE = 5;
    private static final int ACCENT = 6;
    private static final int TITLE = 7;
    private static final int ARTIST = 8;
    private static final int WORK = 1;
    private static final int PLAYING = 2;
    private static final int PREVIOUS = 4;
    private static final int NEXT = 8;
    /** The track, semibold, and its artist (ADR 0045). */
    private static final float TITLE_SP = 15f;
    private static final float ARTIST_SP = 14f;
    private static final int SEMIBOLD = 600;
    /** The side margins (SRS 5.2), inside the page's safe area, and the card's own start. */
    private static final float MARGIN_DP = 16f;
    /** The card's corners and the room around what it holds (ADR 0045). */
    private static final float CORNER_DP = 14f;
    private static final float PADDING_DP = 12f;
    private static final float END_DP = 4f;
    /** Between the card and the Notifications section's header. */
    private static final float BELOW_DP = 4f;
    /** The art, and its corners. */
    private static final float ART_DP = 48f;
    private static final float ART_CORNER_DP = 8f;
    /** The accent stripe at the card's start, as tall as the art (EVT-09). */
    private static final float STRIPE_WIDTH_DP = 3f;
    /** The text's least width beside the buttons: narrower, they go below it (A11Y-04). */
    private static final float LEAST_TEXT_DP = 96f;
    private static final int STAYING = 0;
    private static final int COMING = 1;
    private static final int GOING = 2;

    /** What the user does with the card. */
    interface Listener {
        /** The card was tapped, where it is on the screen (EVT-15, ANIM-08). */
        void tapped(Rect onScreen);

        /** One of its buttons was tapped: {@link Players#PLAY} to {@link Players#NEXT}. */
        void control(int control);
    }

    private final Listener listener;
    private final AppIcons icons;
    private final float density;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Plate plate;
    private final GradientDrawable surface = new GradientDrawable();
    private final Paint stripe = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF stripeAt = new RectF();
    private final Rect clip = new Rect();
    private final ImageView art;
    private final LinearLayout texts;
    private final TextView title;
    private final TextView artist;
    private final ImageButton previous;
    private final ImageButton playPause;
    private final ImageButton next;
    /** Whether the frame says the card shows, and how it moves (ANIM-20). */
    private boolean shown;
    private int role = STAYING;
    private float share;
    /** The card as last filled. */
    private String key = "";
    private String spoken = "";
    private String trackText = "";
    private String artistText = "";
    private String packageName = "";
    private String activity = "";
    private long profile;
    private boolean playing;
    private boolean offersPrevious;
    private boolean offersNext;
    /** The player and track whose art shows or is on its way, or empty while the icon shows. */
    private String artFor = "";
    private Palette palette;

    NowPlayingCard(Context context, AppIcons icons, Listener listener) {
        super(context);
        this.icons = icons;
        this.listener = listener;
        density = getResources().getDisplayMetrics().density;
        int margin = dp(MARGIN_DP);
        setPadding(margin, 0, margin, dp(BELOW_DP));
        setClipChildren(true);

        plate = new Plate(context);
        surface.setCornerRadius(dp(CORNER_DP));
        plate.setBackground(surface);
        // The stripe stays inside the card's corners.
        plate.setClipToOutline(true);
        plate.setFocusable(true);
        plate.setScreenReaderFocusable(true);
        plate.setOnClickListener(view -> tapped());

        art = new ImageView(context);
        art.setScaleType(ImageView.ScaleType.CENTER_CROP);
        // The card's description names the track.
        art.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        art.setOutlineProvider(new ViewOutlineProvider() {
            @Override
            public void getOutline(View view, Outline outline) {
                outline.setRoundRect(0, 0, view.getWidth(), view.getHeight(), dp(ART_CORNER_DP));
            }
        });
        plate.addView(art);

        texts = new LinearLayout(context);
        texts.setOrientation(LinearLayout.VERTICAL);
        texts.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        title = line(context, TITLE_SP);
        title.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
        texts.addView(title, new LinearLayout.LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
        artist = line(context, ARTIST_SP);
        texts.addView(artist, new LinearLayout.LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
        plate.addView(texts);

        // A screen reader reaches the buttons after the card, as a keyboard does (A11Y-06).
        previous = button(context, R.string.media_previous, () -> control(Players.PREVIOUS));
        playPause = button(context, R.string.media_play, () -> control(
                playing ? Players.PAUSE : Players.PLAY));
        next = button(context, R.string.media_next, () -> control(Players.NEXT));
        plate.addView(previous);
        plate.addView(playPause);
        plate.addView(next);

        addView(plate, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
        setVisibility(GONE);
    }

    private static TextView line(Context context, float sp) {
        TextView line = new TextView(context);
        line.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        line.setSingleLine(true);
        line.setEllipsize(TextUtils.TruncateAt.END);
        line.setTextAlignment(TEXT_ALIGNMENT_VIEW_START);
        return line;
    }

    private ImageButton button(Context context, int description, Runnable tapped) {
        ImageButton button = new ImageButton(context);
        button.setScaleType(ImageView.ScaleType.CENTER);
        button.setContentDescription(getResources().getString(description));
        button.setOnClickListener(view -> tapped.run());
        return button;
    }

    /**
     * Whether the frame says the card shows. A card that comes grows in, and one that goes
     * collapses, as {@link #move} says.
     */
    void show(boolean shown) {
        if (shown == this.shown) {
            return;
        }
        this.shown = shown;
        role = shown ? COMING : GOING;
        setVisibility(VISIBLE);
        plate.setEnabled(shown);
    }

    /**
     * Draws the card {@code progress} of the way through Events' change, from 0 to 10 000
     * (ANIM-20): coming, it slides down into its full height and fades in; going, it collapses
     * and fades out, and is hidden at the end.
     */
    void move(int progress) {
        float at = Math.min(1f, Math.max(0f, progress / 10_000f));
        float now;
        if (role == COMING) {
            now = at;
        } else if (role == GOING) {
            now = 1f - at;
        } else {
            now = shown ? 1f : 0f;
        }
        if (at >= 1f) {
            if (role == GOING) {
                setVisibility(GONE);
                showIcon();
            }
            role = STAYING;
        }
        if (now != share) {
            share = now;
            setAlpha(share);
            requestLayout();
        }
    }

    /** Shows the card as {@link #FIELDS} fields say. */
    void fill(String[] fields) {
        if (fields == null || fields.length < FIELDS) {
            return;
        }
        String wasKey = key;
        String wasTrack = trackText;
        key = fields[KEY];
        int flags = parse(fields[FLAGS]);
        boolean work = (flags & WORK) != 0;
        playing = (flags & PLAYING) != 0;
        offersPrevious = (flags & PREVIOUS) != 0;
        offersNext = (flags & NEXT) != 0;
        packageName = fields[PACKAGE];
        activity = fields[ACTIVITY];
        profile = parseLong(fields[PROFILE]);
        stripe.setColor(parse(fields[ACCENT]));
        trackText = fields[TITLE];
        artistText = fields[ARTIST];
        spoken = A11y.appName(getResources(), fields[LABEL], work);

        title.setText(trackText);
        artist.setText(artistText);
        artist.setVisibility(artistText.isEmpty() ? GONE : VISIBLE);
        previous.setVisibility(offersPrevious ? VISIBLE : GONE);
        next.setVisibility(offersNext ? VISIBLE : GONE);
        playPause.setContentDescription(getResources().getString(
                playing ? R.string.media_pause : R.string.media_play));
        paintGlyphs();
        String description = artistText.isEmpty()
                ? getResources().getString(R.string.now_playing_description_untitled, spoken,
                        trackText)
                : getResources().getString(R.string.now_playing_description, spoken, trackText,
                        artistText);
        A11y.describe(plate, description, getResources().getString(
                playing ? R.string.now_playing_playing : R.string.now_playing_paused));
        if (!key.equals(wasKey) || !trackText.equals(wasTrack) || artFor.isEmpty()) {
            loadArt(!key.equals(wasKey));
        }
        plate.invalidate();
    }

    /** The theme's colours (THEME-03). */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        surface.setColor(palette.surface);
        plate.setBackground(new RippleDrawable(SettingsRows.pressed(palette.foreground), surface,
                null));
        title.setTextColor(palette.foreground);
        artist.setTextColor(palette.dim);
        for (ImageButton button : new ImageButton[] {previous, playPause, next}) {
            button.setBackground(SettingsRows.ripple(palette.foreground));
        }
        paintGlyphs();
    }

    /** The icons arrived or changed: the card shows its own, if it shows no art. */
    void refreshIcons() {
        if (artFor.isEmpty() && !packageName.isEmpty()) {
            showIcon();
        }
    }

    /** The system asks for memory back (PERF-07): the art goes until the card is read again. */
    void trim() {
        showIcon();
    }

    private void paintGlyphs() {
        if (palette == null) {
            return;
        }
        Context context = getContext();
        int ink = palette.foreground;
        previous.setImageDrawable(Glyphs.tinted(context, R.drawable.glyph_previous, ink));
        playPause.setImageDrawable(Glyphs.tinted(context,
                playing ? R.drawable.glyph_pause : R.drawable.glyph_play, ink));
        next.setImageDrawable(Glyphs.tinted(context, R.drawable.glyph_next, ink));
    }

    /**
     * Shows the art of the track playing, scaled to the card off the main thread. Until it is
     * ready, the old art stays for the same player, and the icon shows for a new one.
     */
    private void loadArt(boolean newPlayer) {
        Bitmap source = Bridge.get(getContext()).nowPlayingArt(key);
        if (source == null) {
            showIcon();
            return;
        }
        if (newPlayer || artFor.isEmpty()) {
            showIcon();
        }
        String wanted = key + "\n" + trackText;
        artFor = wanted;
        int size = dp(ART_DP);
        ImageCard.DECODER.execute(() -> {
            Bitmap scaled = scaled(source, size);
            main.post(() -> {
                if (!wanted.equals(artFor) || scaled == null) {
                    if (wanted.equals(artFor)) {
                        showIcon();
                    }
                    return;
                }
                art.setImageBitmap(scaled);
                art.setScaleType(ImageView.ScaleType.CENTER_CROP);
                art.setClipToOutline(true);
            });
        });
    }

    /** {@code source} scaled to cover a square {@code size} wide, or null if it can't be. */
    private static Bitmap scaled(Bitmap source, int size) {
        try {
            Bitmap readable = source;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                    && source.getConfig() == Bitmap.Config.HARDWARE) {
                readable = source.copy(Bitmap.Config.ARGB_8888, false);
            }
            if (readable == null || readable.getWidth() <= 0 || readable.getHeight() <= 0) {
                return null;
            }
            float scale = Math.max(size / (float) readable.getWidth(),
                    size / (float) readable.getHeight());
            return Bitmap.createScaledBitmap(readable,
                    Math.max(1, Math.round(readable.getWidth() * scale)),
                    Math.max(1, Math.round(readable.getHeight() * scale)), true);
        } catch (RuntimeException | OutOfMemoryError e) {
            Log.w(TAG, "Couldn't scale a track's art: " + e.getClass().getSimpleName());
            return null;
        }
    }

    /** The player's icon in place of art, as a group's row shows it. */
    private void showIcon() {
        artFor = "";
        art.setClipToOutline(false);
        art.setScaleType(ImageView.ScaleType.FIT_CENTER);
        art.setImageDrawable(packageName.isEmpty()
                ? null : icons.get(profile, packageName, activity));
    }

    private void tapped() {
        if (!shown) {
            return;
        }
        int[] at = new int[2];
        plate.getLocationOnScreen(at);
        listener.tapped(new Rect(at[0], at[1], at[0] + plate.getWidth(),
                at[1] + plate.getHeight()));
    }

    private void control(int control) {
        if (shown) {
            listener.control(control);
        }
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        super.onMeasure(widthSpec,
                MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED));
        int full = getMeasuredHeight();
        setMeasuredDimension(getMeasuredWidth(), Math.round(full * share));
    }

    @Override
    protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        super.onLayout(changed, left, top, right, bottom);
        int full = plate.getMeasuredHeight() + getPaddingBottom();
        int slot = bottom - top;
        if (slot >= full || share >= 1f) {
            plate.setTranslationY(0);
            plate.setClipBounds(null);
        } else if (role == GOING) {
            // Cut off from below, so it collapses.
            plate.setTranslationY(0);
            clip.set(0, 0, plate.getWidth(), slot);
            plate.setClipBounds(clip);
        } else {
            // Its bottom first, so it slides down from above.
            plate.setTranslationY(slot - full);
            clip.set(0, full - slot, plate.getWidth(), plate.getHeight());
            plate.setClipBounds(clip);
        }
    }

    private int dp(float value) {
        return Math.round(value * density);
    }

    private static int parse(String field) {
        try {
            return Integer.parseInt(field);
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    private static long parseLong(String field) {
        try {
            return Long.parseLong(field);
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    /**
     * The card itself: the stripe, the art, the text and the buttons, laid out at its start and
     * its end, mirrored right to left (L10N-02). The buttons keep their order, as time runs the
     * same way in every language.
     */
    private final class Plate extends ViewGroup {
        /** Whether the buttons are below the text, which would be too narrow beside them. */
        private boolean below;

        Plate(Context context) {
            super(context);
            setWillNotDraw(false);
        }

        @Override
        protected void onMeasure(int widthSpec, int heightSpec) {
            int width = MeasureSpec.getSize(widthSpec);
            int artSize = dp(ART_DP);
            int target = dp(A11y.TARGET_DP);
            int exactArt = MeasureSpec.makeMeasureSpec(artSize, MeasureSpec.EXACTLY);
            art.measure(exactArt, exactArt);
            int exactTarget = MeasureSpec.makeMeasureSpec(target, MeasureSpec.EXACTLY);
            int buttons = 0;
            for (View button : new View[] {previous, playPause, next}) {
                if (button.getVisibility() != GONE) {
                    button.measure(exactTarget, exactTarget);
                    buttons += target;
                }
            }
            int inner = width - dp(MARGIN_DP) - dp(END_DP);
            int beside = inner - artSize - dp(PADDING_DP) - buttons;
            below = beside < dp(LEAST_TEXT_DP);
            int textWidth = Math.max(0, below ? inner - artSize - dp(PADDING_DP) - dp(PADDING_DP)
                    : beside);
            texts.measure(MeasureSpec.makeMeasureSpec(textWidth, MeasureSpec.EXACTLY),
                    MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED));
            int line = Math.max(artSize, texts.getMeasuredHeight());
            if (!below) {
                line = Math.max(line, target);
            }
            int height = dp(PADDING_DP) + line + (below ? target : 0) + dp(PADDING_DP);
            setMeasuredDimension(width, resolveSize(height, heightSpec));
        }

        @Override
        protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
            int width = right - left;
            int padding = dp(PADDING_DP);
            int artSize = art.getMeasuredWidth();
            int target = dp(A11y.TARGET_DP);
            int line = Math.max(artSize, texts.getMeasuredHeight());
            if (!below) {
                line = Math.max(line, target);
            }
            int start = dp(MARGIN_DP);
            place(art, start, padding + (line - artSize) / 2, width);
            place(texts, start + artSize + padding,
                    padding + (line - texts.getMeasuredHeight()) / 2, width);
            int buttons = 0;
            for (View button : new View[] {previous, playPause, next}) {
                if (button.getVisibility() != GONE) {
                    buttons += target;
                }
            }
            int y = below ? padding + line : padding + (line - target) / 2;
            int x = width - dp(END_DP) - buttons;
            if (getLayoutDirection() == LAYOUT_DIRECTION_RTL) {
                x = dp(END_DP);
            }
            for (View button : new View[] {previous, playPause, next}) {
                if (button.getVisibility() != GONE) {
                    button.layout(x, y, x + target, y + target);
                    x += target;
                }
            }
        }

        /** Lays {@code view} out at {@code x} from the start, mirrored right to left. */
        private void place(View view, int x, int y, int width) {
            int w = view.getMeasuredWidth();
            int left = getLayoutDirection() == LAYOUT_DIRECTION_RTL ? width - x - w : x;
            view.layout(left, y, left + w, y + view.getMeasuredHeight());
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            // The player's accent, at the card's start, beside the art (EVT-09).
            float stripeWidth = dp(STRIPE_WIDTH_DP);
            float left = getLayoutDirection() == LAYOUT_DIRECTION_RTL
                    ? getWidth() - stripeWidth : 0f;
            stripeAt.set(left, art.getTop(), left + stripeWidth, art.getBottom());
            canvas.drawRoundRect(stripeAt, stripeWidth, stripeWidth, stripe);
        }

        // A tap opens the player, and each button is an action too (A11Y-05).
        @Override
        public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
            super.onInitializeAccessibilityNodeInfo(info);
            if (!shown) {
                return;
            }
            info.addAction(new AccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK,
                    getResources().getString(R.string.action_open_player)));
            if (offersPrevious) {
                info.addAction(new AccessibilityAction(R.id.action_media_previous,
                        getResources().getString(R.string.media_previous)));
            }
            info.addAction(new AccessibilityAction(R.id.action_media_play_pause,
                    getResources().getString(playing ? R.string.media_pause : R.string.media_play)));
            if (offersNext) {
                info.addAction(new AccessibilityAction(R.id.action_media_next,
                        getResources().getString(R.string.media_next)));
            }
        }

        @Override
        public boolean performAccessibilityAction(int action, Bundle arguments) {
            if (shown) {
                if (action == R.id.action_media_previous && offersPrevious) {
                    control(Players.PREVIOUS);
                    return true;
                }
                if (action == R.id.action_media_play_pause) {
                    control(playing ? Players.PAUSE : Players.PLAY);
                    return true;
                }
                if (action == R.id.action_media_next && offersNext) {
                    control(Players.NEXT);
                    return true;
                }
            }
            return super.performAccessibilityAction(action, arguments);
        }
    }
}
