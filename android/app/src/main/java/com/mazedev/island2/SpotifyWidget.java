package com.mazedev.island2;

import android.annotation.TargetApi;
import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.Icon;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.PowerManager;
import android.os.SystemClock;
import android.util.SizeF;
import android.view.View;
import android.widget.RemoteViews;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The home screen widget, made of the same kind of blobs as the island. Android can't blur what's behind a widget, so
 * they're a bit darker. It's told about every change by the player itself through {@link MediaWatcher}, so it's never
 * behind. After a restart, or when Spotify has been closed, it keeps showing the last song and can start it again.
 */
public final class SpotifyWidget extends AppWidgetProvider {
    /** What to show. Position is right at {@code at}. */
    static final class Track {
        String title = "", artist = "", player = "";
        boolean playing, live;
        double position;
        long at, duration, active = MediaSession.QueueItem.UNKNOWN_ID;
        float speed = 1;
        int accent = 0xFF1ED760;
        Bitmap cover, backdrop;
        List<PlaybackState.CustomAction> custom = new ArrayList<>();
        List<MediaSession.QueueItem> queue = new ArrayList<>();
        PendingIntent open;

        double now() {
            double p = playing ? position + (SystemClock.elapsedRealtime() - at) * speed : position;
            return duration > 0 ? Math.min(duration, Math.max(0, p)) : Math.max(0, p);
        }
    }

    private static final String TOGGLE = "toggle", NEXT = "next", PREVIOUS = "previous", SEEK = "seek", CUSTOM = "custom",
            QUEUE = "queue", TAB = "tab";
    private static final String ID = "id";
    private static final int SEEK_PARTS = 12;
    private static final int[] SEEKS = {R.id.s0, R.id.s1, R.id.s2, R.id.s3, R.id.s4, R.id.s5, R.id.s6, R.id.s7, R.id.s8, R.id.s9, R.id.s10, R.id.s11};
    private static final int[] STRIP = {R.id.p0, R.id.p1, R.id.p2, R.id.p3, R.id.p4};
    /** The bar is moved this often while a song plays and the screen is on. */
    private static final long TICK_MS = 4000;

    private static String shown = "";
    private static Track track;

    // ---- from Android ----

    @Override
    public void onUpdate(Context c, AppWidgetManager manager, int[] ids) {
        // A new widget needs the large cover, which isn't kept when nobody shows it.
        if (Hub.notify != null && Hub.notify.media() != null) Hub.notify.media().widgetAdded();
        Spotify.complete(c);
        push(c, true);
    }

    @Override
    public void onAppWidgetOptionsChanged(Context c, AppWidgetManager manager, int id, Bundle options) {
        push(c, true);
    }

    @Override
    public void onReceive(Context c, Intent i) {
        String action = String.valueOf(i.getAction());
        String data = i.getData() == null ? "" : i.getData().getSchemeSpecificPart();
        if (i.getComponent() == null || action.startsWith("android.")) {
            super.onReceive(c, i);
            return;
        }
        Context app = c.getApplicationContext();
        if (action.equals(TAB)) {
            Prefs.store(c).edit().putString("widgetTab", data).apply();
            push(app, true);
            return;
        }
        if (!Music.ready(app)) {
            // Give Android a moment to connect it, then try the same thing again.
            Hub.MAIN.postDelayed(() -> {
                if (Hub.notify != null) run(app, action, data, i);
                else Apps.start(app, new Intent(app, SettingsActivity.class));
            }, 1200);
            return;
        }
        run(app, action, data, i);
    }

    private static void run(Context c, String action, String data, Intent i) {
        switch (action) {
            case TOGGLE:
                // The picture changes at once; the player's own report follows and corrects it if needed.
                if (track != null && track.live) {
                    track.position = track.now();
                    track.at = SystemClock.elapsedRealtime();
                    track.playing = !track.playing;
                    show(c, track, true);
                }
                Music.toggle(c);
                break;
            case NEXT:
                Music.next(c);
                break;
            case PREVIOUS:
                Music.previous(c);
                break;
            case SEEK:
                Music.seek(c, Float.parseFloat(data));
                break;
            case CUSTOM:
                Music.custom(c, data);
                break;
            case QUEUE:
                Music.queue(c, i.getLongExtra(ID, 0));
                break;
        }
    }

