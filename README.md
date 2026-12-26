# Maze Island 2

An iPhone-style island around your Android phone's camera, rebuilt from scratch in Rust.
This branch shares no code with the Kotlin version on `main`.

![The player and the quick controls](docs/cards.jpg)
![A timer and an incoming call](docs/live.jpg)
![Closed as a pinhole over a corner camera, and with a song](docs/pinhole.jpg)
![The low battery warning, and gray shortcuts](docs/battery.jpg)
![The notes tab: a page, and saved websites](docs/notes.jpg)
![The Spotify widget on the home screen](docs/widget.jpg)

## What it does

- **Music and video:** cover, colors from the cover, a wavy seek bar, swipe to skip, one page per player
- **Live activities:** timers, stopwatches, calls with answer and decline, navigation, downloads. Two at once: the second gets a bubble
- **Quick controls:** brightness, volume, flashlight (with dimming on Android 13+), Do Not Disturb, sound mode, rotation, and up to ten shortcuts to apps and websites, in color or gray, that you drag into order
- **Messages:** read and reply in the island. Off by default, so Android's own pop-ups are used
- **Notes:** a tab to write in, with as many pages as you like, and a list of saved websites. Share a link or text from any app to save it. The full list is in the app. Hidden on the lock screen
- **Spotify widget:** a big cover, like and shuffle, a bar you can tap to seek, what's next, and your playlists with their covers. Follows Spotify the moment something changes, and keeps the last song when it's closed. Without Spotify it follows any other player
- **Low battery:** at 20% in orange and at 10% and 5% in red, the screen around the camera fades to black with a battery ring around it. It shows the time left, and knows whether Battery Saver is on
- **Alerts:** charging, Battery Saver, sound mode, headphones
- **Gestures:** tap or pull down to open, long press for the app, double tap for the flashlight (or something else)
- Closed, it can be a pill or just a pinhole over the camera, and it lines itself up with the camera hole
- Position, size, bounce and more in the app's settings

It needs Android 11 or newer. It only goes online for the icons and names of websites and playlists you add, and asks the site itself.

## Compared with the Kotlin version

Measured by `tools/phone_test.py` on the same Android 16 emulator, one after the other (26 December 2026).
The Kotlin app was its released build 44, which is a debug build; part of the gap comes from that.

| | Rust | Kotlin |
|---|---|---|
| Download | 4.3 MB | 13.1 MB |
| Memory, nothing showing | 15 MB | 60 MB |
| Memory, song playing | 16 MB | 63 MB |
| CPU, nothing showing | 0.03% of a core | 0.10% |
| CPU, song playing | 2.6% of a core | 5.9% |
| CPU to open and close it | 900 ms | 963 ms |

An emulator draws without a graphics chip, so the CPU numbers on a phone are lower. Compare the columns, not the values.

## Not here yet

The doorbell widget, YouTube inside the island, the weather, contacts and camera tabs,
picture-in-picture, Gemini's own look, the choice of status bar icon styles, and hiding Android's own pop-ups.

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
android/app    Android's side: the overlay window, notifications, media sessions, settings screen.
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
