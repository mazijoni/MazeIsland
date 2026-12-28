package com.mazedev.island2;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Outline;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewOutlineProvider;
import android.widget.FrameLayout;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.util.List;

/** The settings' front page: a drawing of the open island. Touch the part you want to change. */
public final class SettingsActivity extends Activity {
    private Form form;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        build();
    }

    @Override
    protected void onRestart() {
        super.onRestart();
        // Anything here may have changed on another page or in Android's settings.
        int at = ((View) form.list.getParent()).getScrollY();
        build();
        form.list.post(() -> ((View) form.list.getParent()).scrollTo(0, at));
    }

    @Override
    protected void onResume() {
        super.onResume();
        // The service needs a moment to start after it's turned on.
        if (Hub.island == null) form.list.postDelayed(() -> {
            if (Hub.island != null && !isDestroyed()) build();
        }, 700);
    }

    private void build() {
        form = new Form(this);
        TextView title = Ui.title(this, getString(R.string.app_name));
        title.setPadding(dp(4), dp(24), dp(4), dp(12));
        form.list.addView(title);
        if (Hub.island == null) form.list.addView(turnOn());

        form.list.addView(picture());
        TextView how = Ui.text(this, getString(R.string.touch_a_part), 15, Ui.DIM);
        how.setGravity(Gravity.CENTER);
        how.setPadding(0, dp(12), 0, dp(4));
        form.list.addView(how);
        form.list.addView(tries());

        form.group("");
        entry(R.drawable.ic_order, R.string.page_order, getString(R.string.order_hint), SettingsPage.ORDER);
        String look = Prefs.get(this, "style") != 0 ? getString(R.string.look_black) : getString(R.string.look_acrylic, Math.round(Prefs.get(this, "darkness")));
        entry(R.drawable.ic_look, R.string.page_look, look, SettingsPage.LOOK);
        entry(R.drawable.ic_alerts, R.string.page_alerts, getString(on("notes") ? R.string.alerts_with : R.string.alerts_without), SettingsPage.ALERTS);
        Prefs.Spec tap = Prefs.spec("double_tap");
        entry(R.drawable.ic_touch, R.string.page_touch, getString(R.string.touch_now, tap.choices[(int) Prefs.get(this, tap)]), SettingsPage.TOUCH);
        entry(R.drawable.ic_extras, R.string.page_extras, getString(R.string.extras_what), SettingsPage.EXTRAS);

        form.group("");
        form.add(form.row(Ui.icon(this, R.drawable.ic_widget, Ui.ACCENT), getString(R.string.spotify_widget), getString(R.string.spotify_widget_hint), null,
                v -> startActivity(new Intent(this, SpotifyActivity.class))), null);
        int missing = SettingsPage.missing(this);
        entry(R.drawable.ic_permission, R.string.page_permissions,
                missing == 0 ? getString(R.string.permissions_all) : getResources().getQuantityString(R.plurals.permissions_missing, missing, missing), SettingsPage.PERMISSIONS);
        form.add(form.row(Ui.icon(this, R.drawable.ic_reset, Ui.ACCENT), getString(R.string.reset), getString(R.string.reset_hint), null, v -> reset()), null);
        form.refresh(false);
    }

    private boolean on(String key) {
        return Prefs.get(this, key) != 0;
    }

    private void entry(int icon, int name, String hint, String page) {
        form.add(form.row(Ui.icon(this, icon, Ui.ACCENT), getString(name), hint, null, v -> SettingsPage.open(this, page)), null);
    }

    private View turnOn() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(22), dp(20), dp(22), dp(20));
        TextView t = Ui.text(this, getString(R.string.island_off), 20, Ui.ON_ACCENT);
        t.setTypeface(Ui.strong());
        box.addView(t);
        TextView h = Ui.text(this, getString(R.string.perm_island_hint), 15, Ui.ON_ACCENT);
        h.setPadding(0, dp(4), 0, 0);
        box.addView(h);
        box.setBackground(Ui.ripple(Ui.shape(Ui.ACCENT, dp(28))));
        box.setOnClickListener(v -> Apps.start(this, new Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS)));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        p.bottomMargin = dp(12);
        box.setLayoutParams(p);
        return box;
    }

    // ---- the drawing ----

    private View picture() {
        FrameLayout phone = new FrameLayout(this);
        phone.setClipToOutline(true);
        phone.setOutlineProvider(new ViewOutlineProvider() {
            @Override
            public void getOutline(View v, Outline o) {
                o.setRoundRect(0, 0, v.getWidth(), v.getHeight(), dp(36));
            }
        });
        phone.addView(new Scene(this, false), new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        LinearLayout stack = new LinearLayout(this);
        stack.setOrientation(LinearLayout.VERTICAL);
        stack.setPadding(dp(14), dp(12), dp(14), dp(18));
        // The island itself, always black.
        TextView island = Ui.text(this, getString(R.string.page_island), 15, 0xFFFFFFFF);
        island.setTypeface(Ui.strong());
        island.setGravity(Gravity.CENTER);
        island.setBackground(Ui.ripple(Ui.shape(0xFF000000, dp(24))));
        island.setOnClickListener(v -> SettingsPage.open(this, SettingsPage.ISLAND));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(132), dp(48));
        p.gravity = Gravity.CENTER_HORIZONTAL;
        p.bottomMargin = dp(12);
        stack.addView(island, p);

        // In their real order. The small ones are together, where the first of them is.
        boolean small = false;
        for (String key : Prefs.order(this)) {
            switch (key) {
                case "activities": break;
                case "media": stack.addView(blob(R.drawable.ic_music, R.string.page_music, null, on("media"), SettingsPage.MUSIC, 72)); break;
                case "controls": stack.addView(blob(R.drawable.ic_controls, R.string.page_controls, null, on("controls"), SettingsPage.CONTROLS, 60)); break;
                case "shortcuts": stack.addView(blob(0, R.string.shortcuts, shortcuts(), on("shortcuts"), SettingsPage.SHORTCUTS, 60)); break;
                case "notebook": stack.addView(blob(R.drawable.ic_note, R.string.notes, null, on("notebook"), SettingsPage.NOTES, 60)); break;
                default:
                    if (!small) stack.addView(facts());
                    small = true;
            }
        }
        phone.addView(stack);

        // The side bar's handle, on the side it's really on.
        int side = (int) Prefs.get(this, "bar");
        FrameLayout edge = new FrameLayout(this);
        View handle = new View(this);
        handle.setBackground(Ui.shape(side == 0 ? 0x66FFFFFF : 0xF2FFFFFF, dp(3)));
        edge.addView(handle, new FrameLayout.LayoutParams(dp(5), dp(56), Gravity.CENTER));
        edge.setContentDescription(getString(R.string.page_bar));
        edge.setBackground(Ui.ripple(null));
        edge.setOnClickListener(v -> SettingsPage.open(this, SettingsPage.BAR));
        int left = side == 2 ? Gravity.LEFT : Gravity.RIGHT;
        stack.setPadding(dp(side == 2 ? 40 : 14), dp(12), dp(side == 2 ? 14 : 40), dp(18));
        // In the middle of the phone, not of the blobs.
        island.setTranslationX(dp(side == 2 ? -13 : 13));
        phone.addView(edge, new FrameLayout.LayoutParams(dp(36), dp(120), left | Gravity.CENTER_VERTICAL));
        return phone;
    }

    private View facts() {
        LinearLayout icons = new LinearLayout(this);
        boolean any = false;
        for (String key : Prefs.order(this)) {
            if (!Order.small(key)) continue;
            any |= on(key);
            icons.addView(Ui.icon(this, Order.icon(key), on(key) ? 0xFFFFFFFF : 0x4DFFFFFF), cell());
        }
        return blob(0, R.string.page_facts, icons, any, SettingsPage.FACTS, 60);
    }

    private LinearLayout.LayoutParams cell() {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(24), dp(24));
        p.leftMargin = dp(8);
        return p;
    }

    /** The real icons, as many as fit. */
    private View shortcuts() {
        LinearLayout row = new LinearLayout(this);
        List<String> apps = Apps.chosen(this);
        for (int i = 0; i < Math.min(5, apps.size()); i++) {
            ImageView v = new ImageView(this);
            String app = apps.get(i);
            Hub.WORK.execute(() -> {
                android.graphics.Bitmap b = Apps.icon(this, app, dp(48));
                Hub.MAIN.post(() -> v.setImageBitmap(b));
            });
            row.addView(v, cell());
        }
        return row;
    }

    /** One part of the island. What's turned off is only an outline. */
    private View blob(int icon, int name, View end, boolean there, String page, int height) {
        LinearLayout b = new LinearLayout(this);
        b.setGravity(Gravity.CENTER_VERTICAL);
        b.setPadding(dp(18), 0, dp(16), 0);
        int ink = there ? 0xFFFFFFFF : 0xB3FFFFFF;
        if (icon != 0) {
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(24), dp(24));
            p.rightMargin = dp(12);
            b.addView(Ui.icon(this, icon, ink), p);
        }
        TextView t = Ui.text(this, getString(name), 17, ink);
        t.setTypeface(Ui.strong());
        b.addView(t, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        if (!there) b.addView(Ui.text(this, getString(R.string.off), 15, ink));
        else if (end != null) {
            end.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
            b.addView(end);
        }
        GradientDrawable plate = Scene.plate(this, there);
        b.setBackground(Ui.ripple(plate));
        b.setOnClickListener(v -> SettingsPage.open(this, page));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(height));
        p.bottomMargin = dp(7);
        b.setLayoutParams(p);
        return b;
    }

    // ---- try it ----

    private View tries() {
        LinearLayout row = new LinearLayout(this);
        row.setPadding(0, dp(4), 0, dp(4));
        demo(row, R.string.try_open, () -> Hub.event(Native.OPEN, ""));
        demo(row, R.string.try_song, () -> Demo.song(this));
        demo(row, R.string.try_timer, () -> Demo.timer(this));
        demo(row, R.string.try_message, () -> Demo.message(this));
        demo(row, R.string.try_battery, () -> Hub.event(Native.ALERT, "", 1, 20));
        HorizontalScrollView scroll = new HorizontalScrollView(this);
        scroll.setHorizontalScrollBarEnabled(false);
        scroll.setFillViewport(true);
        scroll.addView(row);
        return scroll;
    }

    private void demo(LinearLayout row, int label, Runnable run) {
        TextView b = Ui.text(this, getString(label), 15, Ui.INK);
        b.setGravity(Gravity.CENTER);
        b.setPadding(dp(14), 0, dp(14), 0);
        b.setBackground(Ui.ripple(Ui.shape(Ui.CARD, dp(22))));
        b.setOnClickListener(v -> {
            if (Hub.island == null) Toast.makeText(this, R.string.turn_on_first, Toast.LENGTH_SHORT).show();
            else run.run();
        });
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(44), 1);
        p.leftMargin = row.getChildCount() == 0 ? 0 : dp(6);
        row.addView(b, p);
    }

    private void reset() {
        new AlertDialog.Builder(this).setTitle(R.string.reset_question).setMessage(R.string.reset_hint)
                .setPositiveButton(R.string.reset, (d, which) -> {
                    for (Prefs.Spec s : Prefs.specs()) Prefs.set(this, s, s.value);
                    Prefs.setOrder(this, null);
                    build();
                })
                .setNegativeButton(android.R.string.cancel, null).show();
    }

    private int dp(float v) {
        return Ui.dp(this, v);
    }
}