    // ---- when to draw ----

    static int[] ids(Context c) {
        return AppWidgetManager.getInstance(c).getAppWidgetIds(new ComponentName(c, SpotifyWidget.class));
    }

    static boolean placed(Context c) {
        return ids(c).length > 0;
    }

    /** Something may have changed. {@code always} draws even when it looks the same. */
    static void push(Context c, boolean always) {
        if (!placed(c)) return;
        Track t = Hub.notify == null || Hub.notify.media() == null ? null : Hub.notify.media().track(Music.installed(c));
        if (t != null) remember(c, t);
        else t = remembered(c);
        show(c.getApplicationContext(), t, always);
    }

    private static void show(Context c, Track t, boolean always) {
        track = t;
        StringBuilder looks = new StringBuilder();
        looks.append(t.title).append(t.artist).append(t.playing).append(t.duration).append(t.accent).append(t.active).append(t.live)
                .append(System.identityHashCode(t.cover)).append(t.queue.size());
        for (PlaybackState.CustomAction a : t.custom) looks.append(a.getAction()).append(a.getIcon());
        if (!always && looks.toString().equals(shown)) {
            move(c);
            return;
        }
        shown = looks.toString();
        AppWidgetManager manager = AppWidgetManager.getInstance(c);
        for (int id : ids(c)) {
            SizeF size = size(manager, id);
            manager.updateAppWidget(id, build(c, t, size, layout(c, size)));
        }
        Hub.MAIN.removeCallbacks(TICK);
        if (t.playing) Hub.MAIN.postDelayed(TICK, TICK_MS);
    }

    private static final Runnable TICK = SpotifyWidget::tick;

    private static void tick() {
        Context c = Hub.notify;
        // Starts again with the next change, or when the screen comes on.
        if (c == null || track == null || !track.playing || !c.getSystemService(PowerManager.class).isInteractive()) return;
        move(c);
    }

    /** Only the bar: everything else stays as it is, so lists keep their place. */
    static void move(Context c) {
        Hub.MAIN.removeCallbacks(TICK);
        if (track == null) return;
        AppWidgetManager manager = AppWidgetManager.getInstance(c);
        for (int id : ids(c)) {
            SizeF size = size(manager, id);
            RemoteViews v = new RemoteViews(c.getPackageName(), layout(c, size));
            bar(c, v, track, size);
            manager.partiallyUpdateAppWidget(id, v);
        }
        if (track.playing) Hub.MAIN.postDelayed(TICK, TICK_MS);
    }

    // ---- the last song, for when nothing is running ----

    private static String rememberedSong = "";

    private static void remember(Context c, Track t) {
        String song = t.title + "|" + t.artist + "|" + (t.cover != null);
        if (song.equals(rememberedSong) || t.title.isEmpty()) return;
        rememberedSong = song;
        Prefs.store(c).edit().putString("lastTitle", t.title).putString("lastArtist", t.artist).putInt("lastAccent", t.accent)
                .putLong("lastDuration", t.duration).apply();
        Bitmap cover = t.cover, backdrop = t.backdrop;
        File dir = c.getFilesDir();
        Hub.WORK.execute(() -> {
            write(new File(dir, "last-cover.png"), cover);
            write(new File(dir, "last-backdrop.png"), backdrop);
        });
    }

    private static void write(File f, Bitmap b) {
        if (b == null) {
            f.delete();
            return;
        }
        try (FileOutputStream out = new FileOutputStream(f)) {
            b.compress(Bitmap.CompressFormat.PNG, 100, out);
        } catch (IOException e) {
            f.delete();
        }
    }

    private static Track remembered(Context c) {
        SharedPreferences p = Prefs.store(c);
        Track t = new Track();
        t.title = p.getString("lastTitle", "");
        t.artist = p.getString("lastArtist", "");
        t.accent = p.getInt("lastAccent", t.accent);
        t.duration = p.getLong("lastDuration", 0);
        t.cover = BitmapFactory.decodeFile(new File(c.getFilesDir(), "last-cover.png").getPath());
        t.backdrop = BitmapFactory.decodeFile(new File(c.getFilesDir(), "last-backdrop.png").getPath());
        return t;
    }

    // ---- drawing ----

