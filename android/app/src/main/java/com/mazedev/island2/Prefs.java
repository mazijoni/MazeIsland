package com.mazedev.island2;

import android.content.Context;
import android.content.SharedPreferences;

import java.util.ArrayList;
import java.util.List;

/** Saved settings. What exists, and the defaults, come from the engine's table (crates/core/src/settings.rs). */
final class Prefs {
    static final class Spec {
        int index;
        String section, key, label, hint, type, unit = "";
        float value, min, max, step;
        String[] choices = {};
    }

    private static List<Spec> specs;

    static List<Spec> specs() {
        if (specs != null) return specs;
        List<Spec> all = new ArrayList<>();
        for (String line : Native.schema().split("\n")) {
            String[] f = line.split("\t", -1);
            Spec s = new Spec();
            s.index = all.size();
            s.section = f[0];
            s.key = f[1];
            s.label = f[2];
            s.hint = f[3];
            s.type = f[4];
            s.value = Float.parseFloat(f[5]);
            if (s.type.equals("slider")) {
                s.min = Float.parseFloat(f[6]);
                s.max = Float.parseFloat(f[7]);
                s.step = Float.parseFloat(f[8]);
                s.unit = f[9];
            } else if (s.type.equals("choice")) {
                s.choices = f[6].split("\\|");
            }
            all.add(s);
        }
        return specs = all;
    }

    static SharedPreferences store(Context c) {
        return c.getSharedPreferences("settings", Context.MODE_PRIVATE);
    }

    static float get(Context c, Spec s) {
        return store(c).getFloat(s.key, s.value);
    }

    static Spec spec(String key) {
        for (Spec s : specs()) if (s.key.equals(key)) return s;
        throw new IllegalArgumentException(key);
    }

    static float get(Context c, String key) {
        return get(c, spec(key));
    }

    static void set(Context c, Spec s, float value) {
        store(c).edit().putFloat(s.key, value).apply();
        Hub.event(Native.SETTING, "", s.index, value);
        if (Hub.island != null) Hub.island.settingChanged();
    }

    static void sendAll(Context c) {
        for (Spec s : specs()) Hub.event(Native.SETTING, "", s.index, get(c, s));
    }

    private Prefs() {}
}
