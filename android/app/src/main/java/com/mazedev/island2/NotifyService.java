package com.mazedev.island2;

import android.app.ActivityOptions;
import android.app.KeyguardManager;
import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.RemoteInput;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Bitmap;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.Icon;
import android.os.BatteryManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Parcelable;
import android.os.SystemClock;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Chronometer;
import android.widget.FrameLayout;
import android.widget.RemoteViews;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Turns notifications into live activities (timers, calls, navigation, downloads) and messages. Also hosts the media watcher. */
public final class NotifyService extends NotificationListenerService {
    /** What's on the island for one notification. */
    private static final class Entry {
        int key;
        boolean activity;
        String name;
        PendingIntent open;
        final List<String> labels = new ArrayList<>();
        final List<PendingIntent> buttons = new ArrayList<>();
        Notification.Action reply;
    }

    private static final int NONE = -1;

    private final Map<String, Entry> entries = new HashMap<>();
    private MediaWatcher media;

    @Override
    public void onListenerConnected() {
        Hub.notify = this;
        if (media == null) media = new MediaWatcher(this);
        media.start(new ComponentName(this, NotifyService.class));
        if (!listening) registerReceiver(screenOn, new IntentFilter(Intent.ACTION_SCREEN_ON));
        listening = true;
        SpotifyWidget.push(this, true);
        scan();
    }

    /** The widget's bar rests while the screen is off. */
    private final BroadcastReceiver screenOn = new BroadcastReceiver() {
        @Override
        public void onReceive(Context c, Intent i) {
            SpotifyWidget.move(NotifyService.this);
        }
    };
    private boolean listening;

    @Override
    public void onDestroy() {
        if (listening) unregisterReceiver(screenOn);
        listening = false;
        super.onDestroy();
    }

    @Override
    public void onListenerDisconnected() {
        if (media != null) media.stop();
        media = null;
        for (String name : new ArrayList<>(entries.keySet())) remove(name);
        if (Hub.notify == this) Hub.notify = null;
    }

    private static long asked;

    /** Android doesn't always connect this again by itself, like after an update. Without it there's no music, timers or calls. */
    static void reconnect(Context c) {
        ComponentName me = new ComponentName(c, NotifyService.class);
        long now = SystemClock.elapsedRealtime();
        if (Hub.notify != null || asked != 0 && now - asked < 5000) return;
        if (!c.getSystemService(NotificationManager.class).isNotificationListenerAccessGranted(me)) return;
        asked = now;
        requestRebind(me);
    }

    MediaWatcher media() {
        return media;
    }

    void sendAll() {
        if (media != null) media.sendAll();
        entries.clear();
        scan();
    }

    /** Picks up what's already running. Old messages stay where they are. */
    private void scan() {
        StatusBarNotification[] all;
        try {
            all = getActiveNotifications();
        } catch (RuntimeException e) {
            return; // Android took the permission away in the meantime.
        }
        if (all == null) return;
        for (StatusBarNotification s : all) {
            int kind = kind(s);
            if (kind != NONE) activity(s, kind);
        }
    }

    @Override
    public void onNotificationPosted(StatusBarNotification s, RankingMap ranking) {
        int kind = kind(s);
        if (kind != NONE && activity(s, kind)) return;
        Entry old = entries.get(s.getKey());
        if (old != null && old.activity) remove(s.getKey());
        if (kind == NONE) message(s, ranking);
    }

    @Override
    public void onNotificationRemoved(StatusBarNotification s) {
        remove(s.getKey());
    }

    private void remove(String name) {
        Entry e = entries.remove(name);
        if (e == null) return;
        Hub.event(e.activity ? Native.ACTIVITY_GONE : Native.NOTE_GONE, "", e.key);
        Hub.picture(e.key * 4 + 3, null);
        Hub.forget(name);
    }

    private Entry entry(StatusBarNotification s, boolean activity) {
        Entry e = new Entry();
        e.name = s.getKey();
        e.key = Hub.key(e.name);
        e.activity = activity;
        e.open = s.getNotification().contentIntent;
        entries.put(e.name, e);
        return e;
    }

