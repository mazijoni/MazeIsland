package com.mazedev.island2;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.pm.ResolveInfo;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.DragEvent;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import android.view.inputmethod.EditorInfo;
import android.widget.BaseAdapter;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;
import android.widget.Toast;

import java.text.Collator;
import java.text.Normalizer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** Picks the island's shortcuts, apps and websites: the chosen ones on top, laid out like in the island, and every app below. Saves as you go. */
public final class AppsActivity extends Activity {
    private static final int COLUMNS = 5;

    private static final class App {
        String name, label, search;
    }

    private final List<App> all = new ArrayList<>();
    private final List<App> found = new ArrayList<>();
    private final Map<String, Bitmap> icons = new HashMap<>();
    private List<String> chosen;
    private LinearLayout grid;
    private TextView help, empty;
    private EditText search;
    private final Adapter adapter = new Adapter();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Ui.load(this);
        chosen = Apps.chosen(this);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Ui.BACK);

        TextView title = Ui.title(this, getString(R.string.shortcuts));
        title.setPadding(dp(20), dp(28), dp(20), dp(4));
        root.addView(title);
        help = Ui.text(this, "", 14, Ui.DIM);
        help.setPadding(dp(20), 0, dp(20), dp(12));
        root.addView(help);
        grid = new LinearLayout(this);
        grid.setOrientation(LinearLayout.VERTICAL);
        grid.setPadding(dp(12), 0, dp(12), dp(12));
        root.addView(grid);

        search = new EditText(this);
        search.setHint(R.string.search_apps);
        search.setHintTextColor(Ui.DIM);
        search.setTextColor(Ui.INK);
        search.setTextSize(16);
        search.setSingleLine(true);
        search.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        search.setImeOptions(EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        search.setPadding(dp(16), 0, dp(16), 0);
        GradientDrawable box = new GradientDrawable();
        box.setColor(Ui.LINE);
        box.setCornerRadius(dp(12));
        search.setBackground(box);
        search.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                filter();
            }
        });
        LinearLayout bar = new LinearLayout(this);
        bar.setPadding(dp(20), 0, dp(20), dp(8));
        bar.addView(search, new LinearLayout.LayoutParams(0, dp(48), 1));
        TextView site = Ui.text(this, getString(R.string.add_site), 15, Ui.ACCENT);
        site.setGravity(Gravity.CENTER);
        site.setPadding(dp(16), 0, 0, 0);
        Ui.clickable(site, v -> askSite());
        bar.addView(site, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(48)));
        root.addView(bar);

        empty = Ui.text(this, getString(R.string.loading), 15, Ui.DIM);
        empty.setPadding(dp(20), dp(16), dp(20), dp(16));
        root.addView(empty);
        ListView list = new ListView(this);
        list.setDivider(null);
        list.setSelector(Ui.ripple());
        list.setAdapter(adapter);
        list.setOnItemClickListener((parent, row, i, id) -> toggle(found.get(i).name));
        root.addView(list, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));

        root.setOnApplyWindowInsetsListener((v, insets) -> {
            android.graphics.Insets b = insets.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            v.setPadding(b.left, b.top, b.right, b.bottom);
            // While typing, the results need the room.
            int shown = insets.isVisible(WindowInsets.Type.ime()) ? View.GONE : View.VISIBLE;
            grid.setVisibility(shown);
            help.setVisibility(shown);
            return insets;
        });
        setContentView(root);
        showChosen();
        load();
    }

    /** A website's icon arrived. */
    private final Runnable refresh = () -> {
        icons.keySet().removeIf(Site::is);
        showChosen();
    };

    @Override
    protected void onResume() {
        super.onResume();
        Web.listeners.add(refresh);
        for (String s : chosen) if (Site.is(s)) Web.wantIcon(this, Site.read(s).url);
    }

    @Override
    protected void onPause() {
        super.onPause();
        Web.listeners.remove(refresh);
    }

    private void load() {
        Hub.WORK.execute(() -> {
            List<App> apps = new ArrayList<>();
            for (ResolveInfo r : Apps.installed(this)) {
                App a = new App();
                a.name = r.activityInfo.packageName;
                a.label = r.loadLabel(getPackageManager()).toString();
                a.search = plain(a.label);
                boolean twice = false;
                for (App b : apps) twice |= b.name.equals(a.name);
                if (!twice) apps.add(a);
            }
            Collator order = Collator.getInstance();
            apps.sort((a, b) -> order.compare(a.label, b.label));
            Hub.MAIN.post(() -> {
                all.addAll(apps);
                filter();
            });
        });
    }

    /** "Kjøp" is found by "kjop", "Café" by "cafe". */
    private static String plain(String s) {
        return Normalizer.normalize(s.toLowerCase(Locale.ROOT), Normalizer.Form.NFD)
                .replaceAll("\\p{M}", "").replace('ø', 'o').replace("æ", "ae");
    }

    private void filter() {
        String q = plain(search.getText().toString().trim());
        found.clear();
        // Names that start with it first.
        for (App a : all) if (a.search.startsWith(q)) found.add(a);
        for (App a : all) if (!a.search.startsWith(q) && a.search.contains(q)) found.add(a);
        empty.setVisibility(found.isEmpty() ? View.VISIBLE : View.GONE);
        if (!all.isEmpty()) empty.setText(R.string.no_apps_found);
        adapter.notifyDataSetChanged();
    }

    private boolean full() {
        if (chosen.size() < Apps.MAX) return false;
        Toast.makeText(this, getString(R.string.pick_apps_max, Apps.MAX), Toast.LENGTH_SHORT).show();
        return true;
    }

    private void askSite() {
        if (full()) return;
        String typed = search.getText().toString().trim();
        EditText address = field(R.string.site_address, InputType.TYPE_TEXT_VARIATION_URI);
        EditText name = field(R.string.site_name, InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        // Someone may have typed the address in the search box first.
        if (typed.contains(".")) address.setText(typed);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20), dp(8), dp(20), 0);
        box.addView(address);
        box.addView(name);
        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle(R.string.add_site_title)
                .setView(box)
                .setPositiveButton(R.string.add, null)
                .setNegativeButton(android.R.string.cancel, null)
                .create();
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE);
        dialog.show();
        address.requestFocus();
        // Set here, so a wrong address keeps the dialog open.
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            String shortcut = Site.shortcut(address.getText().toString(), name.getText().toString());
            if (shortcut == null) {
                address.setError(getString(R.string.site_wrong));
                return;
            }
            if (!chosen.contains(shortcut)) chosen.add(shortcut);
            search.setText("");
            save();
            dialog.dismiss();
        });
    }

    private EditText field(int hint, int type) {
        EditText e = new EditText(this);
        e.setHint(hint);
        e.setSingleLine(true);
        e.setInputType(InputType.TYPE_CLASS_TEXT | type);
        return e;
    }

    private void toggle(String app) {
        if (!chosen.remove(app)) {
            if (full()) return;
            chosen.add(app);
            // Ready to look for the next one.
            if (search.length() > 0) search.setText("");
        }
        save();
    }

    private void move(int from, int to) {
        if (from == to || from < 0 || from >= chosen.size() || to < 0) return;
        chosen.add(Math.min(to, chosen.size() - 1), chosen.remove(from));
        save();
    }

    private void save() {
        Apps.choose(this, chosen);
        showChosen();
        adapter.notifyDataSetChanged();
    }

    // ---- the chosen ones ----

    private void showChosen() {
        help.setText(chosen.isEmpty() ? R.string.apps_help_empty : R.string.apps_help);
        grid.removeAllViews();
        LinearLayout row = null;
        int cells = (chosen.size() + COLUMNS - 1) / COLUMNS * COLUMNS;
        for (int i = 0; i < cells; i++) {
            if (i % COLUMNS == 0) grid.addView(row = new LinearLayout(this));
            row.addView(i < chosen.size() ? cell(i) : new View(this), new LinearLayout.LayoutParams(0, dp(68), 1));
        }
    }

    private View cell(int i) {
        String app = chosen.get(i);
        ImageView v = new ImageView(this);
        v.setPadding(dp(8), dp(8), dp(8), dp(8));
        icon(v, app);
        v.setContentDescription(getString(R.string.remove_app, Apps.label(this, app)));
        Ui.clickable(v, w -> toggle(app));
        v.setOnLongClickListener(w -> w.startDragAndDrop(null, new View.DragShadowBuilder(w), i, 0));
        v.setOnDragListener((w, e) -> {
            if (!(e.getLocalState() instanceof Integer)) return false;
            int from = (Integer) e.getLocalState();
            switch (e.getAction()) {
                case DragEvent.ACTION_DRAG_STARTED:
                    if (from == i) w.setAlpha(0.3f);
                    break;
                case DragEvent.ACTION_DRAG_ENTERED:
                    if (from != i) w.setBackgroundColor(Ui.LINE);
                    break;
                case DragEvent.ACTION_DRAG_EXITED:
                    w.setBackground(Ui.ripple());
                    break;
                case DragEvent.ACTION_DROP:
                    // The cells are rebuilt, so wait until this drag is over.
                    w.post(() -> move(from, i));
                    break;
                case DragEvent.ACTION_DRAG_ENDED:
                    w.setAlpha(1);
                    w.setBackground(Ui.ripple());
                    break;
            }
            return true;
        });
        // Dragging isn't possible with TalkBack, so its menu can move them too.
        v.setAccessibilityDelegate(new View.AccessibilityDelegate() {
            @Override
            public void onInitializeAccessibilityNodeInfo(View host, AccessibilityNodeInfo info) {
                super.onInitializeAccessibilityNodeInfo(host, info);
                if (i > 0) info.addAction(new AccessibilityAction(R.id.move_earlier, getString(R.string.move_earlier)));
                if (i < chosen.size() - 1) info.addAction(new AccessibilityAction(R.id.move_later, getString(R.string.move_later)));
            }

            @Override
            public boolean performAccessibilityAction(View host, int action, Bundle args) {
                if (action != R.id.move_earlier && action != R.id.move_later) return super.performAccessibilityAction(host, action, args);
                move(i, action == R.id.move_earlier ? i - 1 : i + 1);
                return true;
            }
        });
        return v;
    }

    /** Loaded away from the main thread and only for rows that get shown, so the list opens at once. */
    private void icon(ImageView v, String app) {
        v.setTag(app);
        Bitmap ready = icons.get(app);
        v.setImageBitmap(ready);
        if (ready != null) return;
        Hub.WORK.execute(() -> {
            Bitmap b = Apps.icon(this, app, dp(48));
            Hub.MAIN.post(() -> {
                if (b == null) return;
                icons.put(app, b);
                if (app.equals(v.getTag())) v.setImageBitmap(b);
            });
        });
    }

    // ---- all apps ----

    private final class Adapter extends BaseAdapter {
        @Override
        public int getCount() {
            return found.size();
        }

        @Override
        public App getItem(int i) {
            return found.get(i);
        }

        @Override
        public long getItemId(int i) {
            return i;
        }

        @Override
        public View getView(int i, View old, ViewGroup parent) {
            LinearLayout row = (LinearLayout) old;
            if (row == null) {
                row = new LinearLayout(AppsActivity.this);
                row.setGravity(Gravity.CENTER_VERTICAL);
                row.setPadding(dp(20), dp(8), dp(20), dp(8));
                row.addView(new ImageView(AppsActivity.this), new LinearLayout.LayoutParams(dp(40), dp(40)));
                TextView label = Ui.text(AppsActivity.this, "", 16, Ui.INK);
                label.setPadding(dp(16), 0, dp(16), 0);
                row.addView(label, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
                TextView mark = Ui.text(AppsActivity.this, "", 15, Ui.ACCENT);
                mark.setGravity(Gravity.CENTER);
                row.addView(mark, new LinearLayout.LayoutParams(dp(28), dp(28)));
            }
            App a = found.get(i);
            icon((ImageView) row.getChildAt(0), a.name);
            ((TextView) row.getChildAt(1)).setText(a.label);
            TextView mark = (TextView) row.getChildAt(2);
            int at = chosen.indexOf(a.name);
            // Its place in the island, so the order is clear while picking.
            mark.setText(at < 0 ? "" : String.valueOf(at + 1));
            mark.setTextColor(Ui.BACK);
            GradientDrawable circle = new GradientDrawable();
            circle.setShape(GradientDrawable.OVAL);
            if (at < 0) circle.setStroke(dp(2), ColorStateList.valueOf(0xFF5A5248));
            else circle.setColor(Ui.ACCENT);
            mark.setBackground(circle);
            row.setContentDescription(at < 0 ? a.label : getString(R.string.app_chosen, a.label, at + 1));
            return row;
        }
    }

    private int dp(float v) {
        return Ui.dp(this, v);
    }
}
