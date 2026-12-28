package com.mazedev.island2;

import android.app.AlarmManager;
import android.app.KeyguardManager;
import android.app.NotificationManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.database.ContentObserver;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraManager;
import android.media.AudioDeviceCallback;
import android.media.AudioDeviceInfo;
import android.media.AudioManager;
import android.net.Uri;
import android.os.BatteryManager;
import android.os.Build;
import android.os.PowerManager;
import android.provider.Settings;
import android.text.format.DateFormat;

import java.time.Duration;
import java.util.Date;

/** The phone's own state: battery, sound, brightness, torch and so on. Tells the engine about changes and applies its wishes. */
final class Phone {
    private static final String VOLUME_CHANGED = "android.media.VOLUME_CHANGED_ACTION";

    private final Context context;
    private final AudioManager audio;
    private final CameraManager camera;
    private final NotificationManager notifications;
    private final PowerManager power;
    private String torch;
    private int torchMax = 1;
    private int ringer = -1, dnd = -1, battery = -1, charging = -1, saver = -1;
    private boolean devicesKnown;

    Phone(Context c) {
        context = c;
        audio = c.getSystemService(AudioManager.class);
        camera = c.getSystemService(CameraManager.class);
        notifications = c.getSystemService(NotificationManager.class);
        power = c.getSystemService(PowerManager.class);
    }

    void start() {
        IntentFilter f = new IntentFilter();
        f.addAction(Intent.ACTION_SCREEN_ON);
        f.addAction(Intent.ACTION_SCREEN_OFF);
        f.addAction(Intent.ACTION_USER_PRESENT);
        f.addAction(Intent.ACTION_BATTERY_CHANGED);
        f.addAction(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED);
        f.addAction(Intent.ACTION_TIME_TICK);
        f.addAction(Intent.ACTION_TIME_CHANGED);
        f.addAction(Intent.ACTION_TIMEZONE_CHANGED);
        f.addAction(AudioManager.RINGER_MODE_CHANGED_ACTION);
        f.addAction(NotificationManager.ACTION_INTERRUPTION_FILTER_CHANGED);
        f.addAction(VOLUME_CHANGED);
        f.addAction(Intent.ACTION_AIRPLANE_MODE_CHANGED);
        f.addAction(AlarmManager.ACTION_NEXT_ALARM_CLOCK_CHANGED);
        if (Build.VERSION.SDK_INT >= 33) context.registerReceiver(receiver, f, Context.RECEIVER_NOT_EXPORTED);
        else context.registerReceiver(receiver, f);
        context.getContentResolver().registerContentObserver(Settings.System.CONTENT_URI, true, settings);
        audio.registerAudioDeviceCallback(devices, Hub.MAIN);
        findTorch();
        camera.registerTorchCallback(torchState, Hub.MAIN);
        state(Native.SCREEN_ON, power.isInteractive() ? 1 : 0);
        sendClock();
        sendVolume();
        sendSettings();
        sendSound();
        sendSaver();
    }

    void stop() {
        context.unregisterReceiver(receiver);
        context.getContentResolver().unregisterContentObserver(settings);
        audio.unregisterAudioDeviceCallback(devices);
        camera.unregisterTorchCallback(torchState);
    }

    private static void state(int which, double value) {
        Hub.event(Native.STATE, "", which, value);
    }

