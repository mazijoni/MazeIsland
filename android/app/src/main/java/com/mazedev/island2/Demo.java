package com.mazedev.island2;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Shader;

/** Pretend content for the "Try it" buttons. Demo things have negative keys, so they never reach a real app. */
final class Demo {
    private static final int SONG = -1, TIMER = -2, NOTE = -3;
    private static final Runnable END = Demo::clear;

    static void song(Context c) {
        Bitmap cover = Bitmap.createBitmap(192, 192, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(cover);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setShader(new LinearGradient(0, 0, 192, 192, 0xFFC772FE, 0xFF2B1A6B, Shader.TileMode.CLAMP));
        canvas.drawPaint(p);
        p.setShader(null);
        p.setColor(0xFFFFE2B0);
        canvas.drawCircle(98, 104, 42, p);
        Hub.WORK.execute(() -> {
            MediaWatcher.Art art = MediaWatcher.Art.from(cover, 192);
            Hub.MAIN.post(() -> {
                // Pictures 11 and 12: free, since real keys start at 101.
                Hub.picture(11, art.cover);
                Hub.picture(12, art.backdrop);
                Hub.event(Native.MEDIA, c.getString(R.string.demo_song) + Native.SEP + "Maze Development",
                        SONG, 0, 11, 12, art.accent, 1, 42_000, 1, 200_000, 1);
                later();
            });
        });
    }

    static void timer(Context c) {
        Hub.event(Native.ACTIVITY, c.getString(R.string.demo_timer) + Native.SEP + Native.SEP + c.getString(R.string.stop),
                TIMER, Native.TIMER, 0, 0, 30_000, 1, -1);
        later();
    }

    static void message(Context c) {
        Hub.event(Native.NOTE, "Sam" + Native.SEP + c.getString(R.string.demo_message), NOTE, 0, 0xFFC772FEL, 1, 1);
    }

    static void act(int code, int key) {
        if (code == Native.DO_ACTIVITY_ACTION) Hub.event(Native.ACTIVITY_GONE, "", key);
    }

    private static void later() {
        Hub.MAIN.removeCallbacks(END);
        Hub.MAIN.postDelayed(END, 30_000);
    }

    static void clear() {
        Hub.event(Native.MEDIA_GONE, "", SONG);
        Hub.event(Native.ACTIVITY_GONE, "", TIMER);
        Hub.event(Native.NOTE_GONE, "", NOTE);
    }

    private Demo() {}
}
