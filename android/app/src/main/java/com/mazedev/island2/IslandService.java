package com.mazedev.island2;

import android.accessibilityservice.AccessibilityService;
import android.app.KeyguardManager;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Rect;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.view.HapticFeedbackConstants;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityEvent;
import android.widget.Toast;

import java.util.function.Consumer;

/** Owns the windows. Accessibility is the only kind of overlay Android lets sit above the status bar. */
public final class IslandService extends AccessibilityService {
    Facts facts;
    private Overlay island, bar;
    private Plates plates;
    private Extras extras;
    private Phone phone;
    private WindowManager windows;
    private float density;
    private Consumer<Boolean> blurWatcher;

    @Override
    protected void onServiceConnected() {
        remove();
        density = getResources().getDisplayMetrics().density;
        windows = getSystemService(WindowManager.class);
        // Order matters: whatever is added later is in front.
        plates = new Plates(this);
        bar = new Overlay(this, windows, plates, true);
        island = new Overlay(this, windows, plates, false);
        Hub.island = this;
        sendScreen();
        Fit.first(this, windows);
        Prefs.sendAll(this);
        if (Build.VERSION.SDK_INT >= 31) {
            // Off during Battery Saver, and on phones that can't do it.
            blurWatcher = on -> event(Native.STATE, "", Native.BLUR, on ? 1 : 0);
            windows.addCrossWindowBlurEnabledListener(blurWatcher);
        }
        phone = new Phone(this);
        phone.start();
        extras = new Extras(this, windows, phone::toggleTorch);
        facts = new Facts(this);
        facts.start();
        Apps.send(this);
        Notes.get(this).send();
        if (Hub.notify != null) Hub.notify.sendAll();
        else NotifyService.reconnect(this);
    }

    void event(int kind, String text, double... nums) {
        if (island == null) return;
        island.view.event(kind, text, nums);
        if (kind == Native.SCREEN || kind == Native.SETTING || kind == Native.STATE || kind == Native.APPS) bar.view.event(kind, text, nums);
    }

    void picture(int id, Bitmap b) {
        IslandView.picture(id, b);
        if (island == null) return;
        island.view.invalidate();
        bar.view.invalidate();
    }

    void settingChanged() {
        if (extras != null) extras.update();
    }

    void light(int color) {
        if (extras != null) extras.light(color);
    }

    void screen(boolean on) {
        if (extras != null) extras.screen(on);
        if (on && facts != null) facts.weather(false);
    }

    private void sendScreen() {
        Rect bounds = windows.getMaximumWindowMetrics().getBounds();
        int top = windows.getMaximumWindowMetrics().getWindowInsets()
                .getInsetsIgnoringVisibility(WindowInsets.Type.statusBars() | WindowInsets.Type.displayCutout()).top;
        event(Native.SCREEN, "", bounds.width() / density, bounds.height() / density, top / density);
        event(Native.STATE, "", Native.LANDSCAPE, bounds.width() > bounds.height() && Math.min(bounds.width(), bounds.height()) < 600 * density ? 1 : 0);
        boolean locked = getSystemService(KeyguardManager.class).isKeyguardLocked();
        event(Native.STATE, "", Native.LOCKED, locked ? 1 : 0);
    }

    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        if (island == null) return;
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
        if (island == null) return;
        if (blurWatcher != null && Build.VERSION.SDK_INT >= 31) windows.removeCrossWindowBlurEnabledListener(blurWatcher);
        blurWatcher = null;
        phone.stop();
        facts.stop();
        extras.stop();
        island.remove();
        bar.remove();
        plates.release();
        island = bar = null;
        facts = null;
        extras = null;
        if (Hub.island == this) Hub.island = null;
    }

    // The service only exists for its window and global actions; it never looks at other apps.
    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {}

    @Override
    public void onInterrupt() {}

    // ---- actions ----

    void act(IslandView view, int code, int key, float value) {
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
            case Native.DO_WATCH:
                if (facts != null) facts.watch(key == 1);
                // Whatever got lost along the way is put right when someone looks.
                if (key == 1) {
                    phone.sendLock();
                    NotifyService.reconnect(this);
                }
                break;
            case Native.DO_INFO_OPEN:
                if (facts != null) facts.open(key);
                break;
            case Native.DO_BAR:
                // The bar has to be gone first, or it's in the picture.
                Hub.MAIN.postDelayed(() -> button(key), key == Native.BAR_SCREENSHOT ? 450 : 80);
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

    private void button(int key) {
        switch (key) {
            case Native.BAR_SCREENSHOT: performGlobalAction(GLOBAL_ACTION_TAKE_SCREENSHOT); break;
            case Native.BAR_LOCK: performGlobalAction(GLOBAL_ACTION_LOCK_SCREEN); break;
            case Native.BAR_POWER: performGlobalAction(GLOBAL_ACTION_POWER_DIALOG); break;
            case Native.BAR_WIFI: Apps.start(this, new Intent(Settings.Panel.ACTION_WIFI)); break;
            case Native.BAR_DATA: Apps.start(this, new Intent(Settings.Panel.ACTION_INTERNET_CONNECTIVITY)); break;
            default: Apps.start(this, new Intent(this, SettingsActivity.class));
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
