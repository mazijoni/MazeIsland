package com.mazedev.island2;

import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.Region;
import android.os.Build;
import android.view.AttachedSurfaceControl;
import android.view.Gravity;
import android.view.WindowManager;
import android.view.WindowManager.LayoutParams;

/**
 * A window above everything, for the island or the side bar, exactly as large as the engine asks. Touches beside what's
 * drawn fall through to the app below. Android 11 and 12 can't do that, so there the island's window is only as wide as
 * the small island until it opens.
 */
final class Overlay implements IslandView.Host {
    final IslandView view;
    private final IslandService service;
    private final WindowManager windows;
    private final LayoutParams params;
    private final boolean bar;
    private final float density;
    private Region region = new Region();

    Overlay(IslandService service, WindowManager windows, Plates plates, boolean bar) {
        this.service = service;
        this.windows = windows;
        this.bar = bar;
        density = service.getResources().getDisplayMetrics().density;
        view = new IslandView(service, this, plates, bar);
        params = new LayoutParams(1, 1, LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_NOT_TOUCH_MODAL | LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | LayoutParams.FLAG_LAYOUT_NO_LIMITS | LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH
                        | LayoutParams.FLAG_HARDWARE_ACCELERATED,
                PixelFormat.TRANSLUCENT);
        params.gravity = Gravity.TOP | Gravity.LEFT;
        params.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        params.setFitInsetsTypes(0);
        params.setTitle(bar ? "Maze Bar" : "Maze Island");
        params.windowAnimations = 0;
        // Whatever is being typed in is at the top already; the keyboard never needs to push it around.
        params.softInputMode = LayoutParams.SOFT_INPUT_ADJUST_NOTHING;
        // Android keeps the touch area only once the window really has its size, which on a busy phone can take a while.
        view.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
            if (r - l != or - ol || b - t != ob - ot) sendRegionSoon(50);
        });
        windows.addView(view, params);
    }

    void remove() {
        Hub.MAIN.removeCallbacks(sendRegion);
        view.release();
        windows.removeViewImmediate(view);
    }

    @Override
    public void place(float left, float top, float right, float bottom, Rect box, Region touch, boolean typing) {
        boolean hidden = box.isEmpty();
        int x = Math.round(left * density), y = Math.round(top * density);
        int w = Math.round(right * density) - x, h = Math.round(bottom * density) - y;
        if (Build.VERSION.SDK_INT < 33 && !bar && bottom < 100) {
            x = box.left;
            w = Math.max(1, box.width());
        }
        int flags = params.flags & ~(LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_NOT_TOUCHABLE);
        if (!typing) flags |= LayoutParams.FLAG_NOT_FOCUSABLE;
        if (hidden) flags |= LayoutParams.FLAG_NOT_TOUCHABLE;
        boolean changed = params.x != x || params.y != y || params.width != w || params.height != h || params.flags != flags;
        if (changed) {
            params.x = x;
            params.y = y;
            params.width = w;
            params.height = h;
            params.flags = flags;
            view.originX = x / density;
            view.originY = y / density;
            view.invalidate();
            windows.updateViewLayout(view, params);
        }
        if (Build.VERSION.SDK_INT < 33 || hidden) return;
        touch.translate(-x, -y);
        if (!touch.equals(region)) {
            region = new Region(touch);
            sendRegion.run();
        }
        // Android clips the area to the window it knew at that moment, so repeat it once the new size is in place.
        if (changed) sendRegionSoon(300);
    }

    private void sendRegionSoon(long ms) {
        Hub.MAIN.removeCallbacks(sendRegion);
        Hub.MAIN.postDelayed(sendRegion, ms);
        Hub.MAIN.postDelayed(sendRegion, 1000);
    }

    private final Runnable sendRegion = new Runnable() {
        @Override
        public void run() {
            if (Build.VERSION.SDK_INT < 33) return;
            AttachedSurfaceControl surface = view.getRootSurfaceControl();
            if (surface != null) surface.setTouchableRegion(region);
        }
    };

    @Override
    public void act(int code, int key, float value) {
        service.act(view, code, key, value);
    }
}
