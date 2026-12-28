package com.mazedev.island2;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.NotificationManager;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.text.InputType;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.List;

/** One page of settings, about one part of the island. */
public final class SettingsPage extends Activity {
    static final String ISLAND = "island", ORDER = "order", CONTROLS = "controls", MUSIC = "music", SHORTCUTS = "shortcuts", NOTES = "notes", FACTS = "facts", BAR = "bar",
            LOOK = "look", ALERTS = "alerts", TOUCH = "touch", EXTRAS = "extras", PERMISSIONS = "permissions";

    private Form f;
    private String page;

    static void open(Context c, String page) {
        c.startActivity(new Intent(c, SettingsPage.class).putExtra("page", page));
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        page = getIntent().getStringExtra("page");
        if (page == null) page = ISLAND;
        build();
    }

    @Override
    protected void onRestart() {
        super.onRestart();
        int at = ((View) f.list.getParent()).getScrollY();
        build();
        f.list.post(() -> ((View) f.list.getParent()).scrollTo(0, at));
        if (page.equals(PERMISSIONS)) f.list.postDelayed(() -> {
            if (!isDestroyed()) build();
        }, 700);
    }

    private void build() {
        f = new Form(this);
        switch (page) {
            case ISLAND: island(); break;
            case ORDER: order(); break;
            case CONTROLS:
                f.title(getString(R.string.page_controls));
                f.group("").settings("controls");
                break;
            case MUSIC: music(); break;
            case SHORTCUTS: shortcuts(); break;
            case NOTES: notes(); break;
            case FACTS: facts(); break;
            case BAR: bar(); break;
            case LOOK: look(); break;
            case ALERTS: alerts(); break;
            case TOUCH:
                f.title(getString(R.string.page_touch));
                f.group("").settings("double_tap", "haptics", "auto_close");
                break;
            case EXTRAS:
                f.title(getString(R.string.page_extras));
                f.group("").settings("edge_light", "tint", "shake");
                break;
            default: permissions();
        }
        f.refresh(false);
    }

    private void island() {
        f.title(getString(R.string.page_island));
        f.group(getString(R.string.when_closed)).settings("closed")
                .setting("hole", () -> f.value("closed") != 0)
                .setting("blend", () -> f.value("closed") != 0)
                .settings("idle_pill").setting("glass_pill", () -> f.value("style") == 0);
        f.group(getString(R.string.where));
        f.add(f.row(null, getString(R.string.fit), getString(R.string.fit_hint), null, v -> {
            if (Fit.toCamera(this, getWindowManager())) build();
            else Toast.makeText(this, R.string.fit_failed, Toast.LENGTH_LONG).show();
        }), null);
        f.settings("offset_x", "offset_y", "width", "height");
        f.group(getString(R.string.when_shown)).settings("activities", "lock_screen", "landscape");
    }

    private void order() {
        f.title(getString(R.string.page_order));
        TextView how = Ui.text(this, getString(R.string.order_how), 15, Ui.DIM);
        how.setPadding(f.dp(4), f.dp(4), f.dp(4), 0);
        f.list.addView(how);
        f.group("");
        new Order(this, f);
        TextView more = Ui.text(this, getString(R.string.order_more), 15, Ui.DIM);
        more.setPadding(f.dp(20), f.dp(16), f.dp(20), 0);
        f.list.addView(more);
        f.group("");
        f.add(f.row(null, getString(R.string.order_reset), "", null, v -> {
            Prefs.setOrder(this, null);
            build();
        }), null);
    }

    private void music() {
        f.title(getString(R.string.page_music));
        f.group("").settings("media");
        f.group(getString(R.string.the_player));
        for (String key : new String[]{"lyrics", "backdrop", "colors", "wavy", "equalizer", "swipe_skip"}) f.setting(key, () -> f.on("media"));
        f.group("");
        f.add(f.row(null, getString(R.string.spotify_widget), getString(R.string.spotify_widget_hint), null, v -> startActivity(new Intent(this, SpotifyActivity.class))), null);
    }

