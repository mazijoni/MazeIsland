package com.mazedev.island2;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.NotificationManager;
import android.content.Intent;
import android.content.pm.ResolveInfo;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.RippleDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Built from the engine's settings table with Android's own controls, so it works with TalkBack and large text. */
public final class SettingsActivity extends Activity {
    private static final int BACK = 0xFF0D0B09, INK = 0xFFECE8DF, DIM = 0xFFA39C90, LINE = 0xFF2A251F, ACCENT = 0xFFC772FE;

    private LinearLayout list;
    private int permissionsAt;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(BACK);
        scroll.setClipToPadding(false);
        list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(list);
        scroll.setOnApplyWindowInsetsListener((v, insets) -> {
            android.graphics.Insets b = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            v.setPadding(b.left, b.top, b.right, b.bottom);
            return insets;
        });
        setContentView(scroll);
        build();
    }

    @Override
    protected void onResume() {
        super.onResume();
        // The switches there live in Android's settings, so they may have changed while away.
        fillPermissions();
        list.postDelayed(this::fillPermissions, 600);
    }

    private void build() {
        TextView title = text(getString(R.string.app_name), 30, INK);
        title.setTypeface(Typeface.create(Typeface.DEFAULT, 600, false));
        title.setPadding(dp(20), dp(44), dp(20), dp(8));
        list.addView(title);

        LinearLayout permissions = new LinearLayout(this);
        permissions.setOrientation(LinearLayout.VERTICAL);
        permissionsAt = list.getChildCount();
        list.addView(permissions);

        section(getString(R.string.try_it));
        LinearLayout row = new LinearLayout(this);
        row.setPadding(dp(12), 0, dp(12), dp(8));
        demo(row, R.string.try_song, () -> Demo.song(this));
        demo(row, R.string.try_timer, () -> Demo.timer(this));
        demo(row, R.string.try_message, () -> Demo.message(this));
        demo(row, R.string.try_open, () -> Hub.event(Native.OPEN, ""));
        list.addView(row);

        String section = "";
        for (Prefs.Spec s : Prefs.specs()) {
            if (!s.section.equals(section)) section(section = s.section);
            switch (s.type) {
                case "toggle": toggle(s); break;
                case "slider": slider(s); break;
                default: choice(s);
            }
        }

        section(getString(R.string.shortcuts));
        list.addView(row(getString(R.string.pick_apps), getString(R.string.pick_apps_hint), null, v -> pickApps()));
        list.addView(row(getString(R.string.reset), "", null, v -> {
            for (Prefs.Spec s : Prefs.specs()) Prefs.set(this, s, s.value);
            recreate();
        }));
        View end = new View(this);
        list.addView(end, new LinearLayout.LayoutParams(1, dp(48)));
    }

    private void demo(LinearLayout row, int label, Runnable run) {
        TextView b = text(getString(label), 15, INK);
        b.setGravity(Gravity.CENTER);
        b.setPadding(dp(4), dp(14), dp(4), dp(14));
        clickable(b, v -> {
            if (Hub.island == null) Toast.makeText(this, R.string.turn_on_first, Toast.LENGTH_SHORT).show();
            else run.run();
        });
        row.addView(b, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
    }

    // ---- permissions ----

    private void fillPermissions() {
        LinearLayout box = (LinearLayout) list.getChildAt(permissionsAt);
        box.removeAllViews();
        permission(box, R.string.perm_island, R.string.perm_island_hint, Hub.island != null,
                new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS));
        permission(box, R.string.perm_notify, R.string.perm_notify_hint, Hub.notify != null,
                new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS));
        permission(box, R.string.perm_write, R.string.perm_write_hint, Settings.System.canWrite(this),
                new Intent(Settings.ACTION_MANAGE_WRITE_SETTINGS, Uri.parse("package:" + getPackageName())));
        permission(box, R.string.perm_quiet, R.string.perm_quiet_hint,
                getSystemService(NotificationManager.class).isNotificationPolicyAccessGranted(),
                new Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS));
    }

    private void permission(LinearLayout box, int title, int hint, boolean on, Intent open) {
        TextView state = text(getString(on ? R.string.on : R.string.turn_on), 15, on ? DIM : ACCENT);
        box.addView(row(getString(title), on ? "" : getString(hint), state, v -> Apps.start(this, open)));
    }

    // ---- controls ----

    private void toggle(Prefs.Spec s) {
        Switch w = new Switch(this);
        w.setChecked(Prefs.get(this, s) != 0);
        w.setContentDescription(s.label);
        int[][] states = {{android.R.attr.state_checked}, {}};
        w.setThumbTintList(new ColorStateList(states, new int[]{ACCENT, 0xFF8A8377}));
        w.setTrackTintList(new ColorStateList(states, new int[]{0x80C772FE, 0xFF3A342C}));
        w.setOnCheckedChangeListener((v, on) -> Prefs.set(this, s, on ? 1 : 0));
        list.addView(row(s.label, s.hint, w, v -> w.toggle()));
    }

    private void slider(Prefs.Spec s) {
        TextView value = text("", 15, DIM);
        View head = row(s.label, s.hint, value, null);
        head.setPadding(dp(20), dp(12), dp(20), 0);
        list.addView(head);
        SeekBar bar = new SeekBar(this);
        bar.setContentDescription(s.label);
        bar.setMax(Math.round((s.max - s.min) / s.step));
        bar.setProgressTintList(ColorStateList.valueOf(ACCENT));
        bar.setThumbTintList(ColorStateList.valueOf(ACCENT));
        bar.setProgressBackgroundTintList(ColorStateList.valueOf(0xFF8A8377));
        bar.setPadding(dp(20), dp(10), dp(20), dp(14));
        bar.setProgress(Math.round((Prefs.get(this, s) - s.min) / s.step));
        value.setText(format(s, Prefs.get(this, s)));
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar b, int step, boolean user) {
                float v = s.min + step * s.step;
                value.setText(format(s, v));
                if (user) Prefs.set(SettingsActivity.this, s, v);
            }

            @Override
            public void onStartTrackingTouch(SeekBar b) {}

            @Override
            public void onStopTrackingTouch(SeekBar b) {}
        });
        list.addView(bar);
    }

    private static String format(Prefs.Spec s, float v) {
        return Math.round(v) + s.unit;
    }

    private void choice(Prefs.Spec s) {
        TextView value = text(s.choices[(int) Prefs.get(this, s)], 15, ACCENT);
        list.addView(row(s.label, s.hint, value, v -> new AlertDialog.Builder(this)
                .setTitle(s.label)
                .setSingleChoiceItems(s.choices, (int) Prefs.get(this, s), (d, which) -> {
                    Prefs.set(this, s, which);
                    value.setText(s.choices[which]);
                    d.dismiss();
                })
                .show()));
    }

    private void pickApps() {
        List<ResolveInfo> all = Apps.installed(this);
        List<String[]> named = new ArrayList<>();
        for (ResolveInfo r : all) named.add(new String[]{r.loadLabel(getPackageManager()).toString(), r.activityInfo.packageName});
        Collections.sort(named, (a, b) -> a[0].compareToIgnoreCase(b[0]));
        List<String> chosen = Apps.chosen(this);
        String[] labels = new String[named.size()];
        boolean[] ticked = new boolean[named.size()];
        for (int i = 0; i < labels.length; i++) {
            labels[i] = named.get(i)[0];
            ticked[i] = chosen.contains(named.get(i)[1]);
        }
        new AlertDialog.Builder(this)
                .setTitle(R.string.pick_apps)
                .setMultiChoiceItems(labels, ticked, (d, i, on) -> {
                    // Order of ticking is the order in the island.
                    String app = named.get(i)[1];
                    chosen.remove(app);
                    if (on && chosen.size() >= Apps.MAX) {
                        ticked[i] = false;
                        ((AlertDialog) d).getListView().setItemChecked(i, false);
                        Toast.makeText(this, getString(R.string.pick_apps_max, Apps.MAX), Toast.LENGTH_SHORT).show();
                    } else if (on) {
                        chosen.add(app);
                    }
                })
                .setPositiveButton(android.R.string.ok, (d, w) -> Apps.choose(this, chosen))
                .setNegativeButton(android.R.string.cancel, null)
                .show();
    }

    // ---- look ----

    private void section(String name) {
        View line = new View(this);
        line.setBackgroundColor(LINE);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1));
        p.topMargin = dp(16);
        list.addView(line, p);
        TextView t = text(name, 15, ACCENT);
        t.setTypeface(Typeface.create(Typeface.DEFAULT, 600, false));
        t.setPadding(dp(20), dp(20), dp(20), dp(6));
        t.setAccessibilityHeading(true);
        list.addView(t);
    }

    private View row(String title, String hint, View end, View.OnClickListener click) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(20), dp(12), dp(20), dp(12));
        row.setMinimumHeight(dp(56));
        LinearLayout words = new LinearLayout(this);
        words.setOrientation(LinearLayout.VERTICAL);
        words.addView(text(title, 16, INK));
        if (!hint.isEmpty()) {
            TextView h = text(hint, 14, DIM);
            h.setPadding(0, dp(2), 0, 0);
            words.addView(h);
        }
        row.addView(words, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        if (end != null) {
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            p.leftMargin = dp(16);
            row.addView(end, p);
        }
        if (click != null) clickable(row, click);
        return row;
    }

    private void clickable(View v, View.OnClickListener click) {
        v.setBackground(new RippleDrawable(ColorStateList.valueOf(0x30ECE8DF), null, new android.graphics.drawable.ColorDrawable(0xFFFFFFFF)));
        v.setOnClickListener(click);
    }

    private TextView text(String s, float size, int color) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        return t;
    }

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }
}
