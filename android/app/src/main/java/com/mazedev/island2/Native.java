package com.mazedev.island2;

/** The Rust engine. Numbers here match crates/core/src/model.rs. Everything but {@link #art} runs on the main thread. */
final class Native {
    static {
        System.loadLibrary("maze");
    }

    /** {@code bar}: the side bar instead of the island. */
    static native long create(boolean bar);

    static native void destroy(long engine);

    static native void event(long engine, double now, int kind, String text, double[] nums);

    static native void touch(long engine, double now, int action, float x, float y);

    /** Fills {@code out} with the next display list and returns its length, or the size it needs as a negative number. */
    static native int frame(long engine, double now, int[] out);

    static native int read(long engine, int[] out);

    static native String schema();

    /** A web page's title, then the addresses of its icons, best first, one per line. */
    static native String page(String html);

    /** What a page says about itself for previews, such as {@code og:image}. */
    static native String meta(String html, String name);

    /** Where a page's {@code <link rel="...">} points. */
    static native String link(String html, String rel);

    /**
     * Decodes SVG and old .ico files, which Android can't. Returns width, height and pixels, or 0, start and end of a PNG
     * inside the data, or null.
     */
    static native int[] icon(byte[] data, int size);

    /** Blurs the pixels in place and returns the picture's accent colour. */
    static native int art(int[] pixels, int width, int height);

    // Events in.
    static final int SCREEN = 0, SETTING = 1, STATE = 2, CLOCK = 3, MEDIA = 4, MEDIA_GONE = 5, ACTIVITY = 6,
            ACTIVITY_GONE = 7, NOTE = 8, NOTE_GONE = 9, ALERT = 10, APPS = 11, CLOSE = 12, OPEN = 13,
            PAD = 14, SITE = 15, EDIT_DONE = 16, LYRICS = 17, INFO = 18, ORDER = 19;

    // First number of INFO.
    static final int INFO_WEATHER = 0, INFO_NETWORK = 1, INFO_MEMORY = 2, INFO_ALARM = 3, INFO_POWER = 4;

    // First number of STATE.
    static final int BRIGHTNESS = 0, VOLUME = 1, TORCH = 2, TORCH_DIMS = 3, DND = 4, RINGER = 5, ROTATE = 6,
            BATTERY = 7, CHARGING = 8, SCREEN_ON = 9, LOCKED = 10, LANDSCAPE = 11,
            SAVER = 12, TIME_LEFT = 13, KEYBOARD = 14, BLUR = 15;

    // First number of ALERT.
    static final int ALERT_CHARGING = 0, ALERT_RINGER = 2, ALERT_DND = 3, ALERT_HEADPHONES = 4,
            ALERT_SAVER = 5, ALERT_PLANE = 6;

    // Second number of ACTIVITY.
    static final int TIMER = 0, STOPWATCH = 1, CALL = 2, RINGING = 3, NAVIGATION = 4, PROGRESS = 5;

    // Actions out.
    static final int DO_MEDIA_TOGGLE = 1, DO_MEDIA_NEXT = 2, DO_MEDIA_PREV = 3, DO_MEDIA_SEEK = 4, DO_MEDIA_OPEN = 5,
            DO_ACTIVITY_OPEN = 6, DO_ACTIVITY_ACTION = 7, DO_NOTE_OPEN = 8, DO_NOTE_ACTION = 9, DO_NOTE_SEND = 10,
            DO_NOTE_DISMISS = 11, DO_BRIGHTNESS = 12, DO_VOLUME = 13, DO_TORCH = 14, DO_DND = 15, DO_RINGER = 16,
            DO_ROTATE = 17, DO_APP = 18, DO_SETTINGS = 19, DO_GESTURE = 20, DO_HAPTIC = 21, DO_SAVER = 22,
            DO_PAD_GO = 23, DO_PAD_NEW = 24, DO_PAD_DELETE = 25, DO_PAD_FULL = 26, DO_SITE_OPEN = 27, DO_SITE_ADD = 28,
            DO_MEDIA_LIKE = 29, DO_WATCH = 30, DO_INFO_OPEN = 31, DO_BAR = 32;

    // Keys of DO_BAR.
    static final int BAR_SCREENSHOT = 0, BAR_WIFI = 1, BAR_DATA = 2, BAR_LOCK = 3, BAR_POWER = 4, BAR_SETTINGS = 5;

    /** Joins the texts of one event. */
    static final String SEP = "\u001f";

    private Native() {}
}
