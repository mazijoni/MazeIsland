package com.mazedev.island2;

import android.content.ComponentName;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.Icon;
import android.media.MediaMetadata;
import android.media.session.MediaController;
import android.media.session.MediaSession;
import android.media.session.MediaSessionManager;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.SystemClock;

import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Follows every player on the phone through Android's media sessions. */
final class MediaWatcher implements MediaSessionManager.OnActiveSessionsChangedListener {
    /** A cover, its blurred backdrop and its colour. */
    static final class Art {
        Bitmap cover, backdrop;
        /** Only when the widget wants it. */
        Bitmap large;
        int accent = -1;

        static Art from(Bitmap source, int size) {
            return from(source, size, 0);
        }

        static Art from(Bitmap source, int size, int large) {
            Art a = new Art();
            // Hardware bitmaps can't be read back, and players hand those out too.
            Bitmap b = source.getConfig() == Bitmap.Config.HARDWARE ? source.copy(Bitmap.Config.ARGB_8888, false) : source;
            if (b == null) return a;
            int side = Math.min(b.getWidth(), b.getHeight());
            Bitmap square = Bitmap.createBitmap(b, (b.getWidth() - side) / 2, (b.getHeight() - side) / 2, side, side);
            a.cover = Bitmap.createScaledBitmap(square, size, size, true);
            if (large > 0) a.large = side <= large ? square : Bitmap.createScaledBitmap(square, large, large, true);
            int[] px = new int[64 * 64];
            Bitmap.createScaledBitmap(a.cover, 64, 64, true).getPixels(px, 0, 64, 0, 0, 64, 64);
            a.accent = Native.art(px, 64, 64);
            a.backdrop = Bitmap.createBitmap(px, 64, 64, Bitmap.Config.ARGB_8888);
            return a;
        }
    }

    private final class Player extends MediaController.Callback {
        final MediaController controller;
        final String name;
        final int key;
        String artOf = "";
        int accent = 0xFFFFFFFF;
        boolean cover, icon, shown;
        int likeIcon;
        PlaybackState.CustomAction like;
        String wordsOf = "";
        Bitmap large, backdrop;

        Player(MediaController c) {
            controller = c;
            name = "media:" + c.getPackageName() + ":" + c.getSessionToken().hashCode();
            key = Hub.key(name);
            c.registerCallback(this, Hub.MAIN);
            Bitmap b = Apps.icon(context, c.getPackageName(), iconSize);
            icon = b != null;
            Hub.picture(key * 4 + 3, b);
        }

        @Override
        public void onPlaybackStateChanged(PlaybackState state) {
            send();
        }

        @Override
        public void onMetadataChanged(MediaMetadata metadata) {
            send();
        }

        @Override
        public void onQueueChanged(List<MediaSession.QueueItem> queue) {
            widget();
        }

        @Override
        public void onSessionDestroyed() {
            drop();
            players.remove(controller.getSessionToken());
        }

        void drop() {
            controller.unregisterCallback(this);
            hide();
            for (int i = 0; i <= 3; i++) Hub.picture(key * 4 + i, null);
            Hub.forget(name);
            widget();
        }

        private void hide() {
            if (shown) Hub.event(Native.MEDIA_GONE, "", key);
            shown = false;
        }

        void send() {
            PlaybackState state = controller.getPlaybackState();
            MediaMetadata meta = controller.getMetadata();
            int s = state == null ? PlaybackState.STATE_NONE : state.getState();
            if (meta == null || s == PlaybackState.STATE_NONE || s == PlaybackState.STATE_STOPPED || s == PlaybackState.STATE_ERROR) {
                hide();
                return;
            }
            boolean playing = s == PlaybackState.STATE_PLAYING || s == PlaybackState.STATE_BUFFERING
                    || s == PlaybackState.STATE_SKIPPING_TO_NEXT || s == PlaybackState.STATE_SKIPPING_TO_PREVIOUS;
            double position = Math.max(0, state.getPosition());
            float speed = state.getPlaybackSpeed();
            if (s == PlaybackState.STATE_PLAYING && state.getLastPositionUpdateTime() > 0) {
                position += (SystemClock.elapsedRealtime() - state.getLastPositionUpdateTime()) * speed;
            }
            String title = text(meta, MediaMetadata.METADATA_KEY_DISPLAY_TITLE, MediaMetadata.METADATA_KEY_TITLE);
            String artist = text(meta, MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE,
                    MediaMetadata.METADATA_KEY_ALBUM_ARTIST);
            loadArt(meta, title + artist);
            shown = true;
            findLike(state);
            long duration = meta.getLong(MediaMetadata.METADATA_KEY_DURATION);
            Hub.event(Native.MEDIA, title + Native.SEP + artist, key, icon ? key * 4 + 3 : 0, cover ? key * 4 + 1 : 0,
                    cover ? key * 4 + 2 : 0, accent, playing ? 1 : 0, position, speed,
                    duration, (state.getActions() & PlaybackState.ACTION_SEEK_TO) != 0 ? 1 : 0, likeIcon != 0 ? key * 4 : 0);
            if (playing) findWords(title, artist, duration);
            widget();
        }

