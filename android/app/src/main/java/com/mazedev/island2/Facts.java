package com.mazedev.island2;

import android.app.ActivityManager;
import android.app.AlarmManager;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.net.NetworkCapabilities;
import android.net.TrafficStats;
import android.os.BatteryManager;
import android.os.SystemClock;
import android.provider.Settings;
import android.text.format.DateFormat;
import android.util.Log;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.UnsupportedEncodingException;
import java.net.URLEncoder;
import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import java.time.format.TextStyle;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

/** The small blobs: weather, internet speed, memory, the next alarm and charging. Measured only while they're on screen. */
final class Facts {
    private static final long WEATHER_AGE = 30 * 60_000;

    private final Context context;
    private boolean watching;
    private long received, sent, at, weatherAt;

    Facts(Context c) {
        context = c;
    }

    void start() {
        lastWeather();
        weather(false);
        alarm();
        memory();
        network();
        power();
    }

    void stop() {
        stopped = true;
        Hub.MAIN.removeCallbacks(again);
        Hub.MAIN.removeCallbacks(tick);
    }

    void watch(boolean on) {
        watching = on;
        Hub.MAIN.removeCallbacks(tick);
        if (!on) return;
        at = 0;
        weather(false);
        alarm();
        tick.run();
    }

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            if (!watching) return;
            network();
            memory();
            power();
            Hub.MAIN.postDelayed(this, 1000);
        }
    };

    private static boolean wanted(Context c, String key) {
        return Prefs.get(c, key) != 0;
    }

    private void network() {
        if (!wanted(context, "network")) return;
        long now = SystemClock.elapsedRealtime(), down = TrafficStats.getTotalRxBytes(), up = TrafficStats.getTotalTxBytes();
        double seconds = (now - at) / 1000.0;
        // The first look only sets the starting point.
        boolean first = at == 0 || seconds <= 0;
        ConnectivityManager net = context.getSystemService(ConnectivityManager.class);
        NetworkCapabilities can = net.getNetworkCapabilities(net.getActiveNetwork());
        boolean wifi = can != null && can.hasTransport(NetworkCapabilities.TRANSPORT_WIFI);
        String name = context.getString(can == null ? R.string.offline : wifi ? R.string.wifi : R.string.mobile);
        Hub.event(Native.INFO, name, Native.INFO_NETWORK, first ? 0 : Math.max(0, down - received) / seconds,
                first ? 0 : Math.max(0, up - sent) / seconds, wifi ? 1 : 0);
        received = down;
        sent = up;
        at = now;
    }

    private void memory() {
        if (!wanted(context, "memory")) return;
        ActivityManager.MemoryInfo m = new ActivityManager.MemoryInfo();
        context.getSystemService(ActivityManager.class).getMemoryInfo(m);
        double gb = 1 << 30;
        Hub.event(Native.INFO, "", Native.INFO_MEMORY, (m.totalMem - m.availMem) / gb, m.totalMem / gb);
    }

    void power() {
        if (!wanted(context, "power")) return;
        Intent i = context.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        if (i == null || i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) == 0) return;
        BatteryManager battery = context.getSystemService(BatteryManager.class);
        double amps = Math.abs(battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW)) / 1e6;
        // Some phones answer in thousandths instead of millionths.
        if (amps < 0.01) amps *= 1000;
        double volts = i.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0) / 1000.0;
        double left = Math.max(0, battery.computeChargeTimeRemaining()) / 60_000.0;
        Hub.event(Native.INFO, "", Native.INFO_POWER, amps * volts, i.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) / 10.0, left);
    }

    void alarm() {
        AlarmManager.AlarmClockInfo next = context.getSystemService(AlarmManager.class).getNextAlarmClock();
        if (next == null) {
            Hub.event(Native.INFO, "", Native.INFO_ALARM);
            return;
        }
        String time = DateFormat.getTimeFormat(context).format(new Date(next.getTriggerTime()));
        LocalDate day = Instant.ofEpochMilli(next.getTriggerTime()).atZone(ZoneId.systemDefault()).toLocalDate();
        LocalDate today = LocalDate.now();
        String when = day.equals(today) ? context.getString(R.string.today)
                : day.equals(today.plusDays(1)) ? context.getString(R.string.tomorrow)
                : day.getDayOfWeek().getDisplayName(TextStyle.FULL, Locale.getDefault());
        Hub.event(Native.INFO, time + Native.SEP + when, Native.INFO_ALARM, 1);
    }

    /** Opens what's behind one of them. */
    void open(int which) {
        switch (which) {
            case Native.INFO_WEATHER:
                weather(true);
                break;
            case Native.INFO_NETWORK:
                Apps.start(context, new Intent(Settings.Panel.ACTION_INTERNET_CONNECTIVITY));
                break;
            case Native.INFO_MEMORY:
                Apps.start(context, new Intent(Settings.ACTION_APPLICATION_SETTINGS));
                break;
            case Native.INFO_ALARM:
                AlarmManager.AlarmClockInfo next = context.getSystemService(AlarmManager.class).getNextAlarmClock();
                if (next != null) NotifyService.send(context, next.getShowIntent(), null);
                break;
            default:
                Apps.start(context, new Intent(Intent.ACTION_POWER_USAGE_SUMMARY));
        }
    }

    // ---- weather ----

    /** What was typed in the settings, or the city of the phone's time zone, which is close enough to start with. */
    static String place(Context c) {
        String own = Prefs.store(c).getString("place", "");
        if (!own.isEmpty()) return own;
        String zone = TimeZone.getDefault().getID();
        return zone.contains("/") ? zone.substring(zone.lastIndexOf('/') + 1).replace('_', ' ') : "Oslo";
    }

    static void setPlace(Context c, String place) {
        Prefs.store(c).edit().putString("place", place.trim()).remove("found").apply();
        if (Hub.island != null && Hub.island.facts != null) Hub.island.facts.weather(true);
    }

    void weather(boolean force) {
        long now = SystemClock.elapsedRealtime();
        if (!wanted(context, "weather") || !force && weatherAt != 0 && now - weatherAt < WEATHER_AGE) return;
        weatherAt = now;
        String place = place(context);
        Web.NET.execute(() -> {
            try {
                // "Oslo|59.91|10.75|NO": the place only has to be looked up once.
                SharedPreferences store = Prefs.store(context);
                String[] found = store.getString("found", "").split("\\|");
                if (found.length != 4 || !store.getString("foundFor", "").equals(place)) {
                    JSONObject first = new JSONObject(Web.get("https://geocoding-api.open-meteo.com/v1/search?count=1&language="
                            + Locale.getDefault().getLanguage() + "&name=" + encode(place), 100_000, false).text())
                            .getJSONArray("results").getJSONObject(0);
                    found = new String[]{first.getString("name").replace("|", ""), round(first.getDouble("latitude")), round(first.getDouble("longitude")),
                            first.optString("country_code")};
                    store.edit().putString("found", String.join("|", found)).putString("foundFor", place).apply();
                }
                JSONObject all = new JSONObject(Web.get("https://api.open-meteo.com/v1/forecast?latitude=" + found[1] + "&longitude=" + found[2]
                        + "&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1"
                        + (found[3].equals("US") ? "&temperature_unit=fahrenheit" : ""), 100_000, false).text());
                JSONObject current = all.getJSONObject("current"), daily = all.getJSONObject("daily");
                double sky = current.getInt("weather_code") + (current.optInt("is_day", 1) == 0 ? 100 : 0);
                double degrees = current.getDouble("temperature_2m");
                double high = daily.getJSONArray("temperature_2m_max").getDouble(0), low = daily.getJSONArray("temperature_2m_min").getDouble(0);
                String name = found[0];
                Log.i("MazeIsland", "weather: sky " + sky + ", " + degrees);
                Prefs.store(context).edit().putString("weatherWas", System.currentTimeMillis() + "|" + place.replace("|", "") + "|" + name + "|"
                        + sky + "|" + degrees + "|" + high + "|" + low).apply();
                Hub.MAIN.post(() -> {
                    misses = 0;
                    Hub.event(Native.INFO, name, Native.INFO_WEATHER, sky, degrees, high, low);
                });
            } catch (JSONException | RuntimeException e) {
                Log.i("MazeIsland", "weather: none, " + e);
                // Offline or an unknown place. A few more tries by itself, then only when someone looks.
                Hub.MAIN.post(() -> {
                    weatherAt = SystemClock.elapsedRealtime() - WEATHER_AGE + 10_000;
                    Hub.MAIN.removeCallbacks(again);
                    if (misses < 4 && !stopped) Hub.MAIN.postDelayed(again, 12_000L << 2 * misses++);
                });
            }
        });
    }

    private int misses;
    private boolean stopped;
    private final Runnable again = () -> weather(false);

    /** What it was a while ago, until there's an answer. After a restart the phone often isn't online yet. */
    private void lastWeather() {
        if (!wanted(context, "weather")) return;
        String[] was = Prefs.store(context).getString("weatherWas", "").split("\\|");
        if (was.length != 7 || !was[1].equals(place(context).replace("|", ""))) return;
        if (Math.abs(System.currentTimeMillis() - Long.parseLong(was[0])) > 3 * 60 * 60_000) return;
        Hub.event(Native.INFO, was[2], Native.INFO_WEATHER, Double.parseDouble(was[3]), Double.parseDouble(was[4]),
                Double.parseDouble(was[5]), Double.parseDouble(was[6]));
    }

    static String encode(String s) {
        try {
            return URLEncoder.encode(s, "UTF-8");
        } catch (UnsupportedEncodingException e) {
            throw new IllegalStateException(e);
        }
    }

    /** About a kilometre: close enough for weather, and nobody's address. */
    private static String round(double degrees) {
        return String.format(Locale.ROOT, "%.2f", degrees);
    }
}
