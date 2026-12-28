package com.mazedev.island2;

import android.app.Dialog;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Outline;
import android.graphics.PixelFormat;
import android.graphics.drawable.Drawable;
import android.os.Build;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.Window;
import android.view.WindowManager.LayoutParams;

/**
 * The blur in "acrylic". Android only lets an app blur what's behind a whole window, so every blob has an empty window
 * exactly behind it that does nothing but that. Everything you see and touch is drawn by {@link IslandView} on top.
 *
 * <p>The windows are made once, before the island's own, because the ones added later are in front. They have no surface
 * while they're hidden. Moving one along with its blob doesn't move the window, which is slow, but the view inside it:
 * the window is a little larger than the blob, and Android blurs exactly the area the view covers.
 */
final class Plates {
    private static final int COUNT = Build.VERSION.SDK_INT >= 31 ? 12 : 0;
    /** Room around a resting blob, in dp: it comes from above. */
    private static final float ABOVE = 40, AROUND = 14;
    /** Blur at full strength, in dp. */
    private static final float MOST = 40;

    /** Invisible, but tells Android how round the blurred area is. */
    private static final class Round extends Drawable {
        final float radius;

        Round(float radius) {
            this.radius = radius;
        }

        @Override
        public void getOutline(Outline o) {
            o.setRoundRect(0, 0, 10_000, 10_000, radius);
            o.setAlpha(0);
        }

        @Override
        public void draw(Canvas c) {}

        @Override
        public void setAlpha(int alpha) {}

        @Override
        public void setColorFilter(ColorFilter f) {}

        @Override
        public int getOpacity() {
            return PixelFormat.TRANSPARENT;
        }
    }

    private static final class Plate {
        Dialog dialog;
        Window window;
        View decor;
        int id = -1, blur = -1;
        float radius = -1;
        boolean used;
    }

    private final Plate[] plates = new Plate[COUNT];
    private final float density;

    Plates(Context c) {
        density = c.getResources().getDisplayMetrics().density;
        for (int i = 0; i < COUNT; i++) plates[i] = make(c, i);
    }

    private static Plate make(Context c, int i) {
        Plate p = new Plate();
        p.dialog = new Dialog(c, R.style.Plate);
        p.dialog.setCancelable(false);
        p.window = p.dialog.getWindow();
        p.window.setType(LayoutParams.TYPE_ACCESSIBILITY_OVERLAY);
        p.window.setWindowAnimations(0);
        p.window.setDecorFitsSystemWindows(false);
        p.window.clearFlags(LayoutParams.FLAG_DIM_BEHIND | LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);
        p.window.addFlags(LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_NOT_TOUCHABLE | LayoutParams.FLAG_LAYOUT_IN_SCREEN
                | LayoutParams.FLAG_LAYOUT_NO_LIMITS | LayoutParams.FLAG_HARDWARE_ACCELERATED);
        LayoutParams a = p.window.getAttributes();
        a.gravity = Gravity.TOP | Gravity.LEFT;
        a.width = a.height = 1;
        a.format = PixelFormat.TRANSLUCENT;
        a.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        a.setFitInsetsTypes(0);
        a.setTitle("Maze Plate " + i);
        p.window.setAttributes(a);
        p.dialog.setContentView(new View(c));
        p.decor = p.window.getDecorView();
        p.decor.setPivotX(0);
        p.decor.setPivotY(0);
        p.decor.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        try {
            p.dialog.show();
        } catch (RuntimeException e) {
            Log.w("MazeIsland", "no window for blur", e);
            return null;
        }
        p.decor.setVisibility(View.GONE);
        return p;
    }

    /** Ids from {@code low} to {@code high} belong to whoever calls this; the ones not put again are hidden. */
    void begin(int low, int high) {
        for (Plate p : plates) if (p != null && p.id >= low && p.id <= high) p.used = false;
    }

    void end(int low, int high) {
        for (Plate p : plates) {
            if (p == null || p.id < low || p.id > high || p.used) continue;
            p.id = -1;
            p.decor.setVisibility(View.GONE);
        }
    }

    /** Everything in dp: where the blob is now, and where it will come to rest. */
    void put(int id, float[] now, float[] rest, float radius, float strength) {
        if (COUNT == 0) return;
        Plate p = find(id);
        if (p == null) return;
        p.used = true;
        int l = Math.round((rest[0] - AROUND) * density), t = Math.round((rest[1] - ABOVE) * density);
        int w = Math.round((rest[2] + AROUND) * density) - l, h = Math.round((rest[3] + AROUND) * density) - t;
        LayoutParams a = p.window.getAttributes();
        if (a.x != l || a.y != t || a.width != w || a.height != h) {
            a.x = l;
            a.y = t;
            a.width = w;
            a.height = h;
            p.window.setAttributes(a);
        }
        if (p.radius != radius) {
            p.radius = radius;
            p.window.setBackgroundDrawable(new Round(radius * density));
        }
        int blur = Math.round(Math.min(1, Math.max(0, strength)) * MOST * density);
        if (p.blur != blur && Build.VERSION.SDK_INT >= 31) {
            p.blur = blur;
            p.window.setBackgroundBlurRadius(blur);
        }
        p.decor.setScaleX((now[2] - now[0]) * density / w);
        p.decor.setScaleY((now[3] - now[1]) * density / h);
        p.decor.setTranslationX(now[0] * density - l);
        p.decor.setTranslationY(now[1] * density - t);
        if (p.decor.getVisibility() != View.VISIBLE) p.decor.setVisibility(View.VISIBLE);
    }

    private Plate find(int id) {
        Plate free = null;
        for (Plate p : plates) {
            if (p == null) continue;
            if (p.id == id) return p;
            if (p.id < 0 && free == null) free = p;
        }
        if (free != null) free.id = id;
        return free;
    }

    void release() {
        for (Plate p : plates) if (p != null) p.dialog.dismiss();
    }
}