    // ---- live activities ----

    private static boolean isClock(StatusBarNotification s) {
        String p = s.getPackageName();
        return p.contains("deskclock") || p.contains("clockpackage");
    }

    private int kind(StatusBarNotification s) {
        Notification n = s.getNotification();
        Bundle x = n.extras;
        if (s.getPackageName().equals(getPackageName()) || x.containsKey(Notification.EXTRA_MEDIA_SESSION)
                || (n.flags & Notification.FLAG_GROUP_SUMMARY) != 0) {
            return NONE;
        }
        int call = x.getInt("android.callType", 0); // CallStyle: 1 incoming, 2 ongoing, 3 screening
        if (call == 1 || call == 3) return Native.RINGING;
        if (call == 2) return Native.CALL;
        if (Notification.CATEGORY_CALL.equals(n.category) && s.isOngoing()) {
            return n.fullScreenIntent != null && !x.getBoolean(Notification.EXTRA_SHOW_CHRONOMETER) ? Native.RINGING : Native.CALL;
        }
        if (Notification.CATEGORY_NAVIGATION.equals(n.category) && s.isOngoing()) return Native.NAVIGATION;
        if (x.getBoolean(Notification.EXTRA_SHOW_CHRONOMETER) && s.isOngoing()) {
            return x.getBoolean(Notification.EXTRA_CHRONOMETER_COUNT_DOWN) ? Native.TIMER : Native.STOPWATCH;
        }
        if (isClock(s) && s.isOngoing() && (n.bigContentView != null || n.contentView != null)) return Native.TIMER;
        if (s.isOngoing() && x.getInt(Notification.EXTRA_PROGRESS_MAX) > 0 && !x.getBoolean(Notification.EXTRA_PROGRESS_INDETERMINATE)) {
            return Native.PROGRESS;
        }
        return NONE;
    }

    /** False when it turns out there's nothing to count. */
    private boolean activity(StatusBarNotification s, int kind) {
        Notification n = s.getNotification();
        Bundle x = n.extras;
        String title = string(x, Notification.EXTRA_TITLE), text = string(x, Notification.EXTRA_TEXT);
        double time = -1;
        if (x.getBoolean(Notification.EXTRA_SHOW_CHRONOMETER)) {
            long wall = System.currentTimeMillis();
            time = Math.max(0, kind == Native.TIMER ? n.when - wall : wall - n.when);
        } else if (isClock(s)) {
            // Clock apps draw their own notification, so the time has to be read from its layout.
            Chronometer c = chronometer(n);
            if (c == null) return false;
            long now = SystemClock.elapsedRealtime();
            kind = c.isCountDown() ? Native.TIMER : Native.STOPWATCH;
            time = Math.max(0, c.isCountDown() ? c.getBase() - now : now - c.getBase());
            if (title.isEmpty()) title = Apps.label(this, s.getPackageName());
        }
        double progress = -1;
        int max = x.getInt(Notification.EXTRA_PROGRESS_MAX);
        if (max > 0 && !x.getBoolean(Notification.EXTRA_PROGRESS_INDETERMINATE)) {
            progress = Math.min(1, Math.max(0, x.getInt(Notification.EXTRA_PROGRESS) / (double) max));
        }
        Entry old = entries.get(s.getKey());
        Entry e = entry(s, true);
        if (kind == Native.RINGING || kind == Native.CALL) {
            callButton(e, x, "android.declineIntent", R.string.decline);
            callButton(e, x, "android.hangUpIntent", R.string.hang_up);
            callButton(e, x, "android.answerIntent", R.string.answer);
        }
        if (e.buttons.isEmpty()) addButtons(e, n, 3);
        if (old == null || !old.activity) Hub.picture(e.key * 4 + 3, picture(s));
        StringBuilder words = new StringBuilder(title).append(Native.SEP).append(text);
        for (String l : e.labels) words.append(Native.SEP).append(l);
        Hub.event(Native.ACTIVITY, words.toString(), e.key, kind, e.key * 4 + 3, color(n), time, 1, progress);
        return true;
    }