        /** The heart, plus or thumb the player offers, with its own picture so it always shows the real state. */
        private void findLike(PlaybackState state) {
            like = SpotifyWidget.find(state.getCustomActions(), "collection", "like", "favorite", "heart", "thumb");
            int wanted = like == null ? 0 : like.getIcon();
            if (wanted == likeIcon) return;
            likeIcon = wanted;
            Drawable d = wanted == 0 ? null : Icon.createWithResource(controller.getPackageName(), wanted).loadDrawable(context);
            if (d == null) likeIcon = 0;
            Bitmap b = d == null ? null : Apps.draw(d, iconSize);
            Hub.picture(key * 4, b != null && Apps.dark(b) ? Apps.white(b) : b);
        }

        private void findWords(String title, String artist, long duration) {
            String song = title + artist;
            if (song.equals(wordsOf) || title.isEmpty() || artist.isEmpty() || duration < 20_000 || Prefs.get(context, "lyrics") == 0
                    || !Lyrics.isMusicApp(context, controller.getPackageName())) {
                return;
            }
            wordsOf = song;
            Lyrics.find(title, artist, duration, words -> {
                if (shown && song.equals(wordsOf)) Hub.event(Native.LYRICS, words, key);
            });
        }

        private void loadArt(MediaMetadata meta, String song) {
            Bitmap found = null;
            for (String k : new String[]{MediaMetadata.METADATA_KEY_ALBUM_ART, MediaMetadata.METADATA_KEY_ART, MediaMetadata.METADATA_KEY_DISPLAY_ICON}) {
                if (found == null) found = meta.getBitmap(k);
            }
            String uri = text(meta, MediaMetadata.METADATA_KEY_ALBUM_ART_URI, MediaMetadata.METADATA_KEY_ART_URI, MediaMetadata.METADATA_KEY_DISPLAY_ICON_URI);
            // Players repeat the same metadata many times per song; the cover is only worked on when it's new.
            String id = song + (found == null ? uri : found.getWidth() + "x" + found.getHeight() + ":" + sample(found));
            if (id.equals(artOf)) return;
            artOf = id;
            Bitmap source = found;
            int wanted = SpotifyWidget.placed(context) ? 320 : 0;
            Hub.WORK.execute(() -> {
                Bitmap b = source != null ? source : open(uri);
                Art art = b == null ? new Art() : Art.from(b, coverSize, wanted);
                Hub.MAIN.post(() -> {
                    if (!id.equals(artOf) || !shown) return;
                    cover = art.cover != null;
                    accent = art.accent;
                    large = art.large;
                    backdrop = art.backdrop;
                    Hub.picture(key * 4 + 1, art.cover);
                    Hub.picture(key * 4 + 2, art.backdrop);
                    send();
                });
            });
        }
    }

    // ---- the widget ----

    private final Runnable pushWidget = () -> SpotifyWidget.push(context(), false);

    private Context context() {
        return context;
    }

    /** Players report several things at once; one drawing is enough for all of them. */
    private void widget() {
        Hub.MAIN.removeCallbacks(pushWidget);
        Hub.MAIN.postDelayed(pushWidget, 80);
    }

    /** Works on the covers again, now also in the widget's size. */
    void widgetAdded() {
        for (Player p : players.values()) {
            if (p.large != null) continue;
            p.artOf = "";
            p.send();
        }
    }

    private Player pick(boolean spotifyOnly) {
        Player best = null;
        for (Player p : players.values()) {
            if (spotifyOnly && !p.controller.getPackageName().equals(Spotify.APP)) continue;
            PlaybackState s = p.controller.getPlaybackState();
            boolean playing = s != null && s.getState() == PlaybackState.STATE_PLAYING;
            if (best == null || playing) best = p;
        }
        return best;
    }

    MediaController forWidget(boolean spotifyOnly) {
        Player p = pick(spotifyOnly);
        return p == null ? null : p.controller;
    }