    private static SizeF size(AppWidgetManager manager, int id) {
        Bundle o = manager.getAppWidgetOptions(id);
        // Upright, a widget is as narrow and as tall as it gets.
        int w = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH), h = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT);
        return new SizeF(w > 0 ? w : 300, h > 0 ? h : 150);
    }

    private static int layout(Context c, SizeF s) {
        boolean narrow = s.getWidth() < 200;
        if (s.getHeight() < 100) return narrow ? R.layout.widget_tiny : R.layout.widget_row;
        if (narrow) return R.layout.widget_square;
        boolean flip = Prefs.get(c, "widget_flip") != 0;
        if (s.getHeight() >= 260 && Build.VERSION.SDK_INT >= 31) return flip ? R.layout.widget_tall_flip : R.layout.widget_tall;
        if (s.getHeight() < 200 || Spotify.items(c).isEmpty()) return R.layout.widget_wide;
        return flip ? R.layout.widget_mid_flip : R.layout.widget_mid;
    }

    private static RemoteViews build(Context c, Track t, SizeF size, int layout) {
        RemoteViews v = new RemoteViews(c.getPackageName(), layout);
        boolean known = !t.title.isEmpty();
        v.setTextViewText(R.id.title, known ? t.title : "Spotify");
        v.setTextViewText(R.id.artist, known ? t.artist : c.getString(Hub.notify == null ? R.string.widget_no_access : R.string.widget_start));
        boolean tall = layout == R.layout.widget_tall || layout == R.layout.widget_tall_flip;
        boolean mid = layout == R.layout.widget_mid || layout == R.layout.widget_mid_flip;
        boolean full = layout == R.layout.widget_square && t.cover != null;
        boolean behind = full || t.backdrop != null && Prefs.get(c, "backdrop") != 0;
        v.setViewVisibility(R.id.backdrop, behind ? View.VISIBLE : View.GONE);
        if (behind) v.setImageViewBitmap(R.id.backdrop, full ? t.cover : t.backdrop);
        v.setInt(R.id.backdrop, "setImageAlpha", full || Prefs.get(c, "style") != 0 ? 255 : 158);
        glass(c, v, R.id.player_glass, R.id.player_edge, behind, full);
        if (tall || mid) glass(c, v, R.id.more_glass, R.id.more_edge, false, false);
        // Alone it may be lower than its padding would like.
        if (layout == R.layout.widget_wide) v.setViewPadding(R.id.player_body, dp(c, 12), 0, dp(c, 12), 0);
        if (t.cover != null) v.setImageViewBitmap(R.id.cover, rounded(t.cover, layout == R.layout.widget_tiny || layout == R.layout.widget_row ? 0.14f : 0.09f));
        else v.setImageViewResource(R.id.cover, R.drawable.widget_no_cover);

        v.setImageViewResource(R.id.play, t.playing ? R.drawable.ic_pause : R.drawable.ic_play);
        v.setContentDescription(R.id.play, c.getString(t.playing ? R.string.pause : R.string.play));
        v.setInt(R.id.play_plate, "setColorFilter", t.accent);
        v.setOnClickPendingIntent(R.id.play, tap(c, TOGGLE, ""));
        v.setOnClickPendingIntent(R.id.next, tap(c, NEXT, ""));
        v.setOnClickPendingIntent(R.id.previous, tap(c, PREVIOUS, ""));
        PendingIntent open = t.open != null ? t.open : openSpotify(c);
        for (int id : new int[]{R.id.cover, R.id.words}) v.setOnClickPendingIntent(id, open);

        // Spotify's own extra buttons: like, shuffle and so on, with its own pictures, so they always show the real state.
        PlaybackState.CustomAction like = find(t.custom, "collection", "like", "favorite", "heart", "save", "thumb", "add");
        PlaybackState.CustomAction mix = find(t.custom, "shuffle", "repeat");
        for (PlaybackState.CustomAction a : t.custom) {
            if (like == null && a != mix) like = a;
            else if (mix == null && a != like) mix = a;
        }
        extra(c, v, R.id.left, mix, t.player);
        extra(c, v, R.id.right, like, t.player);

        for (int i = 0; i < SEEK_PARTS; i++) {
            // The first part starts the song over; the others go to their middle.
            float part = i == 0 ? 0 : (i + 0.5f) / SEEK_PARTS;
            v.setOnClickPendingIntent(SEEKS[i], tap(c, SEEK, String.valueOf(part)));
        }
        bar(c, v, t, size);
        if (mid) strip(c, v);
        if (Build.VERSION.SDK_INT >= 31 && tall) lists(c, v, t);
        return v;
    }

    /** The settings under Look, on one blob. Not how round it is: it has the corners of every other widget. */
    private static void glass(Context c, RemoteViews v, int glass, int edge, boolean behind, boolean clear) {
        boolean acrylic = Prefs.get(c, "style") == 0;
        // Without a blur, much lighter than this is hard to read on a busy wallpaper. A cover is darkened less.
        float dark = !acrylic ? behind ? 0.6f : 1 : Math.max(0.7f, Prefs.get(c, "darkness") / 100) * (behind ? 0.8f : 1);
        v.setImageViewResource(glass, acrylic ? R.drawable.widget_glass : R.drawable.widget_black);
        v.setInt(glass, "setImageAlpha", clear ? 0 : Math.round(255 * dark));
        v.setViewVisibility(edge, acrylic ? View.VISIBLE : View.GONE);
    }

    private static Context waiting;
    private static final Runnable RESTYLE = () -> push(waiting, true);

    /** A setting it follows may have changed. Waits until a slider stops moving. */
    static void restyle(Context c, String key) {
        if (!key.equals("style") && !key.equals("darkness") && !key.equals("backdrop") && !key.equals("widget_flip")) return;
        waiting = c.getApplicationContext();
        Hub.MAIN.removeCallbacks(RESTYLE);
        Hub.MAIN.postDelayed(RESTYLE, 250);
    }

    static PlaybackState.CustomAction find(List<PlaybackState.CustomAction> all, String... words) {
        if (all == null) return null;
        for (String w : words) {
            for (PlaybackState.CustomAction a : all) {
                if ((a.getAction() + " " + a.getName()).toLowerCase(Locale.ROOT).contains(w)) return a;
            }
        }
        return null;
    }

    private static void extra(Context c, RemoteViews v, int id, PlaybackState.CustomAction a, String player) {
        v.setViewVisibility(id, a == null ? View.INVISIBLE : View.VISIBLE);
        if (a == null) return;
        Icon icon = Icon.createWithResource(player, a.getIcon());
        v.setImageViewIcon(id, icon);
        // Spotify's are black, for a notification that colors them. No color at all leaves the others as they are.
        v.setInt(id, "setColorFilter", dark(c, icon, player + a.getIcon()) ? 0xFFFFFFFF : 0);
        v.setContentDescription(id, a.getName());
        v.setOnClickPendingIntent(id, tap(c, CUSTOM, a.getAction()));
    }

    private static final Map<String, Boolean> darkOnes = new HashMap<>();

    private static boolean dark(Context c, Icon icon, String name) {
        return darkOnes.computeIfAbsent(name, n -> {
            Drawable d = icon.loadDrawable(c);
            return d != null && Apps.dark(Apps.draw(d, 48));
        });
    }

    private static PendingIntent openSpotify(Context c) {
        Intent i = c.getPackageManager().getLaunchIntentForPackage(Spotify.APP);
        if (i == null) i = new Intent(c, SpotifyActivity.class);
        return PendingIntent.getActivity(c, 0, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private static PendingIntent tap(Context c, String action, String data) {
        Intent i = new Intent(c, SpotifyWidget.class).setAction(action).setData(Uri.fromParts("maze", data, null));
        return PendingIntent.getBroadcast(c, 0, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** Elapsed time, length, and the wave. The clock counts by itself, so only the bar needs moving. */
    private static void bar(Context c, RemoteViews v, Track t, SizeF size) {
        double now = t.now();
        boolean counts = t.playing && t.speed > 0;
        v.setViewVisibility(R.id.time, counts ? View.VISIBLE : View.GONE);
        v.setViewVisibility(R.id.time_still, counts ? View.GONE : View.VISIBLE);
        v.setChronometer(R.id.time, SystemClock.elapsedRealtime() - (long) now, null, counts);
        v.setTextViewText(R.id.time_still, clock(now));
        v.setTextViewText(R.id.length, t.duration > 0 ? clock(t.duration) : "");
        float density = c.getResources().getDisplayMetrics().density;
        // Next to the cover, between the two times.
        float width = Math.max(60, size.getWidth() - 12 * 2 - 96 - 14 - 2 * 40);
        v.setImageViewBitmap(R.id.bar, wave(Math.round(width * density), Math.round(20 * density), density,
                t.duration > 0 ? (float) (now / t.duration) : 0, t.playing, t.accent));
    }

    /** Written like Android's own counting clock, which is next to it. */
    private static String clock(double ms) {
        long s = (long) (ms / 1000);
        return s >= 3600 ? String.format(Locale.ROOT, "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60) : String.format(Locale.ROOT, "%02d:%02d", s / 60, s % 60);
    }

    /** The same bar as in the island. */
    private static Bitmap wave(int width, int height, float density, float part, boolean waves, int accent) {
        Bitmap b = Bitmap.createBitmap(Math.max(1, width), Math.max(1, height), Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(b);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeCap(Paint.Cap.ROUND);
        p.setStrokeJoin(Paint.Join.ROUND);
        float thick = 4 * density, y = height / 2f, l = thick / 2 + density, r = width - l, at = l + (r - l) * part, gap = 6 * density;
        p.setStrokeWidth(thick);
        p.setColor(0x40FFFFFF);
        if (at + gap < r) c.drawLine(at + gap, y, r, y, p);
        p.setColor(accent);
        if (at - gap > l) {
            Path line = new Path();
            line.moveTo(l, y);
            float swing = waves ? 3 * density : 0, length = 26 * density;
            for (float x = l; x <= at - gap; x += density) line.lineTo(x, y + swing * (float) Math.sin((x - l) * 2 * Math.PI / length));
            c.drawPath(line, p);
        }
        c.drawLine(at, y - 6 * density, at, y + 6 * density, p);
        return b;
    }

    private static Bitmap rounded(Bitmap from, float part) {
        Bitmap b = Bitmap.createBitmap(from.getWidth(), from.getHeight(), Bitmap.Config.ARGB_8888);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setShader(new BitmapShader(from, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP));
        float r = from.getWidth() * part;
        new Canvas(b).drawRoundRect(0, 0, from.getWidth(), from.getHeight(), r, r, p);
        return b;
    }

    // ---- up next and playlists ----

    /** The first few playlists in a row, and a plus after them while there's room. */
    private static void strip(Context c, RemoteViews v) {
        List<Spotify.Item> items = Spotify.items(c);
        for (int i = 0; i < STRIP.length; i++) {
            int id = STRIP[i];
            v.setViewVisibility(id, i <= items.size() ? View.VISIBLE : View.INVISIBLE);
            if (i == items.size()) {
                v.setImageViewResource(id, R.drawable.ic_edit);
                v.setViewPadding(id, 0, dp(c, 20), 0, dp(c, 20));
                v.setContentDescription(id, c.getString(R.string.edit_playlists));
                v.setOnClickPendingIntent(id, edit(c));
            }
            if (i >= items.size()) continue;
            Spotify.Item item = items.get(i);
            Bitmap cover = Spotify.cover(c, item.path);
            if (cover != null) v.setImageViewBitmap(id, rounded(cover, 0.09f));
            else v.setImageViewResource(id, R.drawable.widget_no_cover);
            v.setViewPadding(id, 0, 0, 0, 0);
            v.setContentDescription(id, item.title.isEmpty() ? c.getString(R.string.playlist) : item.title);
            Intent play = new Intent(c, PlayActivity.class).setData(Uri.fromParts("maze", item.path, null)).putExtra(PlayActivity.PATH, item.path);
            v.setOnClickPendingIntent(id, PendingIntent.getActivity(c, 0, play, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
    }

    private static int dp(Context c, int v) {
        return Math.round(v * c.getResources().getDisplayMetrics().density);
    }

    private static PendingIntent edit(Context c) {
        return PendingIntent.getActivity(c, 0, new Intent(c, SpotifyActivity.class), PendingIntent.FLAG_IMMUTABLE);
    }

    @TargetApi(31)
    private static void lists(Context c, RemoteViews v, Track t) {
        List<MediaSession.QueueItem> next = new ArrayList<>();
        boolean reached = t.active == MediaSession.QueueItem.UNKNOWN_ID;
        for (MediaSession.QueueItem q : t.queue) {
            if (reached && q.getQueueId() != t.active) next.add(q);
            if (q.getQueueId() == t.active) reached = true;
        }
        boolean queue = !next.isEmpty() && !Prefs.store(c).getString("widgetTab", "queue").equals("lists");
        List<Spotify.Item> items = Spotify.items(c);
        v.setViewVisibility(R.id.tab_queue, next.isEmpty() ? View.GONE : View.VISIBLE);
        v.setInt(R.id.tab_queue, "setBackgroundResource", queue ? R.drawable.widget_tab_on : R.drawable.widget_tab);
        v.setInt(R.id.tab_lists, "setBackgroundResource", queue ? R.drawable.widget_tab : R.drawable.widget_tab_on);
        ColorStateList accent = ColorStateList.valueOf(t.accent);
        v.setColorStateList(R.id.tab_queue, "setBackgroundTintList", queue ? accent : null);
        v.setColorStateList(R.id.tab_lists, "setBackgroundTintList", queue ? null : accent);
        v.setTextColor(R.id.tab_queue, queue ? 0xFF000000 : 0xFFFFFFFF);
        v.setTextColor(R.id.tab_lists, queue ? 0xFFFFFFFF : 0xFF000000);
        v.setOnClickPendingIntent(R.id.tab_queue, tap(c, TAB, "queue"));
        v.setOnClickPendingIntent(R.id.tab_lists, tap(c, TAB, "lists"));
        PendingIntent edit = edit(c);
        v.setOnClickPendingIntent(R.id.edit, edit);
        v.setOnClickPendingIntent(R.id.empty, edit);

        v.setViewVisibility(R.id.queue, queue ? View.VISIBLE : View.GONE);
        v.setViewVisibility(R.id.lists, !queue && !items.isEmpty() ? View.VISIBLE : View.GONE);
        v.setViewVisibility(R.id.empty, !queue && items.isEmpty() ? View.VISIBLE : View.GONE);

        RemoteViews.RemoteCollectionItems.Builder rows = new RemoteViews.RemoteCollectionItems.Builder().setHasStableIds(true).setViewTypeCount(1);
        for (MediaSession.QueueItem q : next.subList(0, Math.min(30, next.size()))) {
            RemoteViews row = new RemoteViews(c.getPackageName(), R.layout.widget_queue_row);
            CharSequence title = q.getDescription().getTitle(), artist = q.getDescription().getSubtitle();
            row.setTextViewText(R.id.title, title == null ? "" : title);
            row.setTextViewText(R.id.artist, artist == null ? "" : artist);
            row.setOnClickFillInIntent(R.id.row, new Intent().putExtra(ID, q.getQueueId()));
            rows.addItem(q.getQueueId(), row);
        }
        v.setRemoteAdapter(R.id.queue, rows.build());
        v.setPendingIntentTemplate(R.id.queue, PendingIntent.getBroadcast(c, 1, new Intent(c, SpotifyWidget.class).setAction(QUEUE),
                PendingIntent.FLAG_MUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));

        RemoteViews.RemoteCollectionItems.Builder tiles = new RemoteViews.RemoteCollectionItems.Builder().setHasStableIds(true).setViewTypeCount(1);
        for (Spotify.Item item : items.subList(0, Math.min(24, items.size()))) {
            RemoteViews tile = new RemoteViews(c.getPackageName(), R.layout.widget_tile);
            Bitmap cover = Spotify.cover(c, item.path);
            if (cover != null) tile.setImageViewBitmap(R.id.cover, rounded(cover, 0.09f));
            else tile.setImageViewResource(R.id.cover, R.drawable.widget_no_cover);
            tile.setTextViewText(R.id.title, item.title.isEmpty() ? c.getString(R.string.playlist) : item.title);
            tile.setOnClickFillInIntent(R.id.row, new Intent().putExtra(PlayActivity.PATH, item.path));
            tiles.addItem(item.path.hashCode(), tile);
        }
        v.setRemoteAdapter(R.id.lists, tiles.build());
        v.setPendingIntentTemplate(R.id.lists, PendingIntent.getActivity(c, 2, new Intent(c, PlayActivity.class),
                PendingIntent.FLAG_MUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
    }
}