    private void shortcuts() {
        f.title(getString(R.string.shortcuts));
        List<String> names = new ArrayList<>();
        for (String app : Apps.chosen(this)) names.add(Apps.label(this, app));
        f.group("").settings("shortcuts");
        f.add(f.row(null, getString(R.string.pick_apps), names.isEmpty() ? getString(R.string.pick_apps_none) : String.join(", ", names), null,
                v -> startActivity(new Intent(this, AppsActivity.class))), null);
        f.settings("gray_apps");
    }

    private void notes() {
        f.title(getString(R.string.notes));
        f.group("").settings("notebook");
        f.add(f.row(null, getString(R.string.notes_open), getString(R.string.notes_hint), null, v -> startActivity(new Intent(this, NotesActivity.class))), null);
    }

    private void facts() {
        f.title(getString(R.string.page_facts));
        f.group("").settings("weather");
        TextView place = Ui.text(this, Facts.place(this), 17, Ui.ACCENT);
        f.add(f.row(null, getString(R.string.place), getString(R.string.place_hint), place, v -> askPlace(place)), () -> f.on("weather"));
        f.settings("alarm", "network", "memory", "power");
    }

    private void askPlace(TextView place) {
        EditText field = new EditText(this);
        field.setText(Facts.place(this));
        field.setSingleLine(true);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_WORDS);
        field.selectAll();
        LinearLayout box = new LinearLayout(this);
        box.setPadding(f.dp(20), f.dp(8), f.dp(20), 0);
        box.addView(field, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        new AlertDialog.Builder(this).setTitle(R.string.place).setView(box)
                .setPositiveButton(android.R.string.ok, (d, which) -> {
                    Facts.setPlace(this, field.getText().toString());
                    place.setText(Facts.place(this));
                })
                .setNegativeButton(android.R.string.cancel, null).show();
    }

    private void bar() {
        f.title(getString(R.string.page_bar));
        f.group("").settings("bar").setting("bar_place", () -> f.on("bar")).setting("bar_size", () -> f.on("bar"));
    }

    private void look() {
        f.title(getString(R.string.page_look));
        Scene.Sample sample = new Scene.Sample(this);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, f.dp(190));
        p.topMargin = f.dp(12);
        f.list.addView(sample, p);
        f.changed = sample::update;
        f.group("").settings("style").setting("darkness", () -> !f.on("style")).setting("blur", () -> !f.on("style"));
        f.group("").settings("roundness", "bounce");
    }

    private void alerts() {
        f.title(getString(R.string.page_alerts));
        f.group("").settings("notes", "alerts");
        f.group(getString(R.string.battery)).settings("low_battery", "charge_limit");
    }

    // ---- permissions ----

    private void permissions() {
        f.title(getString(R.string.page_permissions));
        f.group("");
        permission(R.string.perm_island, R.string.perm_island_hint, Hub.island != null, new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS));
        permission(R.string.perm_notify, R.string.perm_notify_hint, Hub.notify != null, new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS));
        permission(R.string.perm_write, R.string.perm_write_hint, Settings.System.canWrite(this),
                new Intent(Settings.ACTION_MANAGE_WRITE_SETTINGS, Uri.parse("package:" + getPackageName())));
        permission(R.string.perm_quiet, R.string.perm_quiet_hint, quiet(this), new Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS));
        TextView help = Ui.text(this, getString(R.string.perm_blocked), 15, Ui.DIM);
        help.setPadding(f.dp(20), f.dp(16), f.dp(20), 0);
        f.list.addView(help);
    }

    private void permission(int title, int hint, boolean on, Intent open) {
        TextView state = Ui.text(this, getString(on ? R.string.on : R.string.turn_on), 16, on ? Ui.DIM : Ui.ACCENT);
        f.add(f.row(null, getString(title), getString(hint), state, v -> Apps.start(this, open)), null);
    }

    private static boolean quiet(Context c) {
        return c.getSystemService(NotificationManager.class).isNotificationPolicyAccessGranted();
    }

    static int missing(Context c) {
        int n = 0;
        for (boolean on : new boolean[]{Hub.island != null, Hub.notify != null, Settings.System.canWrite(c), quiet(c)}) if (!on) n++;
        return n;
    }
}