    /** Null when there's nothing worth showing. */
    SpotifyWidget.Track track(boolean spotifyOnly) {
        Player p = pick(spotifyOnly);
        MediaMetadata meta = p == null ? null : p.controller.getMetadata();
        PlaybackState state = p == null ? null : p.controller.getPlaybackState();
        if (meta == null || state == null) return null;
        SpotifyWidget.Track t = new SpotifyWidget.Track();
        t.title = text(meta, MediaMetadata.METADATA_KEY_DISPLAY_TITLE, MediaMetadata.METADATA_KEY_TITLE);
        t.artist = text(meta, MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE, MediaMetadata.METADATA_KEY_ALBUM_ARTIST);
        if (t.title.isEmpty()) return null;
        t.player = p.controller.getPackageName();
        t.live = true;
        t.playing = state.getState() == PlaybackState.STATE_PLAYING || state.getState() == PlaybackState.STATE_BUFFERING;
        t.position = Math.max(0, state.getPosition());
        t.at = state.getLastPositionUpdateTime() > 0 ? state.getLastPositionUpdateTime() : SystemClock.elapsedRealtime();
        t.speed = state.getPlaybackSpeed();
        t.duration = Math.max(0, meta.getLong(MediaMetadata.METADATA_KEY_DURATION));
        t.active = state.getActiveQueueItemId();
        t.custom = state.getCustomActions() == null ? t.custom : state.getCustomActions();
        t.queue = p.controller.getQueue() == null ? t.queue : p.controller.getQueue();
        t.open = p.controller.getSessionActivity();
        t.cover = p.large;
        t.backdrop = p.backdrop;
        if (p.cover) t.accent = p.accent;
        return t;
    }

    private static int sample(Bitmap b) {
        if (b.getConfig() == Bitmap.Config.HARDWARE) return b.getGenerationId();
        int h = 0;
        for (int i = 1; i < 8; i++) h = h * 31 + b.getPixel(b.getWidth() * i / 8, b.getHeight() * i / 8);
        return h;
    }

    private Bitmap open(String uri) {
        // Only pictures shared on the phone. Covers are never fetched from the internet.
        if (!uri.startsWith("content:")) return null;
        BitmapFactory.Options small = new BitmapFactory.Options();
        small.inSampleSize = 2;
        try (InputStream in = context.getContentResolver().openInputStream(Uri.parse(uri))) {
            return BitmapFactory.decodeStream(in, null, small);
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }

    private static String text(MediaMetadata m, String... keys) {
        for (String k : keys) {
            CharSequence s = m.getText(k);
            if (s != null && s.length() > 0) return s.toString();
        }
        return "";
    }

    private final Context context;
    private final MediaSessionManager manager;
    private final Map<MediaSession.Token, Player> players = new HashMap<>();
    private final int coverSize, iconSize;

    MediaWatcher(Context c) {
        context = c;
        manager = c.getSystemService(MediaSessionManager.class);
        float d = c.getResources().getDisplayMetrics().density;
        coverSize = Math.round(56 * d);
        iconSize = Math.round(48 * d);
    }

    void start(ComponentName listener) {
        manager.addOnActiveSessionsChangedListener(this, listener, Hub.MAIN);
        onActiveSessionsChanged(manager.getActiveSessions(listener));
    }

    void stop() {
        manager.removeOnActiveSessionsChangedListener(this);
        for (Player p : players.values()) p.drop();
        players.clear();
    }

    /** After the island (re)starts: pictures and all. */
    void sendAll() {
        List<MediaController> all = new ArrayList<>();
        for (Player p : players.values()) {
            all.add(p.controller);
            p.drop();
        }
        players.clear();
        onActiveSessionsChanged(all);
    }

    @Override
    public void onActiveSessionsChanged(List<MediaController> now) {
        Map<MediaSession.Token, Player> old = new HashMap<>(players);
        if (now != null) {
            for (MediaController c : now) {
                if (old.remove(c.getSessionToken()) != null) continue;
                Player p = new Player(c);
                players.put(c.getSessionToken(), p);
                p.send();
            }
        }
        for (Map.Entry<MediaSession.Token, Player> gone : old.entrySet()) {
            gone.getValue().drop();
            players.remove(gone.getKey());
        }
    }

    void act(int code, int key, float value) {
        for (Player p : players.values()) {
            if (p.key != key) continue;
            MediaController.TransportControls t = p.controller.getTransportControls();
            switch (code) {
                case Native.DO_MEDIA_TOGGLE:
                    PlaybackState s = p.controller.getPlaybackState();
                    if (s != null && s.getState() == PlaybackState.STATE_PLAYING) t.pause();
                    else t.play();
                    break;
                case Native.DO_MEDIA_NEXT:
                    t.skipToNext();
                    break;
                case Native.DO_MEDIA_PREV:
                    t.skipToPrevious();
                    break;
                case Native.DO_MEDIA_SEEK:
                    t.seekTo((long) value);
                    break;
                case Native.DO_MEDIA_LIKE:
                    if (p.like != null) t.sendCustomAction(p.like, null);
                    break;
                case Native.DO_MEDIA_OPEN:
                    if (!NotifyService.send(context, p.controller.getSessionActivity(), null)) {
                        Apps.openPackage(context, p.controller.getPackageName());
                    }
                    break;
            }
            return;
        }
    }
}
