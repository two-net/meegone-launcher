package io.github.twonet.meegone;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.LauncherActivityInfo;
import android.content.pm.LauncherApps;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;
import android.graphics.drawable.AdaptiveIconDrawable;
import android.graphics.drawable.BitmapDrawable;
import android.graphics.drawable.Drawable;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.UserHandle;
import android.os.UserManager;
import java.lang.ref.WeakReference;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * The Applications grid's icons (ADR 0010). They are pixels only the views use, so they stay in
 * Java and never cross into Rust.
 *
 * <p>Every icon has one shape, the N9's squircle (APPS-15, ADR 0048): {@link #shaped} masks an
 * adaptive icon's layers to it, and draws a legacy single-image icon on a neutral plate of the
 * same shape. The work badge goes on after, so the shape never cuts it off (APPS-20). Whatever
 * else draws in the icons' shape, such as a placeholder, a folder or a shadow, takes it from
 * {@link #shape} or {@link #outline}.
 *
 * <p>Icons load on one background thread, in the order the grid asks, and are drawn once into
 * a bitmap of the size the grid shows, so a few hundred icons stay small and quick to draw.
 * Until one arrives, the cell shows a placeholder of the same size and shape, so the layout
 * never shifts (PERF-04).
 *
 * <p>It holds the {@link #HELD} icons asked for last, enough for the grid's cells near sight,
 * Events and Recent. An older one lives on only while a view still draws it, and comes back
 * from there without loading again; so 300 apps never mean 300 bitmaps, nor 300 textures
 * (PERF-07, ADR 0041). When memory runs short, {@link #trim} keeps only the icons a view still
 * draws.
 *
 * <p>When a package changes, as on an update, its icons are loaded again. Everything else runs
 * on the main thread.
 */
final class AppIcons {
    /**
     * The exponent of every icon's squircle, |x|^n + |y|^n = 1 (SRS 5.2, ADR 0048): 4, the N9's
     * shape. 2 would be a circle, and the larger it is, the squarer.
     */
    private static final double EXPONENT = 4;
    /**
     * Points on the squircle's outline, 2.5° apart from its centre. The straight piece between
     * two stays within 0.1 px of the curve on a 224 px icon, 56 dp at 4×.
     */
    private static final int POINTS = 144;
    /** The outline in a square from 0 to 1 on each axis: x and y of each point, in turn. */
    private static final float[] OUTLINE = unitOutline();
    /** The corners, as a share of the side, of the rounded square with the squircle's area. */
    private static final float SAME_AREA_CORNER = 0.29f;
    /** An adaptive icon's layers are 108 dp around the 72 dp its shape shows. */
    private static final float ADAPTIVE_LAYERS = 108f / 72f;
    /** A legacy icon's longer side, as a share of its plate, which leaves the icon's own shape. */
    private static final float LEGACY_SCALE = 0.7f;
    /**
     * The plate behind a legacy icon: white, as Android's own launcher gives such icons, and the
     * same in both themes, so the icon and its accent never depend on the theme.
     */
    private static final int PLATE = Color.WHITE;

    /** One thread for the whole process: icons load in order, behind the scenes. */
    private static final ExecutorService LOADER = Executors.newSingleThreadExecutor(task -> {
        Thread thread = new Thread(task, "MeeGone icons");
        thread.setPriority(Thread.NORM_PRIORITY - 1);
        return thread;
    });

    private final Context context;
    private final int sizePx;
    private final int densityDpi;
    private final Handler main = new Handler(Looper.getMainLooper());
    /** Runs when icons arrive or change, so the grid asks again. */
    private final Runnable onChange;
    /**
     * How many icons are held at most: the grid's cells near sight, about two screens at its
     * densest, with Events' and Recent's.
     */
    static final int HELD = 96;

    /** The icons held, the one asked for longest ago first. */
    private final Map<String, Drawable> loaded = new LinkedHashMap<String, Drawable>(
            HELD, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, Drawable> eldest) {
            if (size() <= HELD) {
                return false;
            }
            if (released.size() >= HELD) {
                forgetCollected();
            }
            released.put(eldest.getKey(), new WeakReference<>(eldest.getValue()));
            return true;
        }
    };
    /**
     * Icons let go, as more were asked for or by {@link #trim}: each lives on only while a view
     * still draws it, and comes back from here without loading again.
     */
    private final Map<String, WeakReference<Drawable>> released = new HashMap<>();
    /** Icons on their way, or that couldn't be loaded until their package changes. */
    private final Set<String> asked = new HashSet<>();
    private final LauncherApps.Callback forgetChanged = new LauncherApps.Callback() {
        @Override
        public void onPackageAdded(String packageName, UserHandle user) {
            forget(packageName, user);
        }

        @Override
        public void onPackageRemoved(String packageName, UserHandle user) {
            forget(packageName, user);
        }

        @Override
        public void onPackageChanged(String packageName, UserHandle user) {
            forget(packageName, user);
        }

        @Override
        public void onPackagesAvailable(String[] packageNames, UserHandle user,
                boolean replacing) {
            for (String packageName : packageNames) {
                forget(packageName, user);
            }
        }

        @Override
        public void onPackagesUnavailable(String[] packageNames, UserHandle user,
                boolean replacing) {}
    };
    /** Bumped by {@link #clear}, so icons loaded before it are dropped. */
    private int generation;
    private boolean watching;

    AppIcons(Context context, int sizePx, Runnable onChange) {
        this.context = context.getApplicationContext();
        this.sizePx = sizePx;
        this.densityDpi = context.getResources().getDisplayMetrics().densityDpi;
        this.onChange = onChange;
    }

    /**
     * The icon of an app, or null until it arrives: then {@code onChange} runs. {@code profile}
     * is the profile's serial number. An empty {@code activity} asks for the app's own icon, for
     * an app with no icon in the grid, such as one in Events (ADR 0020).
     */
    Drawable get(long profile, String packageName, String activity) {
        String key = key(profile, packageName, activity);
        Drawable icon = loaded.get(key);
        if (icon == null) {
            icon = revive(key);
        }
        if (icon != null || !asked.add(key)) {
            return icon;
        }
        int askedIn = generation;
        LOADER.execute(() -> {
            Drawable found = load(profile, packageName, activity);
            main.post(() -> {
                if (askedIn != generation) {
                    return;
                }
                if (found != null) {
                    asked.remove(key);
                    loaded.put(key, found);
                    onChange.run();
                }
            });
        });
        return null;
    }

    /** An icon {@link #trim} let go that a view still draws, held again; or null. */
    private Drawable revive(String key) {
        WeakReference<Drawable> held = released.remove(key);
        Drawable icon = held == null ? null : held.get();
        if (icon != null) {
            loaded.put(key, icon);
        }
        return icon;
    }

    /**
     * Memory is short (PERF-07, ADR 0041): every icon is held only as long as a view draws it.
     * The grids let go of the icons of cells out of sight first; the rest, such as those in
     * sight, in Events and in Recent, stay and are found again without loading.
     */
    void trim() {
        for (Map.Entry<String, Drawable> icon : loaded.entrySet()) {
            released.put(icon.getKey(), new WeakReference<>(icon.getValue()));
        }
        loaded.clear();
        forgetCollected();
    }

    /** Forgets the released icons no view drew any more, which are gone. */
    private void forgetCollected() {
        released.values().removeIf(held -> held.get() == null);
    }

    /** How many icons are held, for the debug build's probe. */
    int size() {
        return loaded.size();
    }

    /** Follows package changes while the grid is on screen. */
    void watch() {
        if (watching) {
            return;
        }
        watching = true;
        try {
            context.getSystemService(LauncherApps.class).registerCallback(forgetChanged, main);
        } catch (RuntimeException e) {
            // Icons then stay as they are until the grid comes back.
        }
    }

    /**
     * Stops following package changes, and drops every icon: any of them may change while the
     * grid is away.
     */
    void stopWatching() {
        if (!watching) {
            return;
        }
        watching = false;
        try {
            context.getSystemService(LauncherApps.class).unregisterCallback(forgetChanged);
        } catch (RuntimeException e) {
            // Nothing to undo.
        }
        clear();
    }

    private void clear() {
        generation++;
        loaded.clear();
        released.clear();
        asked.clear();
    }

    private void forget(String packageName, UserHandle user) {
        UserManager users = context.getSystemService(UserManager.class);
        String prefix = key(users.getSerialNumberForUser(user), packageName, "");
        boolean changed = removeStartingWith(loaded.keySet(), prefix);
        changed |= removeStartingWith(asked, prefix);
        removeStartingWith(released.keySet(), prefix);
        if (changed) {
            onChange.run();
        }
    }

    private static boolean removeStartingWith(Set<String> keys, String prefix) {
        boolean removed = false;
        for (Iterator<String> it = keys.iterator(); it.hasNext(); ) {
            if (it.next().startsWith(prefix)) {
                it.remove();
                removed = true;
            }
        }
        return removed;
    }

    /** On the loader thread. */
    private Drawable load(long profile, String packageName, String activity) {
        try {
            UserHandle user = context.getSystemService(UserManager.class)
                    .getUserForSerialNumber(profile);
            if (user == null) {
                return null;
            }
            Drawable source = activity.isEmpty()
                    ? appIcon(packageName, user)
                    : activityIcon(packageName, activity, user);
            if (source == null) {
                return null;
            }
            Bitmap shaped = shaped(source, sizePx);
            Drawable icon = new BitmapDrawable(context.getResources(), shaped);
            Drawable badged = context.getPackageManager().getUserBadgedIcon(icon, user);
            if (badged == icon) {
                return new BitmapDrawable(context.getResources(), finished(shaped));
            }
            // A work app: draw its badge in, so the grid still draws one bitmap per icon.
            Bitmap bitmap = Bitmap.createBitmap(sizePx, sizePx, Bitmap.Config.ARGB_8888);
            badged.setBounds(0, 0, sizePx, sizePx);
            badged.draw(new Canvas(bitmap));
            shaped.recycle();
            return new BitmapDrawable(context.getResources(), finished(bitmap));
        } catch (RuntimeException e) {
            return null;
        }
    }

    /** A launcher activity's icon, or null if it has gone. On the loader thread. */
    private Drawable activityIcon(String packageName, String activity, UserHandle user) {
        Intent intent = new Intent(Intent.ACTION_MAIN)
                .addCategory(Intent.CATEGORY_LAUNCHER)
                .setComponent(new ComponentName(packageName, DebugHooks.realActivity(activity)));
        LauncherActivityInfo info =
                context.getSystemService(LauncherApps.class).resolveActivity(intent, user);
        return info != null ? info.getIcon(densityDpi) : null;
    }

    /**
     * An app's own icon, or the system's default app icon for one MeeGone can't see, such as
     * System UI under Android 11's package visibility. On the loader thread.
     */
    private Drawable appIcon(String packageName, UserHandle user) {
        PackageManager packages = context.getPackageManager();
        try {
            return packages.getApplicationIcon(context.getSystemService(LauncherApps.class)
                    .getApplicationInfo(packageName, 0, user));
        } catch (PackageManager.NameNotFoundException | RuntimeException e) {
            return packages.getDefaultActivityIcon();
        }
    }

    /**
     * {@code icon} drawn in MeeGone's one shape, {@code sizePx} square (APPS-15). An adaptive
     * icon's layers are masked to the squircle. Any other icon is a legacy single image:
     * it is scaled onto a neutral plate of the same shape, keeping its proportions. On any
     * thread.
     */
    static Bitmap shaped(Drawable icon, int sizePx) {
        Bitmap content = Bitmap.createBitmap(sizePx, sizePx, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(content);
        if (icon instanceof AdaptiveIconDrawable && !DebugHooks.legacyIcons()) {
            AdaptiveIconDrawable adaptive = (AdaptiveIconDrawable) icon;
            int outset = Math.round(sizePx * (ADAPTIVE_LAYERS - 1f) / 2f);
            drawLayer(adaptive.getBackground(), canvas, -outset, sizePx + outset);
            drawLayer(adaptive.getForeground(), canvas, -outset, sizePx + outset);
        } else {
            canvas.drawColor(PLATE);
            int width = icon.getIntrinsicWidth();
            int height = icon.getIntrinsicHeight();
            if (width <= 0 || height <= 0) {
                width = height = 1;
            }
            float scale = sizePx * LEGACY_SCALE / Math.max(width, height);
            int drawnWidth = Math.round(width * scale);
            int drawnHeight = Math.round(height * scale);
            int left = (sizePx - drawnWidth) / 2;
            int top = (sizePx - drawnHeight) / 2;
            icon.setBounds(left, top, left + drawnWidth, top + drawnHeight);
            icon.draw(canvas);
        }
        // Painting the content through the shape, unlike clipping to it, smooths its edge. The
        // path is this call's own: the loader and the accent sampler shape on two threads.
        Bitmap shaped = Bitmap.createBitmap(sizePx, sizePx, Bitmap.Config.ARGB_8888);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setShader(new BitmapShader(content, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP));
        new Canvas(shaped).drawPath(shape(new Path(), 0, 0, sizePx), paint);
        content.recycle();
        return shaped;
    }

    /**
     * {@code path}, emptied, then holding the icons' squircle filling the square at ({@code
     * left}, {@code top}), {@code size} px wide. Each view keeps a path of its own for it, so
     * drawing allocates nothing.
     */
    static Path shape(Path path, float left, float top, float size) {
        path.rewind();
        path.moveTo(left + OUTLINE[0] * size, top + OUTLINE[1] * size);
        for (int i = 2; i < OUTLINE.length; i += 2) {
            path.lineTo(left + OUTLINE[i] * size, top + OUTLINE[i + 1] * size);
        }
        path.close();
        return path;
    }

    /**
     * Sets {@code outline} to the icons' squircle filling a square {@code size} px wide from the
     * view's top left, so the platform's shadow takes the icons' shape. {@code path} is the
     * view's own. The squircle is convex, as Android 10's outlines must be; should rounding ever
     * make it seem otherwise there, the shadow is the rounded square of the squircle's area
     * rather than an exception.
     */
    @SuppressWarnings("deprecation")
    static void outline(Outline outline, Path path, float size) {
        shape(path, 0, 0, size);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            outline.setPath(path);
        } else if (path.isConvex()) {
            outline.setConvexPath(path);
        } else {
            int side = Math.round(size);
            outline.setRoundRect(0, 0, side, side, size * SAME_AREA_CORNER);
        }
    }

    /** {@link #OUTLINE}: the squircle's points, evenly spread by their angle from its centre. */
    private static float[] unitOutline() {
        float[] points = new float[2 * POINTS];
        for (int i = 0; i < POINTS; i++) {
            double angle = 2 * Math.PI * i / POINTS;
            double cos = Math.cos(angle);
            double sin = Math.sin(angle);
            double radius = Math.pow(Math.pow(Math.abs(cos), EXPONENT)
                    + Math.pow(Math.abs(sin), EXPONENT), -1 / EXPONENT);
            points[2 * i] = (float) (0.5 + 0.5 * radius * cos);
            points[2 * i + 1] = (float) (0.5 + 0.5 * radius * sin);
        }
        return points;
    }

    /**
     * {@code bitmap}, drawn, as the grid keeps it: a hardware bitmap, whose pixels live only in
     * graphics memory, once. A software one would be kept twice, in the process and as the
     * GPU's texture, and a mutable one uploaded for every frame whose views hold it, in sight or
     * not (PERF-07, ADR 0041). Where the system has no room for it, an immutable software copy.
     * So nothing may draw an icon on a software canvas: {@link ThemeFade} records a {@link
     * android.graphics.Picture} instead. On the loader thread.
     */
    private static Bitmap finished(Bitmap bitmap) {
        Bitmap kept = bitmap.copy(Bitmap.Config.HARDWARE, false);
        if (kept == null) {
            kept = bitmap.copy(Bitmap.Config.ARGB_8888, false);
        }
        if (kept == null) {
            return bitmap;
        }
        bitmap.recycle();
        return kept;
    }

    /** One of an adaptive icon's layers, which may be missing, drawn over a square. */
    private static void drawLayer(Drawable layer, Canvas canvas, int start, int end) {
        if (layer != null) {
            layer.setBounds(start, start, end, end);
            layer.draw(canvas);
        }
    }

    /** Profile, package and activity; a package's icons share the start of their keys. */
    private static String key(long profile, String packageName, String activity) {
        return profile + "/" + packageName + "/" + activity;
    }
}
