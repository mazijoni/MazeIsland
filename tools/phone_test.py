#!/usr/bin/env python3
"""Drives the installed app on an emulator like a person would, checks what happens, and measures it against the Kotlin version.

Expects MazeIsland2.apk, fake.apk and (optionally) old.apk in the current folder. Results land in shots/.
"""
import os, re, subprocess, sys, time

NEW = dict(package="com.mazedev.island2", island="com.mazedev.island2.IslandService", notify="com.mazedev.island2.NotifyService")
OLD = dict(package="com.mazedev.island", island="com.mazedev.island.island.IslandService", notify="com.mazedev.island.media.MediaListenerService")
os.makedirs("shots", exist_ok=True)
report, failed = [], []


def alive(where):
    """Stops at once when the emulator itself has died, instead of failing everything after it."""
    r = subprocess.run(["adb", "shell", "echo up"], capture_output=True, text=True, timeout=60)
    if "up" not in r.stdout:
        say(f"FAIL the emulator died: {where}")
        raise SystemExit(1)


def adb(*args, ok=True):
    r = subprocess.run(["adb", *args], capture_output=True, text=True, timeout=180)
    if ok and r.returncode:
        print("adb", args, r.stdout, r.stderr)
    return r.stdout


def sh(cmd):
    return adb("shell", cmd)


def say(line):
    print(line, flush=True)
    report.append(line)


def shot(name):
    with open(f"shots/{name}.png", "wb") as f:
        f.write(subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True).stdout)


def check(name, good):
    say(f"{'ok  ' if good else 'FAIL'} {name}")
    if not good:
        failed.append(name)
        shot("fail-" + re.sub(r"\W+", "-", name))


def fake(what, wait=1.5):
    sh(f"am start -n com.mazedev.fake/.Main --es do {what}")
    time.sleep(wait)


def fake_log():
    return adb("logcat", "-d", "-s", "FakeApps:I")


density = int(re.findall(r"\d+", sh("wm density"))[-1]) / 160
width, height = (int(n) for n in re.findall(r"(\d+)x(\d+)", sh("wm size"))[-1])
W = width / density


def tap(x, y):
    sh(f"input tap {x * density:.0f} {y * density:.0f}")


def swipe(x1, y1, x2, y2, ms=150):
    sh(f"input swipe {x1 * density:.0f} {y1 * density:.0f} {x2 * density:.0f} {y2 * density:.0f} {ms}")


def rects():
    """The parts of the island's window that take touches, in dp: the pill, or every blob from the top."""
    line = re.search(r"Maze Island[^\n]*?touchableRegion=([^\n]*)", sh("dumpsys input"))
    found = re.findall(r"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", line[1].split(", ownerPid")[0] if line else "")
    return [tuple(int(v) / density for v in f) for f in found]


def blobs():
    return [b for b in rects() if b[1] > 45]


def notes_blob():
    """The last of the wide ones: the small facts below it are half as wide."""
    wide = [b for b in blobs() if b[2] - b[0] > W * 0.7 and b[3] - b[1] > 100]
    return wide[-1] if wide else None


def blob(i):
    """One of them, or a guess when it isn't there, so one failure doesn't end the whole test."""
    all_ = blobs()
    if i < len(all_):
        return all_[i]
    say(f"     (no blob number {i}, there are {len(all_)})")
    return 8, 58, W - 8, 226


def island_height():
    """The window's height in dp: small for the pill. 460 when it's open."""
    if blobs():
        return 460
    m = re.search(r"Window\{[^}]*Maze Island\}:.*?Requested w=\d+ h=(\d+)", sh("dumpsys window windows"), re.S)
    return int(m[1]) / density if m else 0


def outside():
    """The narrow strip beside the blobs."""
    tap(3, 700)


def touch_region():
    """Left and right edge of the part of the island that takes touches, in pixels."""
    all_ = rects()
    return (max(0, min(b[0] for b in all_)) * density, max(b[2] for b in all_) * density) if all_ else (0, 0)


def touch_area():
    left, right = touch_region()
    return max(0, right - left)


def find_setting(text, page=None):
    """Opens the settings, goes to `page`, scrolls until `text` shows, and taps it."""
    sh(f"am start -n {NEW['package']}/.SettingsActivity")
    time.sleep(3)
    for _ in range(3):
        swipe(200, 300, 200, 800, 100)
    time.sleep(1)
    for wanted in ([page] if page else []) + [text]:
        if not scroll_to(wanted):
            say(f"     (no '{wanted}' in the settings)")
            return False
    return True


def scroll_to(text):
    for _ in range(9):
        if press_text(text) or press("content-desc", text):
            time.sleep(2)
            return True
        swipe(200, 750, 200, 400, 400)
        time.sleep(1)
    return False


def screen():
    return subprocess.run(["adb", "exec-out", "screencap"], capture_output=True).stdout


def pixel(x, y, raw=None):
    """The color at this place, in dp."""
    raw = raw or screen()
    w = int.from_bytes(raw[:4], "little")
    at = 16 + 4 * (int(y * density) * w + int(x * density))
    return tuple(raw[at:at + 3])