    private void callButton(Entry e, Bundle x, String name, int label) {
        Parcelable p = x.getParcelable(name);
        if (!(p instanceof PendingIntent)) return;
        e.labels.add(getString(label));
        e.buttons.add((PendingIntent) p);
    }

    private void addButtons(Entry e, Notification n, int max) {
        if (n.actions == null) return;
        for (Notification.Action a : n.actions) {
            if (e.reply == null && replyInput(a) != null) {
                e.reply = a;
            } else if (e.buttons.size() < max && a.actionIntent != null && a.title != null && a.title.length() > 0 && replyInput(a) == null) {
                e.labels.add(a.title.toString());
                e.buttons.add(a.actionIntent);
            }
        }
    }

    private Chronometer chronometer(Notification n) {
        for (RemoteViews r : new RemoteViews[]{n.bigContentView, n.contentView}) {
            if (r == null) continue;
            try {
                Chronometer c = find(r.apply(this, new FrameLayout(this)));
                if (c != null) return c;
            } catch (RuntimeException e) {
                // The layout uses something this phone can't show from outside the app.
            }
        }
        return null;
    }

    private static Chronometer find(View v) {
        if (v.getVisibility() != View.VISIBLE) return null;
        if (v instanceof Chronometer) return (Chronometer) v;
        if (v instanceof ViewGroup) {
            for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) {
                Chronometer c = find(((ViewGroup) v).getChildAt(i));
                if (c != null) return c;
            }
        }
        return null;
    }

    // ---- messages ----

    private void message(StatusBarNotification s, RankingMap rankings) {
        boolean light = enabled("edge_light");
        if (!light && !enabled("notes")) return;
        Notification n = s.getNotification();
        if (s.getPackageName().equals(getPackageName()) || s.isOngoing() || n.extras.containsKey(Notification.EXTRA_MEDIA_SESSION)
                || (n.flags & Notification.FLAG_GROUP_SUMMARY) != 0
                || ((n.flags & Notification.FLAG_ONLY_ALERT_ONCE) != 0 && entries.containsKey(s.getKey()))) {
            return;
        }
        // Android's own battery warnings: the island has a nicer one, and the two would cover each other.
        String from = s.getPackageName();
        if ((from.equals("com.android.systemui") || from.equals("com.google.android.flipendo")) && enabled("low_battery")
                && batteryLevel() <= 20) {
            return;
        }
        // Only what Android would pop up itself, and never through Do Not Disturb.
        Ranking r = new Ranking();
        if (!rankings.getRanking(s.getKey(), r) || r.getImportance() < NotificationManager.IMPORTANCE_HIGH || !r.matchesInterruptionFilter()) {
            return;
        }
        String title = string(n.extras, Notification.EXTRA_TITLE), text = lastMessage(n.extras);
        if (title.isEmpty() && text.isEmpty()) return;
        if (light && Hub.island != null) Hub.island.light((int) color(n));
        if (!enabled("notes")) return;
        Entry e = entry(s, false);
        boolean hide = false;
        if (getSystemService(KeyguardManager.class).isKeyguardLocked()) {
            int v = Build.VERSION.SDK_INT >= 31 ? r.getLockscreenVisibilityOverride() : Ranking.VISIBILITY_NO_OVERRIDE;
            if (v == Ranking.VISIBILITY_NO_OVERRIDE) v = n.visibility;
            if (v == Notification.VISIBILITY_SECRET) return;
            hide = v != Notification.VISIBILITY_PUBLIC;
        }
        if (hide) {
            title = Apps.label(this, s.getPackageName());
            text = getString(R.string.hidden_message);
        } else {
            addButtons(e, n, 2);
        }
        Hub.picture(e.key * 4 + 3, hide ? Apps.icon(this, s.getPackageName(), iconSize()) : picture(s));
        StringBuilder words = new StringBuilder(title).append(Native.SEP).append(text);
        for (String l : e.labels) words.append(Native.SEP).append(l);
        Hub.event(Native.NOTE, words.toString(), e.key, e.key * 4 + 3, color(n), e.reply != null ? 1 : 0);
    }

    private int batteryLevel() {
        Intent i = registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        return i == null ? 100 : i.getIntExtra(BatteryManager.EXTRA_LEVEL, 100);
    }

    private boolean enabled(String key) {
        return Prefs.get(this, key) != 0;
    }

    private static String lastMessage(Bundle x) {
        Parcelable[] all = x.getParcelableArray(Notification.EXTRA_MESSAGES);
        if (all != null && all.length > 0 && all[all.length - 1] instanceof Bundle) {
            CharSequence t = ((Bundle) all[all.length - 1]).getCharSequence("text");
            if (t != null && t.length() > 0) return t.toString();
        }
        String big = string(x, Notification.EXTRA_BIG_TEXT);
        return big.isEmpty() ? string(x, Notification.EXTRA_TEXT) : big;
    }

    // ---- shared ----

    private static String string(Bundle x, String key) {
        CharSequence c = x.getCharSequence(key);
        // The separator can't appear in real text, but a hostile app could try.
        return c == null ? "" : c.toString().replace(Native.SEP, " ").trim();
    }

    private static long color(Notification n) {
        return n.color == Notification.COLOR_DEFAULT ? 0xFFFFFFFFL : n.color & 0xFFFFFFFFL;
    }

    private int iconSize() {
        return Math.round(48 * getResources().getDisplayMetrics().density);
    }

    /** The sender's photo when there is one, otherwise the app's icon. */
    private Bitmap picture(StatusBarNotification s) {
        Icon large = s.getNotification().getLargeIcon();
        if (large != null) {
            try {
                Drawable d = large.loadDrawable(this);
                if (d != null) return Apps.draw(d, iconSize());
            } catch (RuntimeException e) {
                // Broken picture: use the app's icon.
            }
        }
        return Apps.icon(this, s.getPackageName(), iconSize());
    }

    private static RemoteInput replyInput(Notification.Action a) {
        if (a.getRemoteInputs() == null) return null;
        for (RemoteInput i : a.getRemoteInputs()) if (i.getAllowFreeFormInput()) return i;
        return null;
    }

    // ---- actions ----

    private Entry find(int key) {
        for (Entry e : entries.values()) if (e.key == key) return e;
        return null;
    }

    void act(int code, int key, float value) {
        if (code <= Native.DO_MEDIA_OPEN || code == Native.DO_MEDIA_LIKE) {
            if (media != null) media.act(code, key, value);
            return;
        }
        Entry e = find(key);
        if (e == null) return;
        switch (code) {
            case Native.DO_ACTIVITY_OPEN:
            case Native.DO_NOTE_OPEN:
                send(this, e.open, null);
                break;
            case Native.DO_ACTIVITY_ACTION:
            case Native.DO_NOTE_ACTION:
                if ((int) value < e.buttons.size()) send(this, e.buttons.get((int) value), null);
                break;
            case Native.DO_NOTE_DISMISS:
                cancelNotification(e.name);
                break;
        }
    }

    void reply(int key, String text) {
        Entry e = find(key);
        if (e == null || e.reply == null) return;
        RemoteInput input = replyInput(e.reply);
        Bundle results = new Bundle();
        results.putCharSequence(input.getResultKey(), text);
        Intent fill = new Intent();
        RemoteInput.addResultsToIntent(e.reply.getRemoteInputs(), fill, results);
        send(this, e.reply.actionIntent, fill);
    }

    static boolean send(Context c, PendingIntent p, Intent fill) {
        if (p == null) return false;
        try {
            Bundle options = null;
            if (Build.VERSION.SDK_INT >= 34) {
                options = ActivityOptions.makeBasic()
                        .setPendingIntentBackgroundActivityStartMode(ActivityOptions.MODE_BACKGROUND_ACTIVITY_START_ALLOWED)
                        .toBundle();
            }
            p.send(c, 0, fill, null, null, null, options);
            return true;
        } catch (PendingIntent.CanceledException e) {
            return false;
        }
    }
}