    private final BroadcastReceiver receiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context c, Intent i) {
            switch (String.valueOf(i.getAction())) {
                case Intent.ACTION_SCREEN_OFF:
                    state(Native.SCREEN_ON, 0);
                    if (Hub.island != null) Hub.island.screen(false);
                    break;
                case Intent.ACTION_SCREEN_ON:
                    sendClock();
                    sendLock();
                    state(Native.SCREEN_ON, 1);
                    if (Hub.island != null) Hub.island.screen(true);
                    NotifyService.reconnect(c);
                    // Icons that couldn't be fetched last time, and the widget's bar, which rests in the dark.
                    Apps.wantIcons(c);
                    Notes.get(c).wantIcons();
                    break;
                case Intent.ACTION_USER_PRESENT:
                    // Means unlocked. Asking now can still say it's locked, and nothing would correct that later.
                    state(Native.LOCKED, 0);
                    break;
                case Intent.ACTION_BATTERY_CHANGED:
                    sendBattery(i);
                    break;
                case PowerManager.ACTION_POWER_SAVE_MODE_CHANGED:
                    sendSaver();
                    break;
                case Intent.ACTION_AIRPLANE_MODE_CHANGED:
                    alert(Native.ALERT_PLANE, i.getBooleanExtra("state", false) ? 1 : 0, R.string.airplane);
                    break;
                case AlarmManager.ACTION_NEXT_ALARM_CLOCK_CHANGED:
                    if (Hub.island != null && Hub.island.facts != null) Hub.island.facts.alarm();
                    break;
                case VOLUME_CHANGED:
                    sendVolume();
                    break;
                case AudioManager.RINGER_MODE_CHANGED_ACTION:
                case NotificationManager.ACTION_INTERRUPTION_FILTER_CHANGED:
                    sendSound();
                    break;
                default:
                    sendClock();
            }
        }
    };

    void sendLock() {
        state(Native.LOCKED, context.getSystemService(KeyguardManager.class).isKeyguardLocked() ? 1 : 0);
    }

    private void sendClock() {
        Hub.event(Native.CLOCK, DateFormat.getTimeFormat(context).format(new Date()));
    }

    private void sendBattery(Intent i) {
        int level = i.getIntExtra(BatteryManager.EXTRA_LEVEL, 0) * 100 / Math.max(1, i.getIntExtra(BatteryManager.EXTRA_SCALE, 100));
        int plugged = i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0 ? 1 : 0;
        // Charging first: the engine warns about a low level only when it's on battery.
        if (plugged != charging) state(Native.CHARGING, plugged);
        if (level != battery) {
            if (level <= 21) state(Native.TIME_LEFT, plugged == 1 ? 0 : minutesLeft());
            state(Native.BATTERY, level);
        }
        // Known in advance, so it doesn't have to join a stack that's already open.
        if (plugged == 1 && Hub.island != null && Hub.island.facts != null) Hub.island.facts.power();
        if (charging == 0 && plugged == 1) alert(Native.ALERT_CHARGING, level, R.string.charging);
        battery = level;
        charging = plugged;
    }

    /** Android's own guess, the one Pixels show in the battery settings. 0 when it has none yet. */
    private long minutesLeft() {
        if (Build.VERSION.SDK_INT < 31) return 0;
        Duration left = power.getBatteryDischargePrediction();
        return left == null ? 0 : left.toMinutes();
    }

    /** Extreme Battery Saver runs on top of the normal one, so this covers both. */
    private void sendSaver() {
        int on = power.isPowerSaveMode() ? 1 : 0;
        if (on == saver) return;
        if (saver >= 0) alert(Native.ALERT_SAVER, on, R.string.battery_saver);
        saver = on;
        state(Native.SAVER, on);
    }

    private void alert(int kind, int value, int label) {
        Hub.event(Native.ALERT, context.getString(label), kind, value);
    }

    private void sendVolume() {
        double max = Math.max(1, audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC));
        state(Native.VOLUME, audio.getStreamVolume(AudioManager.STREAM_MUSIC) / max);
    }

    private void sendSound() {
        int mode = audio.getRingerMode(); // 0 silent, 1 vibrate, 2 sound, same as the engine
        int quiet = notifications.getCurrentInterruptionFilter() > NotificationManager.INTERRUPTION_FILTER_ALL ? 1 : 0;
        if (dnd >= 0 && quiet != dnd) alert(Native.ALERT_DND, quiet, R.string.dnd);
        // Do Not Disturb changes the ringer too on many phones; one alert is enough.
        else if (ringer >= 0 && mode != ringer) {
            alert(Native.ALERT_RINGER, mode, mode == 0 ? R.string.silent : mode == 1 ? R.string.vibrate : R.string.sound_on);
        }
        ringer = mode;
        dnd = quiet;
        state(Native.RINGER, mode);
        state(Native.DND, quiet);
    }

    // ---- brightness and rotation ----

    private final ContentObserver settings = new ContentObserver(Hub.MAIN) {
        @Override
        public void onChange(boolean self, Uri uri) {
            String name = uri == null ? "" : String.valueOf(uri.getLastPathSegment());
            if (name.equals(Settings.System.SCREEN_BRIGHTNESS) || name.equals(Settings.System.ACCELEROMETER_ROTATION)) sendSettings();
        }
    };

    private void sendSettings() {
        int level = Settings.System.getInt(context.getContentResolver(), Settings.System.SCREEN_BRIGHTNESS, 128);
        // Eyes notice dark steps more than bright ones, so the slider is a curve.
        state(Native.BRIGHTNESS, Math.sqrt(Math.min(1, Math.max(0, (level - 1) / 254.0))));
        state(Native.ROTATE, Settings.System.getInt(context.getContentResolver(), Settings.System.ACCELEROMETER_ROTATION, 0));
    }

    // ---- headphones ----

    private final AudioDeviceCallback devices = new AudioDeviceCallback() {
        @Override
        public void onAudioDevicesAdded(AudioDeviceInfo[] added) {
            // The first call lists what was already there.
            if (!devicesKnown) {
                devicesKnown = true;
                return;
            }
            for (AudioDeviceInfo d : added) {
                int t = d.getType();
                boolean wireless = t == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP || t == AudioDeviceInfo.TYPE_BLE_HEADSET;
                boolean wired = t == AudioDeviceInfo.TYPE_WIRED_HEADPHONES || t == AudioDeviceInfo.TYPE_WIRED_HEADSET
                        || t == AudioDeviceInfo.TYPE_USB_HEADSET;
                if (!d.isSink() || !(wireless || wired)) continue;
                String name = wireless && d.getProductName() != null ? d.getProductName().toString() : "";
                Hub.event(Native.ALERT, name.isEmpty() ? context.getString(R.string.headphones) : name, Native.ALERT_HEADPHONES, 0);
                return;
            }
        }
    };

    // ---- torch ----

    private void findTorch() {
        try {
            for (String id : camera.getCameraIdList()) {
                CameraCharacteristics c = camera.getCameraCharacteristics(id);
                if (!Boolean.TRUE.equals(c.get(CameraCharacteristics.FLASH_INFO_AVAILABLE))) continue;
                torch = id;
                if (Build.VERSION.SDK_INT >= 33) {
                    Integer max = c.get(CameraCharacteristics.FLASH_INFO_STRENGTH_MAXIMUM_LEVEL);
                    torchMax = max == null ? 1 : max;
                }
                break;
            }
        } catch (CameraAccessException | RuntimeException e) {
            torch = null;
        }
        state(Native.TORCH_DIMS, torchMax > 1 ? 1 : 0);
    }

    private final CameraManager.TorchCallback torchState = new CameraManager.TorchCallback() {
        @Override
        public void onTorchModeChanged(String id, boolean on) {
            if (!id.equals(torch)) return;
            lit = on;
            double level = on ? 1 : 0;
            if (on && torchMax > 1 && Build.VERSION.SDK_INT >= 33) {
                try {
                    level = camera.getTorchStrengthLevel(id) / (double) torchMax;
                } catch (CameraAccessException | RuntimeException ignored) {
                    // Keep "fully on".
                }
            }
            state(Native.TORCH, level);
        }

        @Override
        public void onTorchStrengthLevelChanged(String id, int level) {
            if (id.equals(torch)) state(Native.TORCH, level / (double) torchMax);
        }
    };

    // ---- what the engine asks for ----

    void set(int code, float value) {
        try {
            switch (code) {
                case Native.DO_BRIGHTNESS:
                    if (canWrite()) put(Settings.System.SCREEN_BRIGHTNESS, 1 + Math.round(value * value * 254));
                    break;
                case Native.DO_ROTATE:
                    if (canWrite()) put(Settings.System.ACCELEROMETER_ROTATION, value != 0 ? 1 : 0);
                    break;
                case Native.DO_VOLUME:
                    int max = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
                    int step = Math.round(value * max);
                    if (step != audio.getStreamVolume(AudioManager.STREAM_MUSIC)) audio.setStreamVolume(AudioManager.STREAM_MUSIC, step, 0);
                    break;
                case Native.DO_TORCH:
                    setTorch(value);
                    break;
                case Native.DO_DND:
                    if (canQuiet()) {
                        notifications.setInterruptionFilter(value != 0
                                ? NotificationManager.INTERRUPTION_FILTER_PRIORITY : NotificationManager.INTERRUPTION_FILTER_ALL);
                    }
                    break;
                case Native.DO_RINGER:
                    // Silent counts as Do Not Disturb to Android and needs the same permission.
                    if (canQuiet()) audio.setRingerMode(Math.round(value));
                    break;
            }
        } catch (CameraAccessException | RuntimeException e) {
            // Refused by the phone (camera in use, managed device): show the real state again.
            sendSettings();
            sendSound();
            if (code == Native.DO_TORCH) state(Native.TORCH, 0);
        }
    }

    private boolean lit;

    void toggleTorch() {
        set(Native.DO_TORCH, lit ? 0 : 1);
    }

    private void setTorch(float value) throws CameraAccessException {
        if (torch == null) {
            state(Native.TORCH, 0);
        } else if (value > 0 && torchMax > 1 && Build.VERSION.SDK_INT >= 33) {
            camera.turnOnTorchWithStrengthLevel(torch, Math.max(1, Math.round(value * torchMax)));
        } else {
            camera.setTorchMode(torch, value > 0);
        }
    }

    private void put(String name, int value) {
        Settings.System.putInt(context.getContentResolver(), name, value);
    }

    private boolean canWrite() {
        return Settings.System.canWrite(context)
                || ask(new Intent(Settings.ACTION_MANAGE_WRITE_SETTINGS, Uri.parse("package:" + context.getPackageName())));
    }

    private boolean canQuiet() {
        return notifications.isNotificationPolicyAccessGranted() || ask(new Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS));
    }

    /** Opens the permission screen, and says no for now. */
    private boolean ask(Intent i) {
        Hub.event(Native.CLOSE, "");
        Apps.start(context, i);
        sendSettings();
        return false;
    }
}