def settings_pages():
    """A picture of every page, and whether what doesn't matter is hidden."""
    sh(f"am start -n {NEW['package']}/.SettingsActivity")
    time.sleep(3)
    shot("80-settings")
    swipe(200, 750, 200, 200, 400)
    time.sleep(1.5)
    shot("81-settings-lower")
    pages = ["Island", "Music", "Shortcuts", "Notes", "Small blobs", "Side bar", "Look", "Messages and alerts", "Touch", "Extras", "Permissions", "Order", "Quick controls"]
    there = []
    for n, page in enumerate(pages):
        there.append(find_setting(page))
        shot(f"8{n + 2}-{page.lower().replace(' ', '-')}" if n < 8 else f"9{n - 8}-{page.lower()}")
    check(f"every settings page opens ({sum(there)} of {len(pages)})", all(there))
    find_setting("Look")
    check("darkness shows for acrylic", "Darkness" in screen_text())
    press_text("Black")
    time.sleep(1.5)
    check("and not for black", "Darkness" not in screen_text())
    shot("93-look-black")
    press_text("Acrylic")
    time.sleep(1)
    find_setting("Round corners", "Look")
    before = re.findall(r'text="(\d+)"', screen_text())
    press("content-desc", "Round corners, more")
    time.sleep(1)
    after = re.findall(r'text="(\d+)"', screen_text())
    check(f"the plus moves a slider one step ({before} to {after})", before != after)
    sh("input keyevent HOME")
    time.sleep(1)


