package com.mazedev.island2;

import android.graphics.Bitmap;
import android.os.Handler;
import android.os.Looper;

import java.util.HashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Connects the parts. Android creates the two services separately and in any order, so either may be missing. */
final class Hub {
    static final Handler MAIN = new Handler(Looper.getMainLooper());
    /** Picture work only. */
    static final ExecutorService WORK = Executors.newSingleThreadExecutor(r -> new Thread(r, "pictures"));

    static IslandService island;
    static NotifyService notify;

    private static final HashMap<String, Integer> keys = new HashMap<>();
    private static int lastKey = 100;

    /** A small number for each notification or player. Pictures use {@code key * 4 + 1..3}. */
    static int key(String name) {
        Integer k = keys.get(name);
        if (k == null) keys.put(name, k = ++lastKey);
        return k;
    }

    static void forget(String name) {
        keys.remove(name);
    }

    static void event(int kind, String text, double... nums) {
        if (island != null && island.view != null) island.view.event(kind, text, nums);
    }

    static void picture(int id, Bitmap b) {
        if (island != null && island.view != null) island.view.picture(id, b);
    }

    private Hub() {}
}
