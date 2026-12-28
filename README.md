# Maze Island 2

An island around your Android phone's camera that opens into separate see-through blobs, rebuilt from scratch in Rust.
This branch shares no code with the Kotlin version on `main`.

![Open: music, quick controls, shortcuts, facts and notes, each in a blob of its own](docs/open.jpg)
![Closed with a song, and the side bar](docs/more.jpg)
![The low battery warning](docs/battery.jpg)
![The Spotify widget on the home screen](docs/widget.jpg)
![The order page, and the island after it](docs/order.jpg)
![The settings: tap the part of the island you want to change](docs/settings.jpg)

## What it does

- **Blobs:** open, the camera and the status bar stay free. Everything gets a blob of its own below them, and you can touch the app in between
- **Your order:** drag the blobs into the order you want, and switch off the ones you don't
- **Acrylic:** what's behind the blobs is really blurred. You choose how dark and how blurry, or plain black. Android turns blur off during Battery Saver; then they get darker instead
- **Music and video:** cover, colors from the cover, a wavy seek bar, lyrics, the player's own like button, swipe to skip
- **Live activities:** timers, stopwatches, calls with answer and decline, navigation, downloads. Closed, a second one gets a bubble
- **Quick controls:** brightness, volume, flashlight and its strength, Do Not Disturb, sound mode, rotation, and up to ten shortcuts to apps and websites, in color or gray, that you drag into order
- **Small facts:** weather, internet speed, memory, the next alarm, and how fast it's charging. Measured only while you look
- **Side bar:** a handle on the edge of the screen with quick buttons and your shortcuts
- **Messages:** read and reply in the island. Off by default, so Android's own pop-ups are used
- **Notes:** as many pages as you like, and a list of saved websites. Share a link or text from any app to save it. Hidden on the lock screen
- **Spotify widget:** made of the same blobs, with the player at the top or bottom. A big cover, like and shuffle, a bar you can tap to seek, what's next, and your playlists with their covers. Follows Spotify the moment something changes, and keeps the last song when it's closed. Without Spotify it follows any other player
- **Low battery:** at 20% in orange and at 10% and 5% in red, the screen around the camera fades to black with a battery ring around it. It shows the time left, and knows whether Battery Saver is on
- **Alerts:** charging, charged enough, Battery Saver, sound mode, headphones, airplane mode
- **Extras, off until you turn them on:** light around the edge for notifications, a warm screen for the evening, shake for the flashlight
- **Gestures:** tap or pull down to open, long press for the app, double tap for the flashlight (or something else)
- **Settings:** a drawing of the island. Tap the part you want to change. The app's colors come from your wallpaper
- Closed, it's black so it blends in with the camera: a pill or just a pinhole, lined up with the hole by itself. It can be acrylic too

It needs Android 11 or newer, and Android 12 for the blur.

It goes online for four things, and each can be turned off: icons and names of websites and playlists you add (from the site itself),
the weather (open-meteo.com gets the place you chose, or your time zone's city), and lyrics (lrclib.net gets the title and artist, from music apps only).

The blobs, the small facts and the side bar were inspired by [Droidtools](https://github.com/Velocity081/droidtools). No code was taken from it.

## Compared with the Kotlin version

Measured by `tools/phone_test.py` on the same Android 16 emulator, one after the other (28 December 2026).
The Kotlin app was its released build 44, which is a debug build; part of the gap comes from that.

| | Rust | Kotlin |
|---|---|---|
| Download | 4.5 MB | 13.1 MB |
| Memory, nothing showing | 19 MB | 60 MB |
| Memory, song playing | 20 MB | 63 MB |
| CPU, nothing showing | 0.07% of a core | 0.10% |
| CPU, song playing | 4.2% of a core | 7.3% |
| CPU to open and close it | 933 ms | 1213 ms |

An emulator draws without a graphics chip, so the CPU numbers on a phone are lower. Compare the columns, not the values.

## Not here yet

From the Kotlin version: the doorbell widget, YouTube inside the island, contacts and camera tabs, picture-in-picture,
Gemini's own look, and hiding Android's own pop-ups.

From Droidtools: automations, updates of apps from GitHub, screen recording, volume per app, the notification history,
and everything that needs Shizuku.

## Install

1. Install the APK. It has its own app id, so it sits next to the Kotlin version. Turn that one's accessibility service off, or you'll have two islands.
2. Open **Maze Island 2** and turn on **Island** and **Music, timers and calls**.
   If a switch is grayed out: *App info, the menu in the corner, Allow restricted settings*.
3. Use **Try it** in the app, and the **Fit** sliders to line it up with your camera.

## How it's built

```
crates/core    The engine: state, layout, springs, gestures, drawing. Plain Rust, no dependencies, runs anywhere.
crates/pictures  Website icons Android can't open: SVG and old .ico files.
crates/jni     The bridge to Java.
android/app    Android's side: the overlay windows, the blur behind them, notifications, media sessions, settings screen.
android/fake   Pretend music, clock, phone and chat apps for the emulator test.
```

Events and touches go into the engine. Out comes a list of drawing commands and how long to sleep. The Java view replays
the list on the GPU and does nothing until then. With nothing going on, it never wakes up.

Android only accepts Java classes as services, so a thin layer of Java has to stay.

To add a setting, add one line to `crates/core/src/settings.rs`; the settings screen builds itself from that table.

## Build

You need [Rust](https://rustup.rs), JDK 17, and the Android SDK with an NDK.

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo test                                     # the engine, no phone needed
cd android && ./gradlew :app:assembleRelease   # app/build/outputs/apk/release/app-release.apk
```

`python tools/preview.py out.png` draws every screen on your computer.

Icons are from [Material Symbols](https://fonts.google.com/icons) (Apache 2.0).