def where(text, kind="text"):
    """The middle of the first thing on screen with this text, in pixels."""
    m = re.search(rf'{kind}="{text}"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', screen_text())
    return ((int(m[1]) + int(m[3])) // 2, (int(m[2]) + int(m[4])) // 2) if m else (0, 0)


def drag(what, to, hold=False):
    """Moves a row of the order page onto another one, by its handle or by holding it."""
    x, y = where(f"Move {what}", "content-desc")
    _, end = where(f"Move {to}", "content-desc")
    if hold:
        x = round(150 * density)
        sh(f"input motionevent DOWN {x} {y}")
        time.sleep(1)
        for i in range(1, 9):
            sh(f"input motionevent MOVE {x} {y + (end - y) * i // 8}")
        shot("95-order-dragging")
        sh(f"input motionevent UP {x} {end}")
    else:
        sh(f"input swipe {x} {y} {x} {end} 1200")
    time.sleep(1.5)


def reorder():
    """The order page moves the blobs of the island, also after a restart."""
    names = ["Timers and calls", "Music", "Quick controls", "Shortcuts", "Notes", "Weather"]
    fake("song", 3)

    def heights():
        sh("input keyevent HOME")
        time.sleep(1.5)
        tap(W / 2, 24)
        time.sleep(3)
        out = [round(b[3] - b[1]) for b in sorted(blobs(), key=lambda b: (b[1], b[0]))]
        return out

    before = heights()
    shot("96-order-before")
    outside()
    time.sleep(1.5)
    find_setting("Order")
    drag("Music", "Notes")
    listed = sorted(names, key=lambda n: where(n)[1])
    check(f"dragging moves a row ({', '.join(listed)})", listed.index("Music") == 4 and listed[1] == "Quick controls")
    drag("Notes", "Timers and calls", hold=True)
    listed = sorted(names, key=lambda n: where(n)[1])
    check(f"so does holding one ({', '.join(listed)})", listed[0] == "Notes")
    press("content-desc", "Quick controls")
    time.sleep(1)
    shot("97-order-changed")
    after = heights()
    shot("98-order-after")
    check(f"the island follows ({before} to {after})", len(after) == len(before) - 1 and after.index(before[0]) > 0)
    outside()
    time.sleep(1.5)
    sh(f"am start -n {NEW['package']}/.SettingsActivity")
    time.sleep(3)
    shot("99-settings-order")
    disable(NEW)
    enable(NEW)
    time.sleep(3)
    again = heights()
    check(f"and remembers it ({again})", again == after)
    outside()
    time.sleep(1.5)
    find_setting("Quick controls", "Order")
    scroll_to("Back to the normal order")
    back = heights()
    check(f"and can be put back ({back})", back == before)
    outside()
    time.sleep(1.5)
    for _ in range(2):
        sh("input keyevent SLEEP")
        time.sleep(1.5)
        sh("input keyevent WAKEUP")
        time.sleep(0.5)
        sh("wm dismiss-keyguard")
        time.sleep(1.5)
    back = heights()
    check(f"every section is there after unlocking ({back})", back == before)
    outside()
    time.sleep(1.5)
    adb("install", "-g", "-r", "MazeIsland2.apk")
    time.sleep(10)
    back = heights()
    shot("94-after-update")
    check(f"and after an update ({back})", back == before)
    outside()
    time.sleep(1)
    fake("clear")


def enable(app):
    sh(f"settings put secure enabled_accessibility_services {app['package']}/{app['island']}")
    sh("settings put secure accessibility_enabled 1")
    sh(f"cmd notification allow_listener {app['package']}/{app['notify']}")
    sh(f"cmd appops set {app['package']} WRITE_SETTINGS allow")
    time.sleep(4)


def disable(app):
    sh(f"cmd notification disallow_listener {app['package']}/{app['notify']}")
    sh("settings put secure enabled_accessibility_services ''")
    sh(f"am force-stop {app['package']}")
    time.sleep(2)


def pid(app):
    return sh(f"pidof {app['package']}").strip()


def cpu_ms(app):
    stat = sh(f"cat /proc/{pid(app)}/stat").rsplit(")", 1)[1].split()
    return (int(stat[11]) + int(stat[12])) * 10


def frames(app):
    return sum(int(n) for n in re.findall(r"Total frames rendered: (\d+)", sh(f"dumpsys gfxinfo {app['package']}")))


def measure(app, label, seconds=30):
    a, f, t = cpu_ms(app), frames(app), time.time()
    time.sleep(seconds)
    took = time.time() - t
    cpu, drawn = (cpu_ms(app) - a) / took / 10, (frames(app) - f) / took
    mem = re.search(r"TOTAL PSS:\s*(\d+)", sh(f"dumpsys meminfo {app['package']}"))
    say(f"     {label}: {cpu:.2f}% of one core, {drawn:.1f} frames/s, {int(mem[1]) / 1024 if mem else 0:.0f} MB")


def press_text(text):
    sh("uiautomator dump /sdcard/ui.xml")
    m = re.search(rf'text="{text}"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', sh("cat /sdcard/ui.xml"))
    if m:
        x1, y1, x2, y2 = map(int, m.groups())
        sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
    return bool(m)


def settle():
    """A phone that's still starting up drops touches and opens its setup screen over the test."""
    calm = 0
    for _ in range(60):
        load = float((sh("cat /proc/loadavg") or "99").split()[0])
        calm = calm + 1 if load < 5 else 0
        if calm >= 3:
            break
        time.sleep(5)
    say(f"     settled at load {load}")
    sh("input keyevent HOME")


def functions():
    enable(NEW)
    say("     blur: supported " + sh("getprop ro.surface_flinger.supports_background_blur").strip() + ", turned off "
        + sh("getprop persist.sys.sf.disable_blurs").strip() + "/" + sh("settings get global disable_window_blurs").strip()
        + "; " + " ".join(sh("dumpsys window | grep -i blur").split())[:300])
    settle()
    time.sleep(2)
    check("the island is on screen", 20 < island_height() < 100)
    # Several fresh starts: this has gone wrong only now and then.
    areas = []
    for _ in range(6):
        # Right after booting, the first picture can take a while. It has to get there without any help.
        began = time.time()
        while not touch_area() and time.time() - began < 25:
            time.sleep(1)
        if time.time() - began > 2:
            say(f"     the first picture took {time.time() - began:.0f} s longer")
        areas.append(touch_area())
        if not areas[-1]:
            say("     " + sh("dumpsys input | grep 'Maze Island'")[:700])
        sh("settings put secure enabled_accessibility_services ''")
        time.sleep(1.5)
        enable(NEW)
    check(f"touches beside the pill reach the app below ({areas} of {width} px taken)", all(0 < a < width / 2 for a in areas))
    shot("01-idle")

    # A thumb is not a mouse: beside the camera, rolling a little, slowly.
    for x, y, dx, dy, ms in ((W / 2 - 50, 10, 0, 0, 60), (W / 2 + 50, 42, 12, 5, 120), (W / 2, 24, 4, -10, 200), (W / 2 + 20, 5, 0, 0, 350)):
        swipe(x, y, x + dx, y + dy, ms)
        time.sleep(2)
        check(f"a clumsy tap opens it ({x:.0f}, {y}, moving {dx}, {dy} in {ms} ms)", bool(blobs()))
        outside()
        time.sleep(2.5)

    fake("song", 6)
    shot("02-song")
    # A tap waits a moment in case it's a double tap, so give the card time to open.
    tap(W / 2, 24)
    time.sleep(1.5)
    check("a tap opens the player", island_height() > 300)
    shot("03-player")
    reopen()
    all_ = blobs()
    song = all_[0] if all_ else (8, 58, W - 8, 226)
    middle, keys, line = (song[0] + song[2]) / 2, song[1] + 137, song[1] + 94
    tap(middle, keys)
    time.sleep(0.8)
    check("pause reaches the player", "pause" in fake_log())
    say(f"     blobs: {[tuple(round(v) for v in b) for b in all_]}")
    reopen()
    tap(middle + 76, keys)
    time.sleep(0.8)
    check("next reaches the player", "next" in fake_log())
    reopen()
    tap(middle, line)
    time.sleep(0.8)
    check("tapping the bar seeks to the middle", re.search(r"seek 10[4-9]", fake_log()) is not None)
    reopen()
    tap(song[2] - 30, keys)
    time.sleep(1)
    check("like reaches the player", "custom ADD_TO_COLLECTION" in fake_log())
    outside()
    time.sleep(3)
    check("touching outside closes it", island_height() < 100)
    fake("song")
    swipe(W / 2 - 30, 24, W / 2 + 60, 24)
    time.sleep(1)
    check("a swipe on the pill skips back", "previous" in fake_log())
    if "previous" not in fake_log():
        say("     " + " | ".join(l[-60:] for l in fake_log().splitlines()[-6:]) + f" | open: {bool(blobs())}")
    # The island is wider with a song: 56 dp from the middle is only black then.
    beside = pixel(W / 2 - 56, 24)
    fake("pause", 3.5)
    check(f"pausing closes it again (beside it: {beside}, then {pixel(W / 2 - 56, 24)})", max(beside) < 12 < max(pixel(W / 2 - 56, 24)))
    shot("02b-paused")
    fake("song")

    fake("timer")
    shot("04-timer-and-song")
    swipe(W / 2, 24, W / 2, 120)
    time.sleep(1.2)
    check("pulling the pill down opens it", island_height() > 300)
    shot("05-timer-card")
    controls = blob(2)
    swipe(60, controls[1] + 36, 130, controls[1] + 36, 400)
    time.sleep(1)
    shot("06-controls")
    level = int(sh("settings get system screen_brightness") or 0)
    check(f"the brightness slider works (now {level})", level > 140 or level < 90)
    outside()
    fake("clear")

    fake("call", 2.5)
    check("an incoming call opens by itself", island_height() > 300)
    shot("07-call")
    # Answer is the right-hand button.
    tap(W * 0.74, blob(0)[3] - 34)
    time.sleep(1)
    check("answer reaches the phone app", "answered" in fake_log())
    fake("clear")
    fake("end")

    sh(f"am start -n {NEW['package']}/.SettingsActivity")
    time.sleep(3)
    shot("08-settings")
    check("the settings screen has a try-it button", press_text("Message"))
    time.sleep(1.2)
    shot("09-message")
    find_setting("Messages in the island", "Messages and alerts")
    shot("10-settings-more")
    sh("input keyevent HOME")
    time.sleep(1)
    fake("message", 3)
    check("messages open once turned on", island_height() > 300)
    shot("11-real-message")
    tap(W / 2, blob(0)[3] - 36)
    time.sleep(2.5)
    sh("input text On%smy%sway")
    time.sleep(1)
    shot("12-reply")
    sh("input keyevent ENTER")
    time.sleep(1.5)
    check("the reply arrives", "reply: On my way" in fake_log())
    fake("clear")

    sh("input keyevent SLEEP")
    time.sleep(2)
    sh("input keyevent WAKEUP")
    time.sleep(2)
    shot("13-lock-screen")
    sh("wm dismiss-keyguard")
    sh("am start -a android.settings.SETTINGS")
    sh("settings put system accelerometer_rotation 0; settings put system user_rotation 1")
    time.sleep(3)
    shot("14-landscape")
    check("hidden in landscape", "mCurrentRotation=ROTATION_90" not in sh("dumpsys window displays") or re.search(r"Maze Island[^\n]*?NOT_TOUCHABLE", sh("dumpsys input")) is not None)
    sh("settings put system user_rotation 0")
    time.sleep(2)
    settings_pages()
    reorder()
    extras()
    side_bar()
    site_icons()
    widget()
    notes()
    pick_apps()
    low_battery()
    pinhole()
    everything = adb("logcat", "-d", "-b", "crash").splitlines()
    crashes = [l for l in everything if "mazedev.island2" in l]
    others = [l for l in everything if "Process: " in l and "mazedev.island2" not in l]
    if others:
        say("     other apps that crashed: " + "; ".join(sorted({l.split("Process: ")[1] for l in others})))
        say("\n".join("     " + l[-160:] for l in everything if "Exception" in l)[:1200])
    check("no crashes", not crashes)
    for l in crashes[:5]:
        say("     " + l)
    disable(NEW)


SITES = """vg.no nrk.no dagbladet.no aftenposten.no finn.no yr.no komplett.no elkjop.no nav.no ruter.no youtube.com reddit.com
twitch.tv discord.com netflix.com spotify.com steampowered.com itch.io github.com wikipedia.org chatgpt.com claude.ai x.com instagram.com
tiktok.com amazon.com modrinth.com curseforge.com patreon.com maze-development.com""".split()


def reopen():
    """It closes by itself after 8 s, which a slow emulator can use up between two steps."""
    if island_height() < 200:
        say("     (it had closed by itself, opening it again)")
        tap(W / 2, 24)
        time.sleep(1.5)


def share(text):
    sh(f"am start -a android.intent.action.SEND -t text/plain -n {NEW['package']}/.ShareActivity --es android.intent.extra.TEXT '{text}'")


def press(attribute, value, last=False):
    """Taps what has this text or description. False when it isn't on screen."""
    found = re.findall(rf'{attribute}="{value}"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', screen_text())
    if found:
        x1, y1, x2, y2 = map(int, found[-1 if last else 0])
        sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
    return bool(found)


def extras():
    log = adb("logcat", "-d", "-s", "MazeIsland:I")
    check(f"the weather is known ({(re.findall('weather: .*', log) or ['no line'])[-1]})", "weather: sky" in log)
    # A song that really exists, to look up its words.
    fake("known", 7)
    log = adb("logcat", "-d", "-s", "MazeIsland:I")
    check(f"lyrics are found ({(re.findall('lyrics: .*', log) or ['no line'])[-1]})", re.search(r"lyrics: \d+ lines", log) is not None)
    tap(W / 2, 24)
    time.sleep(4)
    shot("70-lyrics")
    outside()
    fake("end")
    check("edge light can be turned on", find_setting("Light up the edge for notifications", "Extras"))
    for _ in range(4):
        if press("content-desc", "Warm screen"):
            break
        swipe(200, 750, 200, 500, 400)
        time.sleep(1)
    time.sleep(1)
    sh("input keyevent HOME")
    time.sleep(1)
    sh("am start -n com.mazedev.fake/.Main --es do message")
    time.sleep(1.2)
    shot("71-edge-light-and-warm")
    time.sleep(3)
    check("the edge light leaves again", "Maze Light" not in sh("dumpsys window windows"))
    check("the warm screen is on", "Maze Warm" in sh("dumpsys window windows"))
    fake("clear")
    find_setting("Start over")
    press_text("Start over") or press_text("START OVER")
    time.sleep(2)
    check("reset turns it off", "Maze Warm" not in sh("dumpsys window windows"))
    find_setting("Messages in the island", "Messages and alerts")
    sh("input keyevent HOME")
    time.sleep(1)


def side_bar():
    tap(W - 6, height / density * 0.4)
    time.sleep(1.5)
    shot("72-side-bar")
    m = re.search(r"Maze Bar[^\n]*?touchableRegion=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", sh("dumpsys input"))
    box = [int(v) / density for v in m.groups()] if m else [0] * 4
    check(f"the side bar opens ({[round(v) for v in box]})", box[3] - box[1] > 250)
    # Fourth from the top in the column at the edge.
    tap(box[2] - 29, box[1] + 5 + 48 * 3.5)
    time.sleep(3)
    check("its Wi-Fi button works", re.search(r"START u0 [^\n]*panel.action.WIFI", adb("logcat", "-d")) is not None)
    sh("input keyevent HOME")
    time.sleep(1.5)


def site_icons():
    # First a shortcut alone: its icon must show up without the site being in the notes.
    find_setting("Choose apps and websites", "Shortcuts")
    press_text("\\+ Website")
    time.sleep(2)
    sh("input text nrk.no")
    press_text("Add")
    time.sleep(12)
    shot("60-shortcut-icon")
    sh("input keyevent HOME")
    time.sleep(1.5)
    tap(W / 2, 24)
    time.sleep(2)
    shot("61-shortcut-icon-island")
    outside()
    check("a shortcut gets its icon by itself", re.search(r"icon for nrk.no: (\d+ px|had it)", adb("logcat", "-d", "-s", "MazeIsland:I")) is not None)
    for site in SITES:
        share("https://" + site)
        time.sleep(0.6)
    time.sleep(45)
    log = adb("logcat", "-d", "-s", "MazeIsland:I")
    got = {m[0]: m[1] for m in re.findall(r"icon for (\S+): (.+)", log)}
    without = [n for n in SITES if got.get(n, "none") == "none"]
    say("     " + ", ".join(f"{n} {got.get(n, 'not asked')}" for n in SITES))
    check(f"websites get their icons ({len(SITES) - len(without)} of {len(SITES)}, without: {' '.join(without)})", len(without) <= 5)
    find_setting("Open your notes", "Notes")
    time.sleep(2.5)
    press("text", "Websites")
    time.sleep(2)
    shot("62-many-icons")
    swipe(200, 700, 200, 150, 300)
    time.sleep(1.5)
    shot("63-many-icons")
    sh("input keyevent HOME")
    time.sleep(1)


def fake_new():
    out = fake_log()
    adb("logcat", "-c")
    return out


def widget():
    fake("song", 3)
    find_setting("Spotify widget")
    press_text("Add the widget to the home screen")
    time.sleep(4)
    shot("50-pin")
    placed = press_text("Add to home screen") or press_text("Add automatically") or press_text("Add")
    time.sleep(3)
    share("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc")
    time.sleep(1)
    share("https://open.spotify.com/intl-no/album/4aawyAB9vmqN3uQ7FjRGTy?si=x")
    time.sleep(8)
    sh("input keyevent HOME")
    time.sleep(3)
    shot("51-widget")
    seen = screen_text()
    if "Night Drive" not in seen:
        # The launcher may have put it on the next page.
        swipe(350, 500, 60, 500, 200)
        time.sleep(2)
        shot("51-widget")
        seen = screen_text()
    check("the widget is on the home screen and shows the song", placed and "Night Drive" in seen and "Neon Harbor" in seen)
    fake_new()
    press("content-desc", "Global Warming")
    time.sleep(3)
    check("a playlist cover under the player plays it", "uri spotify:album:4aawyAB9vmqN3uQ7FjRGTy" in fake_new())
    fake("song", 3)
    fake_new()
    press("content-desc", "Pause")
    time.sleep(1.5)
    check("pause on the widget works", "pause" in fake_new() and 'content-desc="Play"' in screen_text())
    press("content-desc", "Play")
    time.sleep(1.5)
    check("play on the widget works", "play" in fake_new())
    press("content-desc", "Next")
    time.sleep(1)
    check("next on the widget works", "next" in fake_new())
    # The pretend Spotify's own icons are black, like the real one's.
    raw = screen()
    lit = [max(sum(pixel(x / density + dx, y / density + dy, raw)) for dx in range(-9, 10, 3) for dy in range(-9, 10, 3))
           for x, y in (where("Like", "content-desc"), where("Shuffle", "content-desc"))]
    check(f"the player's black icons are white ({lit})", min(lit) > 700)
    press("content-desc", "Like")
    time.sleep(1.5)
    check("like on the widget works", re.search("custom (ADD_TO|REMOVE_FROM)_COLLECTION", fake_new()) is not None)
    press("content-desc", "Shuffle")
    time.sleep(1)
    check("shuffle on the widget works", "custom TOGGLE_SHUFFLE" in fake_new())
    bar = re.search(r'text="03:34"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', screen_text())
    if bar:
        x1, y1, _, y2 = map(int, bar.groups())
        sh(f"input tap {x1 - round(50 * density)} {(y1 + y2) // 2}")
        time.sleep(1)
    log = fake_new()
    check(f"tapping the widget's bar seeks ({log.strip()[-12:]})", re.search(r"seek 1[23]\d|seek 14\d", log) is not None)

    # Make it tall: hold it, let go, and pull the lower handle down.
    grow_widget()
    shot("52-widget-tall")
    seen = screen_text()
    check("a tall widget lists what's next", "Glass Coast" in seen and "Before This" not in seen)
    press("text", "Slow Signal")
    time.sleep(1)
    check("tapping a song in the list plays it", "queue 73" in fake_new())
    press("text", "Playlists")
    time.sleep(2)
    shot("53-widget-playlists")
    seen = screen_text()
    names = re.findall(r'text="([^"]+)"', seen)
    say("     on screen: " + ", ".join(names)[:300])
    check("playlists have their real names", "Up next" in names and names.count("Playlist") == 0)
    tiles = re.findall(r'resource-id="com.mazedev.island2:id/row"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', seen)
    if tiles:
        x1, y1, x2, y2 = map(int, tiles[0])
        sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
        time.sleep(3)
    check("tapping a playlist plays it", "uri spotify:album:4aawyAB9vmqN3uQ7FjRGTy" in fake_new())
    check("and the widget follows", "Opening Song" in screen_text())
    fake("end")
    time.sleep(2)
    shot("54-widget-stopped")
    check("with nothing running it keeps the last song", "Opening Song" in screen_text())
    fake("clear")
    find_setting("Spotify widget")
    shot("55-spotify-page")
    find_setting("Player at the bottom", "Spotify widget")
    sh("input keyevent HOME")
    time.sleep(3)
    shot("56-widget-flipped")
    check("the widget's player can be at the bottom", where("Opening Song")[1] > where("Playlists")[1] > 0)
    find_setting("Player at the bottom", "Spotify widget")
    find_setting("Black", "Look")
    sh("input keyevent HOME")
    time.sleep(3)
    shot("57-widget-black")
    find_setting("Acrylic", "Look")
    sh("input keyevent HOME")
    time.sleep(1)


def grow_widget():
    m = re.search(r'text="03:34"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', screen_text())
    if not m:
        return
    x, y = int(m[1]) - round(60 * density), int(m[2]) - round(45 * density)
    sh(f"input swipe {x} {y} {x} {y} 1200")
    time.sleep(2)
    shot("52a-widget-held")
    frame = re.search(r'resource-id="android:id/background"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', screen_text())
    bottom = int(frame[4]) if frame else y + round(110 * density)
    middle = (int(frame[1]) + int(frame[3])) // 2 if frame else width // 2
    sh(f"input swipe {middle} {bottom + round(4 * density)} {middle} {bottom + round(230 * density)} 900")
    time.sleep(2)
    shot("52b-widget-resized")
    sh("input keyevent HOME")
    time.sleep(3)


def screen_text():
    sh("uiautomator dump /sdcard/ui.xml")
    return sh("cat /sdcard/ui.xml")


def open_notes():
    sh("input keyevent HOME")
    time.sleep(1.5)
    tap(W / 2, 24)
    time.sleep(2)


def pad(what):
    """Taps something in the notes blob, which is the only one while typing."""
    box = notes_blob()
    if not box:
        say(f"     (it had closed by itself, opening it again for '{what}')")
        tap(W / 2, 24)
        time.sleep(3)
        box = notes_blob()
    l, t, r_, b = box or (8, 58, W - 8, 226)
    x, y = dict(text=((l + r_) / 2, t + 90), done=(r_ - 38, t + 31), plus=(r_ - 28, t + 31), full=(r_ - 74, t + 31),
                sites=(l + 147, t + 31), back=(l + 26, b - 21))[what]
    tap(x, y)


def notes():
    # Emulators have a hardware keyboard, which normally hides the one on screen.
    sh("settings put secure show_ime_with_hard_keyboard 1")
    H = height / density
    open_notes()
    shot("40-notes-empty")
    pad("text")
    time.sleep(3)
    shot("41-notes-keyboard")
    up = "mInputShown=true" in sh("dumpsys input_method")
    # Real keys, on the screen: to Android these are touches outside the island.
    for x in (0.3, 0.5, 0.7):
        tap(W * x, H - 150)
        time.sleep(0.4)
    time.sleep(1)
    check(f"typing on the screen's keyboard doesn't close it (keyboard up: {up})", up and island_height() > 300)
    sh("input keycombination 113 29; input keyevent DEL")
    sh("input text Milk%sand%sbread")
    sh("input keyevent ENTER")
    sh("input text eggs%stoo")
    time.sleep(1)
    pad("done")
    time.sleep(1.5)
    shot("42-note-written")
    pad("plus")
    time.sleep(2)
    sh("input text Airship%sideas")
    time.sleep(1)
    pad("done")
    time.sleep(1.5)
    pad("back")
    time.sleep(1)
    shot("43-two-pages")
    pad("full")
    time.sleep(3)
    seen = screen_text()
    check("both notes are in the list", "Milk and bread" in seen and "Airship ideas" in seen)
    shot("44-notes-list")

    open_notes()
    pad("sites")
    time.sleep(1)
    shot("45-websites-empty")
    pad("plus")
    time.sleep(2.5)
    sh("input text github.com")
    time.sleep(1)
    shot("46-website-typing")
    sh("input keyevent ENTER")
    time.sleep(10)
    # The card closes by itself while the icon is on its way.
    sh(f"am start -a android.intent.action.SEND -t text/plain -n {NEW['package']}/.ShareActivity --es android.intent.extra.TEXT 'https://www.vg.no/' --es android.intent.extra.SUBJECT 'VG'")
    time.sleep(1)
    sh(f"am start -a android.intent.action.SEND -t text/plain -n {NEW['package']}/.ShareActivity --es android.intent.extra.TEXT 'Remember the balloon'")
    time.sleep(9)
    open_notes()
    pad("sites")
    time.sleep(1.5)
    shot("47-websites")
    pad("full")
    time.sleep(3)
    seen = screen_text()
    check("a typed website is saved with its own title", "github.com" in seen and "GitHub" in seen)
    check("a shared link is saved", 'text="VG"' in seen)
    shot("48-websites-list")
    # The tab, not the heading above it with the same word.
    x1, y1, x2, y2 = map(int, re.findall(r'text="Notes"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', seen)[-1])
    sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
    time.sleep(1.5)
    check("shared text becomes a note", "Remember the balloon" in screen_text())

    # Everything has to survive the app being killed.
    disable(NEW)
    sh(f"am start -n {NEW['package']}/.SettingsActivity")
    time.sleep(4)
    press_text("Notes")
    time.sleep(2)
    press_text("Open your notes")
    time.sleep(3)
    seen = screen_text()
    check("notes survive a restart", all(n in seen for n in ("Milk and bread", "Airship ideas", "Remember the balloon")))
    if press_text("Milk and bread"):
        time.sleep(3)
        shot("49-note-full-screen")
    sh("input keyevent BACK; input keyevent BACK")
    enable(NEW)
    sh("settings put secure show_ime_with_hard_keyboard 0")
    sh("input keyevent HOME")
    time.sleep(1.5)


def pick_apps():
    find_setting("Choose apps and websites", "Shortcuts")
    time.sleep(2)
    shot("19-apps")
    check("the app picker opens", press_text("Search apps"))
    time.sleep(2)
    sh("input text sett")
    time.sleep(2)
    shot("20-apps-search")
    check("search finds an app", press_text("Settings"))
    time.sleep(1)
    sh("input keyevent BACK")  # the keyboard
    time.sleep(1.5)
    shot("21-apps-added")
    # Drag the last one, fifth in the row, to the front.
    sh("uiautomator dump /sdcard/ui.xml")
    cells = [tuple(map(int, m)) for m in re.findall(r'content-desc="Remove [^"]*"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', sh("cat /sdcard/ui.xml"))]
    check(f"it was added ({len(cells)} chosen)", len(cells) >= 2)
    if len(cells) >= 2:
        (a, b, c, d), (e, f, g, h) = cells[-1], cells[0]
        sh(f"input draganddrop {(a + c) // 2} {(b + d) // 2} {(e + g) // 2} {(f + h) // 2} 1200")
        time.sleep(2)
        sh("uiautomator dump /sdcard/ui.xml")
        first = re.search(r'content-desc="Remove ([^"]*)"', sh("cat /sdcard/ui.xml"))
        check(f"dragging changes the order (first is now {first and first[1]})", bool(first) and first[1] == "Settings")
    shot("22-apps-sorted")
    press_text("\\+ Website")
    time.sleep(2)
    sh("input text not%sa%ssite")
    press_text("Add")
    time.sleep(1)
    shot("28-site-wrong")
    sh("input keycombination 113 29; input keyevent DEL")  # select all, delete
    sh("input text www.vg.no/sport,1")
    time.sleep(0.5)
    press_text("Add")
    time.sleep(2)
    sh("uiautomator dump /sdcard/ui.xml")
    check("a website can be added", 'content-desc="Remove vg.no"' in sh("cat /sdcard/ui.xml"))
    time.sleep(6)
    shot("29-site-added")
    sh("input keyevent HOME")
    time.sleep(1.5)


def low_battery():
    sh("dumpsys battery unplug; dumpsys battery set level 60")
    time.sleep(1)
    sh("dumpsys battery set level 21")
    time.sleep(1.5)
    check("quiet at 21%", island_height() < 100)
    sh("dumpsys battery set level 20")
    time.sleep(3)
    alive("at 20%")
    check("warns at 20%", island_height() > 300)
    shot("23-battery-20")
    time.sleep(9)
    check("the warning leaves by itself", island_height() < 100)
    sh("settings put global low_power 1")
    time.sleep(1.5)
    shot("24-saver-on")
    time.sleep(3)
    sh("dumpsys battery set level 10")
    time.sleep(3)
    check("warns again at 10%", island_height() > 300)
    shot("25-battery-10-saver")
    sh("settings put global low_power 0")
    time.sleep(1)
    sh("dumpsys battery set level 5")
    time.sleep(3)
    shot("31-battery-5")
    # Camera centre 24, half the hole 13, then the text; the button is the last 42 dp.
    tap(W / 2, 24 + 13 + 14 + 58 + 54 - 21)
    time.sleep(3)
    # The page itself crashes on emulators: they lack the Extreme Battery Saver part that Pixels have.
    check("the button opens Battery Saver", "START u0 {act=android.settings.BATTERY_SAVER_SETTINGS" in adb("logcat", "-d"))
    shot("26-saver-settings")
    sh("dumpsys battery reset")
    sh("input keyevent HOME")
    time.sleep(2)
    check("gray icons can be turned on", find_setting("Gray app icons", "Shortcuts"))
    sh("input keyevent HOME")
    time.sleep(1.5)
    tap(W / 2, 24)
    time.sleep(2)
    shot("27-gray-apps")
    # Sixth shortcut: first in the second row.
    tap(22 + (W - 44) / 10, blob(1)[1] + 87)
    time.sleep(4)
    shot("30-website")
    opened = [l for l in adb("logcat", "-d").splitlines() if "START u0" in l and "VIEW" in l and NEW["package"] not in l.split("START")[0]]
    say("     " + (opened[-1][-200:] if opened else "nothing opened"))
    front = sh("dumpsys activity activities | grep -m1 -E 'topResumedActivity|mResumedActivity'")
    check(f"the website opens in the browser ({front.strip()[-70:]})", "chrome" in front.lower())
    sh("input keyevent HOME")
    time.sleep(1)


def pinhole():
    """With Android's pretend camera hole: is the closed island a circle right on top of it?"""
    sh("cmd overlay enable --user 0 com.android.internal.display.cutout.emulation.hole")
    time.sleep(6)
    path = re.search(r"DisplayCutout\{[^\n]*", sh("dumpsys window displays"))
    say("     " + (path[0][:200] if path else "no cutout"))
    check("it finds the camera", find_setting("Line up with the camera", "Island"))
    for _ in range(3):
        swipe(200, 300, 200, 800, 100)
    time.sleep(1)
    check("the pinhole option is there", press_text("Pinhole"))
    time.sleep(1.5)
    shot("15-pinhole-settings")
    sh("input keyevent HOME")
    time.sleep(3)
    shot("16-pinhole")
    left, right = touch_region()
    taken, middle = (right - left) / density, (left + right) / 2 / density
    check(f"the closed island is a pinhole ({taken:.0f} dp of touch area, centred at {middle:.0f} dp)", 110 < taken < 135)
    tap(middle, 24)
    time.sleep(2)
    check("the pinhole opens on a tap", island_height() > 300)
    shot("17-pinhole-open")
    outside()
    time.sleep(1.5)
    fake("song", 5)
    shot("18-pinhole-song")
    fake("end")
    sh("cmd overlay disable --user 0 com.android.internal.display.cutout.emulation.hole")
    time.sleep(3)
    sh(f"pm clear {NEW['package']}")


def compare():
    for name, app in (("Rust", NEW), ("Kotlin", OLD)):
        if app is OLD and not os.path.exists("old.apk"):
            continue
        say(f"{name} version, {os.path.getsize('MazeIsland2.apk' if app is NEW else 'old.apk') / 1e6:.2f} MB download")
        fake("end")
        sh("input keyevent HOME")
        enable(app)
        time.sleep(6)
        measure(app, "nothing showing")
        fake("song", 4)
        shot(f"compare-{name.lower()}")
        measure(app, "song playing   ")
        before = cpu_ms(app)
        for _ in range(10):
            tap(W / 2, 24)
            time.sleep(1)
            outside()
            time.sleep(1)
        say(f"     opening and closing it: {(cpu_ms(app) - before) / 10:.0f} ms of CPU each time")
        fake("end")
        disable(app)


for apk in ("MazeIsland2.apk", "fake.apk", "old.apk"):
    if os.path.exists(apk):
        print(apk, adb("install", "-g", "-r", apk).strip())
sh("input keyevent WAKEUP; wm dismiss-keyguard; svc power stayon true")


try:
    functions()
    compare()
finally:
    with open("shots/report.txt", "w") as f:
        f.write("\n".join(report) + "\n")
    try:
        log = adb("logcat", "-d", "-t", "4000", "*:W")
    except subprocess.TimeoutExpired:
        log = "the emulator stopped answering"
    with open("shots/log.txt", "w") as f:
        f.write(log)
sys.exit(bool(failed))
