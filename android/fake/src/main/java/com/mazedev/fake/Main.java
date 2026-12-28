package com.mazedev.fake;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Person;
import android.app.RemoteInput;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Shader;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Bundle;
import android.util.Log;

/** {@code adb shell am start -n com.mazedev.fake/.Main --es do song|pause|end|timer|message|call|clear} */
public final class Main extends Activity {
    private static MediaSession session;
    private static boolean liked;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        run(this, String.valueOf(getIntent().getStringExtra("do")));
        finish();
    }

    static void run(Context c, String what) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel("loud", "Loud", NotificationManager.IMPORTANCE_HIGH));
        switch (what) {
            case "song": play(c.getApplicationContext(), true); break;
            case "known":
                play(c.getApplicationContext(), true);
                length = 200_000;
                song("Blinding Lights", "The Weeknd");
                length = 214_000;
                break;
            case "pause": play(c.getApplicationContext(), false); break;
            case "end":
                if (session != null) session.release();
                session = null;
                break;
            case "timer":
                nm.notify(1, new Notification.Builder(c, "loud").setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
                        .setContentTitle("Pasta").setContentText("Timer").setOngoing(true).setUsesChronometer(true)
                        .setChronometerCountDown(true).setShowWhen(true).setWhen(System.currentTimeMillis() + 272_000)
                        .addAction(new Notification.Action.Builder(null, "Pause", tell(c, "timer paused", 1)).build()).build());
                break;
            case "message": {
                Person sam = new Person.Builder().setName("Sam").build();
                nm.notify(2, new Notification.Builder(c, "loud").setSmallIcon(android.R.drawable.sym_action_chat)
                        .setStyle(new Notification.MessagingStyle(new Person.Builder().setName("Me").build())
                                .addMessage("Are you on tonight? We finally got the airship to fly \uD83D\uDE05", System.currentTimeMillis(), sam))
                        .addAction(new Notification.Action.Builder(null, "Reply", PendingIntent.getBroadcast(c, 2,
                                new Intent(c, Fake.class).putExtra("say", "reply"), PendingIntent.FLAG_MUTABLE | PendingIntent.FLAG_UPDATE_CURRENT))
                                .addRemoteInput(new RemoteInput.Builder("text").setLabel("Reply").build()).build()).build());
                break;
            }
            case "call": {
                Person alex = new Person.Builder().setName("Alex Hansen").build();
                nm.notify(3, new Notification.Builder(c, "loud").setSmallIcon(android.R.drawable.sym_action_call)
                        .setContentText("Mobile").setOngoing(true).setFullScreenIntent(tell(c, "full screen", 5), true)
                        .setStyle(Notification.CallStyle.forIncomingCall(alex, tell(c, "declined", 3), tell(c, "answered", 4))).build());
                break;
            }
            case "clear": nm.cancelAll(); break;
        }
    }

    static PendingIntent tell(Context c, String say, int id) {
        return PendingIntent.getBroadcast(c, id, new Intent(c, Fake.class).putExtra("say", say), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private static void play(Context c, boolean playing) {
        if (session == null) {
            session = new MediaSession(c, "fake");
            session.setCallback(new MediaSession.Callback() {
                @Override public void onPlay() { Log.i("FakeApps", "play"); state(true); }
                @Override public void onPause() { Log.i("FakeApps", "pause"); state(false); }
                @Override public void onSkipToNext() { Log.i("FakeApps", "next"); }
                @Override public void onSkipToPrevious() { Log.i("FakeApps", "previous"); }
                @Override public void onSeekTo(long to) { Log.i("FakeApps", "seek " + to / 1000); }
                @Override public void onCustomAction(String action, Bundle extras) {
                    Log.i("FakeApps", "custom " + action);
                    if (action.contains("COLLECTION")) liked = !liked;
                    state(true);
                }
                @Override public void onSkipToQueueItem(long id) { Log.i("FakeApps", "queue " + id); }
                @Override public void onPlayFromUri(android.net.Uri uri, Bundle extras) {
                    Log.i("FakeApps", "uri " + uri);
                    song("Opening Song", "From the playlist");
                    state(true);
                }
            });
        }
        Bitmap cover = Bitmap.createBitmap(640, 640, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(cover);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setShader(new LinearGradient(0, 0, 640, 640, 0xFFFF9C5B, 0xFF6B1A5E, Shader.TileMode.CLAMP));
        canvas.drawPaint(p);
        p.setShader(null);
        p.setColor(0xFFFFE2B0);
        canvas.drawCircle(320, 350, 140, p);
        art = cover;
        song("Night Drive", "Neon Harbor");
        java.util.List<MediaSession.QueueItem> queue = new java.util.ArrayList<>();
        String[] names = {"Before This", "Night Drive", "Glass Coast", "Slow Signal", "Paper Moons", "Left Turn Only", "Harbor Lights", "Static"};
        for (int i = 0; i < names.length; i++) {
            queue.add(new MediaSession.QueueItem(new android.media.MediaDescription.Builder().setTitle(names[i]).setSubtitle("Neon Harbor").build(), 70 + i));
        }
        session.setQueue(queue);
        state(playing);
        session.setActive(true);
    }

    private static Bitmap art;
    private static long length = 214_000;

    private static void song(String title, String artist) {
        session.setMetadata(new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, artist).putLong(MediaMetadata.METADATA_KEY_DURATION, length)
                .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, art).build());
    }

    private static void state(boolean playing) {
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS)
                .addCustomAction("TOGGLE_SHUFFLE", "Shuffle", android.R.drawable.ic_menu_rotate)
                .addCustomAction(liked ? "REMOVE_FROM_COLLECTION" : "ADD_TO_COLLECTION", "Like",
                        liked ? android.R.drawable.btn_star_big_on : android.R.drawable.btn_star_big_off)
                .setActiveQueueItemId(71)
                .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, 83_000, 1).build());
    }
}
