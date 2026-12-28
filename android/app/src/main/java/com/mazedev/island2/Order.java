package com.mazedev.island2;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.os.Bundle;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** The list where the sections of the island are dragged into order, by the handle or by holding a row. */
final class Order {
    private final Activity a;
    private final Form f;
    private final LinearLayout rows;
    private final ScrollView scroll;
    private final List<String> order;
    /** All rows are equally tall, so where one belongs follows from how far it was dragged. */
    private final int slot;

    private View dragged;
    private int index;
    /** Where the dragged row's top is when the finger is at zero, both from the top of the whole list. */
    private float hold, finger;

    Order(Activity a, Form f) {
        this.a = a;
        this.f = f;
        rows = f.current();
        rows.setClipChildren(false);
        f.list.setClipChildren(false);
        scroll = (ScrollView) f.list.getParent();
        order = new ArrayList<>(Prefs.order(a));
        slot = f.dp(64) + f.dp(2);
        for (String key : order) f.add(row(key), null);
        for (int i = 0; i < rows.getChildCount(); i++) rows.getChildAt(i).getLayoutParams().height = f.dp(64);
    }

    static boolean small(String key) {
        return key.equals("weather") || key.equals("alarm") || key.equals("network") || key.equals("memory") || key.equals("power");
    }

    static int icon(String key) {
        switch (key) {
            case "activities": return R.drawable.ic_timer;
            case "media": return R.drawable.ic_music;
            case "controls": return R.drawable.ic_controls;
            case "shortcuts": return R.drawable.ic_widget;
            case "notebook": return R.drawable.ic_note;
            case "weather": return R.drawable.ic_sun;
            case "alarm": return R.drawable.ic_alarm;
            case "network": return R.drawable.ic_wifi;
            case "memory": return R.drawable.ic_memory;
            default: return R.drawable.ic_bolt;
        }
    }

    private String name(String key) {
        switch (key) {
            case "activities": return a.getString(R.string.order_activities);
            case "media": return a.getString(R.string.page_music);
            case "controls": return a.getString(R.string.page_controls);
            case "shortcuts": return a.getString(R.string.shortcuts);
            case "notebook": return a.getString(R.string.notes);
            default: return Prefs.spec(key).label;
        }
    }

