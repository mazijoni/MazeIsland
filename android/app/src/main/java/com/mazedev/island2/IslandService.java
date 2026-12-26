package com.mazedev.island2;

import android.accessibilityservice.AccessibilityService;
import android.app.KeyguardManager;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.Region;
import android.net.Uri;
import android.os.Build;
import android.view.AttachedSurfaceControl;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.WindowManager;
import android.view.WindowManager.LayoutParams;
import android.view.accessibility.AccessibilityEvent;
import android.widget.Toast;

/** Owns the island's window. Accessibility is the only kind of overlay Android lets sit above the status bar. */
public final class IslandService extends AccessibilityService implements IslandView.Host {
    IslandView view;
    private Phone phone;
    private WindowManager windows;
    private LayoutParams params;
    private final Region region = new Region();
    private float density;

    @Override
    protected void onServiceConnected() {
        remove();
        density = getResources().getDisplayMetrics().density;
        windows = getSystemService(WindowManager.class);
        view = new IslandView(this, this);
        params = new LayoutParams(LayoutParams.MATCH_PARENT, 1, LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_NOT_TOUCH_MODAL | LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | LayoutParams.FLAG_LAYOUT_NO_LIMITS | LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH
                        | LayoutParams.FLAG_HARDWARE_ACCELERATED,
                PixelFormat.TRANSLUCENT);
        params.gravity = Gravity.TOP | Gravity.LEFT;
        params.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        params.setFitInsetsTypes(0);
        params.setTitle("Maze Island");
        params.windowAnimations = 0;
        // The island is at the top already; the keyboard never needs to push it around.
        params.softInputMode = LayoutParams.SOFT_INPUT_ADJUST_NOTHING;
        // Android keeps the touch area only once the window really has its size, which on a busy phone can take a while.
        view.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
            if (r - l != or - ol || b - t != ob - ot) {
                Hub.MAIN.removeCallbacks(sendRegion);
                Hub.MAIN.postDelayed(sendRegion, 50);
                Hub.MAIN.postDelayed(sendRegion, 1000);
            }
        });
        windows.addView(view, params);

        Hub.island = this;
        sendScreen();
        Fit.first(this, windows);
        Prefs.sendAll(this);
        phone = new Phone(this);
        phone.start();
        Apps.send(this);
        Notes.get(this).send();
        if (Hub.notify != null) Hub.notify.sendAll();
    }

    private void sendScreen() {
        Rect bounds = windows.getMaximumWindowMetrics().getBounds();
        view.event(Native.SCREEN, "", bounds.width() / density);
        view.event(Native.STATE, "", Native.LANDSCAPE, bounds.width() > bounds.height() && Math.min(bounds.width(), bounds.height()) < 600 * density ? 1 : 0);
        boolean locked = getSystemService(KeyguardManager.class).isKeyguardLocked();
        view.event(Native.STATE, "", Native.LOCKED, locked ? 1 : 0);
    }

    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        if (view == null) return;
        if (config.densityDpi != Math.round(density * 160)) onServiceConnected();
        else sendScreen();
    }

    @Override
    public boolean onUnbind(Intent intent) {
        remove();
        return false;
    }

    @Override
    public void onDestroy() {
        remove();
        super.onDestroy();
    }

    private void remove() {
        if (view == null) return;
        phone.stop();
        view.release();
        windows.removeViewImmediate(view);
        view = null;
        if (Hub.island == this) Hub.island = null;
    }

    // The service only exists for its window and global actions; it never looks at other apps.
    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {}

    @Override
    public void onInterrupt() {}

    // ---- window ----

    /**
     * The window spans the screen's width, so growing it never moves what's drawn, and only its height changes. Touches
     * beside the island fall through to the app below. Android 11 and 12 can't do that, so there the window is as narrow
     * as the pill until it opens.
     */
    @Override
    public void place(float height, float left, float top, float right, float bottom, boolean typing) {
        boolean changed = false;
        int h = Math.round(height * density);
        if (params.height != h) {
            params.height = h;
            changed = true;
        }
        boolean hidden = right <= left || bottom <= top;
        int flags = params.flags & ~(LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_NOT_TOUCHABLE);
        if (!typing) flags |= LayoutParams.FLAG_NOT_FOCUSABLE;
        if (hidden) flags |= LayoutParams.FLAG_NOT_TOUCHABLE;
        if (params.flags != flags) {
            params.flags = flags;
            changed = true;
        }
        if (Build.VERSION.SDK_INT < 33) {
            boolean small = height < 200;
            int x = small ? Math.round(left * density) : 0;
            int w = small ? Math.max(1, Math.round((right - left) * density)) : LayoutParams.MATCH_PARENT;
            if (params.x != x || params.width != w) {
                params.x = x;
                params.width = w;
                view.originX = x / density;
                view.invalidate();
                changed = true;
            }
        }
        if (changed) windows.updateViewLayout(view, params);
        if (Build.VERSION.SDK_INT >= 33 && !hidden) {
            int l = (int) (left * density), t = (int) (top * density), r = (int) (right * density), b = (int) (bottom * density);
            Rect old = region.getBounds();
            if (old.left != l || old.top != t || old.right != r || old.bottom != b) {
                region.set(l, t, r, b);
                sendRegion.run();
            }
            if (changed) {
                // Android clips the area to the window it knew at that moment, so repeat it once the new size is in place.
                Hub.MAIN.removeCallbacks(sendRegion);
                Hub.MAIN.postDelayed(sendRegion, 300);
            }
        }
    }

    private final Runnable sendRegion = () -> {
        if (view == null || Build.VERSION.SDK_INT < 33) return;
        AttachedSurfaceControl surface = view.getRootSurfaceControl();
        if (surface != null) surface.setTouchableRegion(region);
    };

    // ---- actions ----

    @Override
    public void act(int code, int key, float value) {
        switch (code) {
            case Native.DO_HAPTIC:
                view.performHapticFeedback(key == 0 ? HapticFeedbackConstants.CLOCK_TICK : HapticFeedbackConstants.CONTEXT_CLICK);
                break;
            case Native.DO_GESTURE:
                gesture(key);
                break;
            case Native.DO_SETTINGS:
                startActivity(new Intent(this, SettingsActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                break;
            case Native.DO_SAVER:
                Apps.start(this, new Intent(android.provider.Settings.ACTION_BATTERY_SAVER_SETTINGS));
                break;
            case Native.DO_APP:
                Apps.open(this, key);
                break;
            case Native.DO_NOTE_SEND:
                String text = view.typed().trim();
                if (Hub.notify != null && !text.isEmpty()) Hub.notify.reply(key, text);
                break;
            case Native.DO_PAD_GO:
                Notes.get(this).go(key);
                break;
            case Native.DO_PAD_NEW:
                Notes.get(this).add();
                break;
            case Native.DO_PAD_DELETE: {
                Notes notes = Notes.get(this);
                if (key < notes.pages.size()) notes.remove(notes.pages.get(key));
                break;
            }
            case Native.DO_PAD_FULL:
                Apps.start(this, new Intent(this, NotesActivity.class).putExtra(NotesActivity.SITES, key == 1));
                break;
            case Native.DO_SITE_OPEN: {
                Notes notes = Notes.get(this);
                if (key < notes.sites.size()) Apps.start(this, new Intent(Intent.ACTION_VIEW, Uri.parse(notes.sites.get(key).url)));
                break;
            }
            case Native.DO_SITE_ADD: {
                String typed = view.typed();
                String url = Site.address(typed);
                if (url != null) Notes.get(this).save(url, null);
                else if (!typed.trim().isEmpty()) Toast.makeText(this, R.string.site_wrong, Toast.LENGTH_SHORT).show();
                break;
            }
            default:
                if (code >= Native.DO_BRIGHTNESS && code <= Native.DO_ROTATE) phone.set(code, value);
                else if (key < 0) Demo.act(code, key);
                else if (Hub.notify != null) Hub.notify.act(code, key, value);
        }
    }

    private void gesture(int which) {
        if (which == 2) {
            performGlobalAction(GLOBAL_ACTION_TAKE_SCREENSHOT);
        } else if (which == 3) {
            performGlobalAction(GLOBAL_ACTION_LOCK_SCREEN);
        } else if (which == 4) {
            Apps.start(this, new Intent(android.provider.MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA));
        }
    }
}
