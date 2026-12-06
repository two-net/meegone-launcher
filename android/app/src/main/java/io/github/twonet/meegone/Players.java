package io.github.twonet.meegone;

import android.app.Notification;
import android.content.Context;
import android.graphics.Bitmap;
import android.media.MediaMetadata;
import android.media.session.MediaController;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;

/**
 * The media sessions behind players' notifications, for Events' Now playing card (EVT-15, ADR
 * 0051). A notification that carries a session is a player's: the bridge reads it with the
 * others, and this says what its player is doing and offers, and the track and its artist as
 * the session gives them. A change to either reports itself as a notification change, so the
 * card follows the player even when it doesn't post again.
 *
 * <p>Each session is reached through the notification that carries it, so a player shows only
 * while its app keeps that notification, as in the system's shade, and a work profile's player
 * is reached as its notification is. No permission beyond notification access is needed. What
 * the sessions say crosses into Rust's memory and the card only, and is never logged (EVT-13).
 */
final class Players {
    private static final String TAG = "MeeGone";
    // What the Now playing card's buttons send, mirrored in
    // crates/core/data/src/android/notifications.rs and src/android.rs.
    static final int PLAY = 0;
    static final int PAUSE = 1;
    static final int PREVIOUS = 2;
    static final int NEXT = 3;
    // A player's flags, mirrored in crates/core/data/src/notification_records.rs.
    static final int MEDIA = 16;
    static final int PLAYING = 32;
    static final int MEDIA_PREVIOUS = 64;
    static final int MEDIA_NEXT = 128;
    /** The track's art, best first (EVT-15). */
    private static final String[] ART = {
        MediaMetadata.METADATA_KEY_ART,
        MediaMetadata.METADATA_KEY_ALBUM_ART,
        MediaMetadata.METADATA_KEY_DISPLAY_ICON,
    };

    /** What a player says, as its notification is read. */
    static final class Track {
        /** The track and its artist, or empty where the session doesn't say. */
        final String title;
        final String artist;
        /** {@link #MEDIA}, and what it is doing and offers. */
        final int flags;

        Track(String title, String artist, int flags) {
            this.title = title;
            this.artist = artist;
            this.flags = flags;
        }
    }

    private final Context context;
    private final Handler main = new Handler(Looper.getMainLooper());
    /** The session of each player's notification, by its key, as last read. */
    private final Map<String, MediaController> controllers = new HashMap<>();
    /** One for every session: any change is read again with the notifications. */
    private final MediaController.Callback changed = new MediaController.Callback() {
        @Override
        public void onPlaybackStateChanged(PlaybackState state) {
            Bridge.notificationsChanged();
        }

        @Override
        public void onMetadataChanged(MediaMetadata metadata) {
            Bridge.notificationsChanged();
        }

        @Override
        public void onSessionDestroyed() {
            Bridge.notificationsChanged();
        }
    };

    Players(Context context) {
        this.context = context;
    }

    /**
     * The player behind notification {@code key}, if its {@code extras} carry a media session,
     * or null. Its session is kept, and watched, until {@link #keep} no longer names it.
     */
    synchronized Track read(String key, Bundle extras) {
        MediaSession.Token token = token(extras);
        if (token == null) {
            return null;
        }
        MediaController controller = controllers.get(key);
        if (controller == null || !token.equals(controller.getSessionToken())) {
            if (controller != null) {
                controller.unregisterCallback(changed);
            }
            controller = new MediaController(context, token);
            controller.registerCallback(changed, main);
            controllers.put(key, controller);
        }
        int flags = MEDIA;
        PlaybackState state = controller.getPlaybackState();
        if (state != null) {
            if (playing(state.getState())) {
                flags |= PLAYING;
            }
            long actions = state.getActions();
            if ((actions & PlaybackState.ACTION_SKIP_TO_PREVIOUS) != 0) {
                flags |= MEDIA_PREVIOUS;
            }
            if ((actions & PlaybackState.ACTION_SKIP_TO_NEXT) != 0) {
                flags |= MEDIA_NEXT;
            }
        }
        MediaMetadata metadata = controller.getMetadata();
        return new Track(
                text(metadata, MediaMetadata.METADATA_KEY_DISPLAY_TITLE,
                        MediaMetadata.METADATA_KEY_TITLE),
                text(metadata, MediaMetadata.METADATA_KEY_ARTIST,
                        MediaMetadata.METADATA_KEY_ALBUM_ARTIST,
                        MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE),
                flags);
    }