    /** Why it isn't always there. 0 when it is. */
    private int when(String key) {
        switch (key) {
            case "activities": return R.string.when_activities;
            case "media": return Hub.notify == null ? R.string.when_no_access : R.string.when_media;
            case "shortcuts": return Apps.chosen(a).isEmpty() ? R.string.when_shortcuts : 0;
            case "notebook": return R.string.when_notes;
            case "alarm": return R.string.when_alarm;
            case "power": return R.string.when_power;
            default: return 0;
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    private View row(String key) {
        String name = name(key);
        LinearLayout row = new LinearLayout(a);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(f.dp(20), 0, f.dp(4), 0);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(f.dp(24), f.dp(24));
        p.rightMargin = f.dp(18);
        row.addView(Ui.icon(a, icon(key), Ui.ACCENT), p);
        TextView words = Ui.text(a, name, 17, Ui.INK);
        words.setSingleLine(true);
        LinearLayout text = new LinearLayout(a);
        text.setOrientation(LinearLayout.VERTICAL);
        text.addView(words);
        if (when(key) != 0) {
            TextView hint = Ui.text(a, a.getString(when(key)), 13, Ui.DIM);
            hint.setSingleLine(true);
            hint.setEllipsize(TextUtils.TruncateAt.END);
            text.addView(hint);
        }
        row.addView(text, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1));
        Switch on = Ui.toggle(a);
        on.setChecked(Prefs.get(a, key) != 0);
        on.setContentDescription(name);
        on.setOnCheckedChangeListener((v, now) -> Prefs.set(a, Prefs.spec(key), now ? 1 : 0));
        row.addView(on);
        ImageView handle = Ui.icon(a, R.drawable.ic_drag, Ui.DIM);
        handle.setContentDescription(a.getString(R.string.order_move, name));
        row.addView(handle, new LinearLayout.LayoutParams(f.dp(52), f.dp(64)));

        handle.setOnTouchListener((v, e) -> {
            if (e.getActionMasked() == MotionEvent.ACTION_DOWN) {
                finger = e.getRawY();
                start(row);
            }
            return follow(e);
        });
        row.setOnClickListener(v -> on.toggle());
        row.setOnTouchListener((v, e) -> {
            if (dragged == null) finger = e.getRawY();
            return dragged == row && follow(e);
        });
        row.setOnLongClickListener(v -> {
            start(row);
            return true;
        });
        // Without dragging, for TalkBack.
        handle.setAccessibilityDelegate(new View.AccessibilityDelegate() {
            @Override
            public void onInitializeAccessibilityNodeInfo(View v, AccessibilityNodeInfo info) {
                super.onInitializeAccessibilityNodeInfo(v, info);
                int at = rows.indexOfChild(row);
                if (at > 0) info.addAction(new AccessibilityNodeInfo.AccessibilityAction(R.id.move_earlier, a.getString(R.string.move_earlier)));
                if (at < order.size() - 1) info.addAction(new AccessibilityNodeInfo.AccessibilityAction(R.id.move_later, a.getString(R.string.move_later)));
            }

            @Override
            public boolean performAccessibilityAction(View v, int action, Bundle args) {
                if (action != R.id.move_earlier && action != R.id.move_later) return super.performAccessibilityAction(v, action, args);
                int at = rows.indexOfChild(row), to = at + (action == R.id.move_earlier ? -1 : 1);
                if (to < 0 || to >= order.size()) return false;
                swap(at, to);
                save();
                return true;
            }
        });
        return row;
    }

    private void start(View row) {
        if (dragged != null) return;
        dragged = row;
        index = rows.indexOfChild(row);
        hold = index * slot - finger - scroll.getScrollY();
        scroll.requestDisallowInterceptTouchEvent(true);
        row.setPressed(false);
        row.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
        row.animate().cancel();
        row.animate().translationZ(f.dp(8)).scaleX(1.02f).scaleY(1.02f).setDuration(120);
        scroll.postOnAnimation(edge);
    }

    private boolean follow(MotionEvent e) {
        if (dragged == null) return true;
        finger = e.getRawY();
        int what = e.getActionMasked();
        if (what == MotionEvent.ACTION_UP || what == MotionEvent.ACTION_CANCEL) stop();
        else place();
        return true;
    }

    private void place() {
        float top = Math.max(0, Math.min((order.size() - 1) * slot, hold + finger + scroll.getScrollY()));
        int to = Math.round(top / slot);
        while (index != to) {
            int next = index + (to > index ? 1 : -1);
            swap(index, next);
            index = next;
            dragged.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK);
        }
        dragged.setTranslationY(top - index * slot);
    }

    /** The other one is taken out and put back, so that the row under the finger keeps its touch. */
    private void swap(int at, int to) {
        boolean down = to > at;
        View other = rows.getChildAt(dragged == null ? at : to);
        rows.removeView(other);
        rows.addView(other, dragged == null ? to : at);
        order.add(to, order.remove(at));
        if (dragged != null) {
            other.setTranslationY(other.getTranslationY() + (down ? slot : -slot));
            other.animate().translationY(0).setDuration(160);
        }
        f.refresh(false);
    }

    private void stop() {
        View row = dragged;
        dragged = null;
        scroll.removeCallbacks(edge);
        row.animate().translationY(0).translationZ(0).scaleX(1).scaleY(1).setDuration(160);
        save();
    }

    private void save() {
        if (!order.equals(Prefs.order(a))) Prefs.setOrder(a, order);
    }

    /** Scrolls while a row is held near the top or bottom of the screen. */
    private final Runnable edge = new Runnable() {
        @Override
        public void run() {
            if (dragged == null) return;
            int[] at = new int[2];
            scroll.getLocationOnScreen(at);
            float y = finger - at[1], zone = f.dp(88);
            float by = y < zone ? y - zone : Math.max(0, y - (scroll.getHeight() - zone));
            int before = scroll.getScrollY();
            if (by != 0) scroll.scrollBy(0, Math.round(by / 8));
            if (scroll.getScrollY() != before) place();
            scroll.postOnAnimation(this);
        }
    };
}
