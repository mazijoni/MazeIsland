package com.mazedev.island2;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.media.session.MediaController;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.service.notification.NotificationListenerService;
import android.view.KeyEvent;

/**
 * What the Spotify widget's buttons do. Everything is checked afterwards: when Spotify doesn't react, it's opened instead,
 * so a tap never just does nothing.
 */
final class Music {
    /** Spotify's session, or another player's on phones without Spotify. Null when nothing is running. */
    static MediaController controller(Context c) {
        return Hub.notify == null || Hub.notify.media() == null ? null : Hub.notify.media().forWidget(installed(c));
    }

    static boolean installed(Context c) {
        return c.getPackageManager().getLaunchIntentForPackage(Spotify.APP) != null;
    }

    private static boolean playing(MediaController m) {
        PlaybackState s = m == null ? null : m.getPlaybackState();
        return s != null && (s.getState() == PlaybackState.STATE_PLAYING || s.getState() == PlaybackState.STATE_BUFFERING);
    }

    static void toggle(Context c) {
        MediaController m = controller(c);
        if (playing(m)) {
            m.getTransportControls().pause();
            return;
        }
        if (m != null) m.getTransportControls().play();
        else pressPlay(c);
        // Asleep for a while, Spotify ignores the first request more often than not.
        Hub.MAIN.postDelayed(() -> {
            MediaController now = controller(c);
            if (playing(now)) return;
            if (now != null) now.getTransportControls().play();
            Hub.MAIN.postDelayed(() -> {
                if (!playing(controller(c))) openAnd(c, null, null);
            }, 2000);
        }, 1500);
    }

    /** The play button of a headset, sent to Spotify alone. */
    private static void pressPlay(Context c) {
        Intent press = new Intent(Intent.ACTION_MEDIA_BUTTON).setPackage(Spotify.APP);
        for (ResolveInfo r : c.getPackageManager().queryBroadcastReceivers(press, PackageManager.MATCH_ALL)) {
            Intent i = new Intent(Intent.ACTION_MEDIA_BUTTON).setComponent(new ComponentName(r.activityInfo.packageName, r.activityInfo.name));
            for (int action : new int[]{KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP}) {
                try {
                    c.sendOrderedBroadcast(i.putExtra(Intent.EXTRA_KEY_EVENT, new KeyEvent(action, KeyEvent.KEYCODE_MEDIA_PLAY)), null);
                } catch (SecurityException e) {
                    return; // Not meant for other apps in this version. The check afterwards opens Spotify.
                }
            }
        }
    }

    static void next(Context c) {
        MediaController m = controller(c);
        if (m != null) m.getTransportControls().skipToNext();
        else toggle(c);
    }

    static void previous(Context c) {
        MediaController m = controller(c);
        if (m != null) m.getTransportControls().skipToPrevious();
        else toggle(c);
    }

    static void seek(Context c, float part) {
        MediaController m = controller(c);
        if (m == null || m.getMetadata() == null) return;
        long duration = m.getMetadata().getLong(android.media.MediaMetadata.METADATA_KEY_DURATION);
        if (duration > 0) m.getTransportControls().seekTo((long) (duration * part));
    }

    static void custom(Context c, String action) {
        MediaController m = controller(c);
        if (m != null) m.getTransportControls().sendCustomAction(action, null);
    }

    static void queue(Context c, long id) {
        MediaController m = controller(c);
        if (m == null) return;
        m.getTransportControls().skipToQueueItem(id);
        if (!playing(m)) m.getTransportControls().play();
    }

    /** Asks Spotify to play it, and opens it there when that didn't start anything. */
    static void play(Context c, String path) {
        Uri uri = new Spotify.Item(path, "").uri();
        MediaController m = controller(c);
        if (m == null) {
            openAnd(c, uri, uri);
            return;
        }
        String before = song(m);
        boolean was = playing(m);
        m.getTransportControls().playFromUri(uri, null);
        Hub.MAIN.postDelayed(() -> {
            MediaController now = controller(c);
            boolean started = playing(now) && (!was || !song(now).equals(before));
            if (!started) openAnd(c, uri, null);
        }, 2500);
    }

    private static String song(MediaController m) {
        android.media.MediaMetadata d = m == null ? null : m.getMetadata();
        return d == null ? "" : d.getString(android.media.MediaMetadata.METADATA_KEY_TITLE) + "|" + d.getString(android.media.MediaMetadata.METADATA_KEY_ARTIST);
    }

    /** Opens Spotify, on {@code show} if given, and starts playing as soon as it's awake. */
    private static void openAnd(Context c, Uri show, Uri play) {
        if (installed(c)) {
            if (show == null) Apps.openPackage(c, Spotify.APP);
            else Apps.start(c, new Intent(Intent.ACTION_VIEW, show).setPackage(Spotify.APP));
            awake(c, play, 12);
        } else {
            Apps.start(c, new Intent(Intent.ACTION_VIEW, show == null ? Uri.parse("https://open.spotify.com")
                    : Uri.parse("https://open.spotify.com/" + show.getSchemeSpecificPart().replace(':', '/'))));
        }
    }

    private static void awake(Context c, Uri play, int tries) {
        Hub.MAIN.postDelayed(() -> {
            MediaController m = controller(c);
            if (playing(m)) return;
            if (m == null) {
                if (tries > 0) awake(c, play, tries - 1);
            } else if (play != null) {
                m.getTransportControls().playFromUri(play, null);
            } else {
                m.getTransportControls().play();
            }
        }, 1000);
    }

    /** True when the widget can see and control players. */
    static boolean ready(Context c) {
        if (Hub.notify != null) return true;
        // Allowed but not connected yet, which happens right after an update.
        NotificationListenerService.requestRebind(new ComponentName(c, NotifyService.class));
        return false;
    }

    private Music() {}
}