    /** Lets go of every session but those of {@code keys}, the players just read. */
    synchronized void keep(Set<String> keys) {
        controllers.entrySet().removeIf(entry -> {
            if (keys.contains(entry.getKey())) {
                return false;
            }
            entry.getValue().unregisterCallback(changed);
            return true;
        });
    }

    /** Lets go of every session, as the listener disconnected. */
    synchronized void clear() {
        for (MediaController controller : controllers.values()) {
            controller.unregisterCallback(changed);
        }
        controllers.clear();
    }

    /**
     * Sends {@code control}, one of {@link #PLAY} to {@link #NEXT}, to the session of
     * notification {@code key} (EVT-15). A player that has gone does nothing. Returns null, or a
     * {@link Problems} code if the session refused it.
     */
    String control(String key, int control) {
        MediaController controller;
        synchronized (this) {
            controller = controllers.get(key);
        }
        if (controller == null) {
            return null;
        }
        try {
            MediaController.TransportControls transport = controller.getTransportControls();
            switch (control) {
                case PLAY:
                    transport.play();
                    break;
                case PAUSE:
                    transport.pause();
                    break;
                case PREVIOUS:
                    transport.skipToPrevious();
                    break;
                case NEXT:
                    transport.skipToNext();
                    break;
                default:
                    break;
            }
            return null;
        } catch (RuntimeException e) {
            Log.w(TAG, "Couldn't control a player: " + e.getClass().getSimpleName());
            return Problems.NOTIFICATION_ACTION_UNAVAILABLE;
        }
    }

    /**
     * The art of the track notification {@code key}'s player plays, as large as the session
     * gives it, or null if it gives none. Memory only (EVT-13).
     */
    Bitmap art(String key) {
        MediaController controller;
        synchronized (this) {
            controller = controllers.get(key);
        }
        if (controller == null) {
            return null;
        }
        try {
            MediaMetadata metadata = controller.getMetadata();
            if (metadata == null) {
                return null;
            }
            for (String art : ART) {
                Bitmap bitmap = metadata.getBitmap(art);
                if (bitmap != null && !bitmap.isRecycled()) {
                    return bitmap;
                }
            }
        } catch (RuntimeException e) {
            Log.w(TAG, "Couldn't read a track's art: " + e.getClass().getSimpleName());
        }
        return null;
    }

    @SuppressWarnings("deprecation") // getParcelable(String, Class) needs Android 13.
    private static MediaSession.Token token(Bundle extras) {
        try {
            Object token = extras.getParcelable(Notification.EXTRA_MEDIA_SESSION);
            return token instanceof MediaSession.Token ? (MediaSession.Token) token : null;
        } catch (RuntimeException e) {
            // Unreadable: not a player Events can show.
            return null;
        }
    }

    /** Playing, or about to: the card offers Pause. */
    private static boolean playing(int state) {
        switch (state) {
            case PlaybackState.STATE_PLAYING:
            case PlaybackState.STATE_BUFFERING:
            case PlaybackState.STATE_CONNECTING:
            case PlaybackState.STATE_FAST_FORWARDING:
            case PlaybackState.STATE_REWINDING:
            case PlaybackState.STATE_SKIPPING_TO_NEXT:
            case PlaybackState.STATE_SKIPPING_TO_PREVIOUS:
            case PlaybackState.STATE_SKIPPING_TO_QUEUE_ITEM:
                return true;
            default:
                return false;
        }
    }

    /** The first of {@code keys} that holds text, or an empty string. */
    private static String text(MediaMetadata metadata, String... keys) {
        if (metadata == null) {
            return "";
        }
        for (String key : keys) {
            CharSequence text = metadata.getText(key);
            if (text != null && text.toString().trim().length() > 0) {
                return text.toString().trim();
            }
        }
        return "";
    }
}
