package com.mazedev.island.ui

import android.Manifest
import android.appwidget.AppWidgetManager
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.provider.Settings
import android.widget.Toast
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.mazedev.island.IslandPreview
import com.mazedev.island.IslandStyle
import com.mazedev.island.PreviewMode
import com.mazedev.island.Prefs
import com.mazedev.island.island.LayerStatus
import com.mazedev.island.util.BtDevices
import com.mazedev.island.util.ControlKind
import com.mazedev.island.util.Controls
import com.mazedev.island.util.HeadsUp
import com.mazedev.island.util.Shortcut
import com.mazedev.island.media.MediaRepository
import com.mazedev.island.util.AppEntry
import com.mazedev.island.util.Apps
import com.mazedev.island.util.Permissions
import com.mazedev.island.widget.DoorbellStore
import com.mazedev.island.widget.DoorbellWidgetReceiver
import com.mazedev.island.widget.PlaylistLoader
import com.mazedev.island.widget.PlaylistWidgetReceiver
import com.mazedev.island.widget.WidgetStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

/** Secondary text in the phone's own colors (Material You). */
private val Muted: Color
    @Composable get() = MaterialTheme.colorScheme.onSurfaceVariant

@Composable
fun SettingsScreen() {
    Scaffold(containerColor = MaterialTheme.colorScheme.background) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            item {
                Column(Modifier.padding(top = 8.dp, bottom = 4.dp)) {
                    Text("Maze Island", fontSize = 28.sp, fontWeight = FontWeight.Bold)
                    Text("Dynamic Island + Spotify widget", color = Muted)
                }
            }
            item { SetupCard() }
            item { NowPlayingCard() }
            item { WidgetCard() }
            item { IslandCard() }
            item { TabsCard() }
            item { GesturesCard() }
            item { LiveCard() }
            item { ControlsCard() }
            item { DoorbellCard() }
        }
    }
}

@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    Card(
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
    ) {
        Column(Modifier.fillMaxWidth().padding(16.dp)) {
            Text(title, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(10.dp))
            content()
        }
    }
}

// ------------------------------------------------------------------- setup

@Composable
private fun SetupCard() {
    val context = LocalContext.current
    var notifOk by remember { mutableStateOf(false) }
    var a11yOk by remember { mutableStateOf(false) }
    LifecycleResumeEffect(Unit) {
        notifOk = Permissions.notificationAccess(context)
        a11yOk = Permissions.accessibility(context)
        onPauseOrDispose { }
    }

    Section("Setup") {
        PermissionRow(
            title = "Notification access",
            subtitle = "Music info, controls and texts. Needed for both.",
            granted = notifOk,
        ) { context.startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)) }
        Spacer(Modifier.height(10.dp))
        PermissionRow(
            title = "Accessibility service",
            subtitle = "Draws the island over the status bar.",
            granted = a11yOk,
        ) { context.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) }

        if (!notifOk || !a11yOk) {
            Spacer(Modifier.height(12.dp))
            Text(
                "Switch grayed out or says \"Restricted setting\"? Android blocks this for apps not from " +
                    "the Play Store. Tap below → ⋮ (top right) → Allow restricted settings, then try again.",
                color = Muted,
                fontSize = 13.sp,
            )
            Spacer(Modifier.height(8.dp))
            OutlinedButton(onClick = { openAppInfo(context) }) { Text("Open app info") }
        }

        Spacer(Modifier.height(12.dp))
        Text(
            "Tip: set Battery to \"Unrestricted\" in app info so the island isn't killed in the background.",
            color = Muted,
            fontSize = 13.sp,
        )
    }
}

@Composable
private fun PermissionRow(title: String, subtitle: String, granted: Boolean, onClick: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, fontWeight = FontWeight.Medium)
            Text(subtitle, color = Muted, fontSize = 13.sp)
        }
        Spacer(Modifier.width(12.dp))
        if (granted) {
            Text("✓ On", color = SpotifyGreen, fontWeight = FontWeight.SemiBold)
        } else {
            Button(onClick = onClick) { Text("Turn on") }
        }
    }
}

private fun openAppInfo(context: Context) {
    context.startActivity(
        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}"))
    )
}

// ------------------------------------------------------------ now playing

@Composable
private fun NowPlayingCard() {
    val media by MediaRepository.media.collectAsState()
    Section("Now playing") {
        val m = media
        if (m == null) {
            Text("Nothing detected. Play something in Spotify (needs notification access).", color = Muted)
        } else {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CoverImage(m.art, 56)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(m.title, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(m.artist, color = Muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(
                        (if (m.isPlaying) "Playing" else "Paused") + " · " + m.packageName,
                        color = Muted,
                        fontSize = 12.sp,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

@Composable
private fun CoverImage(bitmap: Bitmap?, sizeDp: Int) {
    if (bitmap != null) {
        Image(
            bitmap = remember(bitmap) { bitmap.asImageBitmap() },
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.size(sizeDp.dp).clip(RoundedCornerShape(12.dp)),
        )
    } else {
        Box(Modifier.size(sizeDp.dp).clip(RoundedCornerShape(12.dp)).background(MaterialTheme.colorScheme.surfaceVariant))
    }
}

// ------------------------------------------------------------------ widget

@Composable
private fun WidgetCard() {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var link by remember { mutableStateOf("") }
    var status by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var savedName by remember { mutableStateOf(WidgetStore.playlistName(context)) }
    var savedCover by remember { mutableStateOf<Bitmap?>(null) }
    var refresh by remember { mutableStateOf(0) }

    LifecycleResumeEffect(refresh) {
        scope.launch {
            savedName = WidgetStore.playlistName(context)
            savedCover = withContext(Dispatchers.IO) { WidgetStore.playlistCover(context) }
        }
        onPauseOrDispose { }
    }

    Section("Spotify playlist widget") {
        if (savedName != null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CoverImage(savedCover, 48)
                Spacer(Modifier.width(12.dp))
                Column {
                    Text("Current playlist", color = Muted, fontSize = 12.sp)
                    Text(savedName ?: "", fontWeight = FontWeight.SemiBold)
                }
            }
            Spacer(Modifier.height(12.dp))
        }

        OutlinedTextField(
            value = link,
            onValueChange = { link = it },
            label = { Text("Playlist link") },
            placeholder = { Text("https://open.spotify.com/playlist/…") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Text(
            "In Spotify: open a playlist → ⋯ → Share → Copy link, then paste it here.",
            color = Muted,
            fontSize = 12.sp,
            modifier = Modifier.padding(top = 4.dp),
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Button(
                enabled = !busy && link.isNotBlank(),
                onClick = {
                    busy = true
                    status = "Loading…"
                    scope.launch {
                        status = when (val r = PlaylistLoader.save(context, link)) {
                            is PlaylistLoader.SaveResult.Ok -> {
                                link = ""
                                refresh++
                                "Saved \"${r.name}\". The widget updated."
                            }
                            is PlaylistLoader.SaveResult.Error -> r.message
                        }
                        busy = false
                    }
                },
            ) { Text("Save playlist") }
            FilledTonalButton(onClick = { pinWidget(context) }) { Text("Add widget") }
        }
        status?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, color = Muted, fontSize = 13.sp)
        }
        Spacer(Modifier.height(8.dp))
        var follow by remember { mutableStateOf(com.mazedev.island.widget.WidgetStore.followNowPlaying(context)) }
        ToggleRow("Song list follows what's playing", follow) { v ->
            follow = v
            com.mazedev.island.widget.WidgetStore.setFollowNowPlaying(context, v)
            scope.launch { runCatching { com.mazedev.island.widget.WidgetPusher.push(context) } }
        }
        Text(
            "When tall, the widget lists the songs of the album or playlist the current song is playing " +
                "from. Your saved playlist shows when nothing is playing.",
            color = Muted,
            fontSize = 12.sp,
        )
    }
}

private fun pinWidget(context: Context) {
    val awm = AppWidgetManager.getInstance(context)
    if (awm.isRequestPinAppWidgetSupported) {
        awm.requestPinAppWidget(ComponentName(context, PlaylistWidgetReceiver::class.java), null, null)
    } else {
        Toast.makeText(context, "Long-press your home screen → Widgets → Maze Island", Toast.LENGTH_LONG).show()
    }
}

// ------------------------------------------------------------------ island

@Composable
private fun IslandCard() {
    val cfg by Prefs.island.collectAsState()
    var picking by remember { mutableStateOf(false) }

    Section("Dynamic Island") {
        ToggleRow("Show island", cfg.enabled) { v -> Prefs.updateIsland { it.copy(enabled = v) } }

        Spacer(Modifier.height(6.dp))
        Text("Camera position", fontWeight = FontWeight.Medium)
        Spacer(Modifier.height(6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("LEFT" to "Left corner", "CENTER" to "Middle", "RIGHT" to "Right corner").forEach { (key, label) ->
                StyleChip(label, cfg.cameraPosition == key, Modifier.weight(1f)) {
                    Prefs.updateIsland { it.copy(cameraPosition = key) }
                    IslandPreview.show(PreviewMode.GLOW)
                    IslandPreview.release(2_000)
                }
            }
        }
        Spacer(Modifier.height(10.dp))
        Text("Style", fontWeight = FontWeight.Medium)
        Spacer(Modifier.height(6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            StyleChip("Always-on bar", cfg.style == IslandStyle.BAR, Modifier.weight(1f)) {
                Prefs.updateIsland { it.copy(style = IslandStyle.BAR) }
            }
            StyleChip("Hidden until needed", cfg.style == IslandStyle.HIDDEN, Modifier.weight(1f)) {
                Prefs.updateIsland { it.copy(style = IslandStyle.HIDDEN) }
            }
        }
        Text(
            if (cfg.style == IslandStyle.BAR) "A black pill always sits around the camera."
            else "Only the camera shows; the island grows out to the sides when something happens.",
            color = Muted,
            fontSize = 12.sp,
            modifier = Modifier.padding(top = 4.dp, bottom = 6.dp),
        )

        RealStatusBarRow(cfg.realStatusBar)
        if (!cfg.realStatusBar) ToggleRow("Status bar in the open island", cfg.statusInIsland) { v ->
            Prefs.updateIsland { it.copy(statusInIsland = v) }
            IslandPreview.show(PreviewMode.EXPANDED)
            IslandPreview.release(2_500)
        }
        if (!cfg.realStatusBar && cfg.statusInIsland) {
            Text("Status bar look", fontSize = 13.sp, color = Muted, modifier = Modifier.padding(top = 2.dp, bottom = 6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf("IOS" to "iOS", "PIXEL" to "Pixel", "SAMSUNG" to "Samsung").forEach { (key, label) ->
                    StyleChip(label, cfg.statusStyle == key, Modifier.weight(1f)) {
                        Prefs.updateIsland { it.copy(statusStyle = key) }
                        IslandPreview.show(PreviewMode.EXPANDED)
                        IslandPreview.release(2_500)
                    }
                }
            }
            ToggleRow("Mobile signal", cfg.statusShowSignal) { v -> Prefs.updateIsland { it.copy(statusShowSignal = v) } }
            ToggleRow("Wi-Fi", cfg.statusShowWifi) { v -> Prefs.updateIsland { it.copy(statusShowWifi = v) } }
            ToggleRow("Bluetooth (when a device is connected)", cfg.statusShowBluetooth) { v ->
                Prefs.updateIsland { it.copy(statusShowBluetooth = v) }
            }
        }
        ToggleRow("Monochrome (white instead of colors, except music & charging)", cfg.monochrome) { v ->
            Prefs.updateIsland { it.copy(monochrome = v) }
        }
        ToggleRow("Show notifications in the island", cfg.islandNotifications) { v ->
            Prefs.updateIsland { it.copy(islandNotifications = v) }
        }
        if (cfg.islandNotifications) {
            ToggleRow("Pop up all notifications (not just messages)", cfg.showAllNotifications) { v ->
                Prefs.updateIsland { it.copy(showAllNotifications = v) }
            }
            PopupReplacementRow(cfg.hideSystemPopups)
        } else {
            Text("Notifications use Android's normal pop-ups.", color = Muted, fontSize = 12.sp)
        }

        Spacer(Modifier.height(8.dp))
        Text("Position & size", fontWeight = FontWeight.Medium)
        Text("Line it up with your camera hole. Changes apply live.", color = Muted, fontSize = 12.sp)
        LabeledSlider("Left / right", cfg.offsetX, -150f..150f) { v -> Prefs.updateIsland { it.copy(offsetX = v) } }
        LabeledSlider("Up / down", cfg.offsetY, -30f..80f) { v -> Prefs.updateIsland { it.copy(offsetY = v) } }
        LabeledSlider("Width", cfg.width, 60f..240f) { v -> Prefs.updateIsland { it.copy(width = v) } }
        LabeledSlider("Height", cfg.height, 20f..60f) { v -> Prefs.updateIsland { it.copy(height = v) } }

        Spacer(Modifier.height(10.dp))
        Text("Expanded island", fontWeight = FontWeight.Medium)
        Text("The island opens while you drag these.", color = Muted, fontSize = 12.sp)
        LabeledSlider("Side padding", cfg.expandedMargin, 0f..48f, PreviewMode.EXPANDED) { v ->
            Prefs.updateIsland { it.copy(expandedMargin = v) }
        }
        LabeledSlider("Corner bevel", cfg.expandedCorner, 8f..56f, PreviewMode.EXPANDED) { v ->
            Prefs.updateIsland { it.copy(expandedCorner = v) }
        }

        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("App menu", fontWeight = FontWeight.Medium)
                Text(
                    "Swipe to it from the music tab. ${cfg.menuApps.size} chosen (first 9 shown).",
                    color = Muted,
                    fontSize = 12.sp,
                )
            }
            OutlinedButton(onClick = { picking = true }) { Text("Choose") }
        }
        ToggleRow("Show Settings button in the island", cfg.showSettingsTile) { v ->
            Prefs.updateIsland { it.copy(showSettingsTile = v) }
            flashAppsPreview()
        }
        ToggleRow("Themed icons (match Pixel's themed icons)", cfg.themedIcons) { v ->
            Prefs.updateIsland { it.copy(themedIcons = v) }
            flashAppsPreview()
        }
        ToggleRow("Black & white icons", cfg.appGrayscale) { v ->
            Prefs.updateIsland { it.copy(appGrayscale = v) }
            flashAppsPreview()
        }
        ToggleRow("Show app names", cfg.appLabels) { v ->
            Prefs.updateIsland { it.copy(appLabels = v) }
            flashAppsPreview()
        }
        LabeledSlider("Icon brightness", cfg.appBrightness * 100f, 30f..120f, PreviewMode.APPS, unit = "%") { v ->
            Prefs.updateIsland { it.copy(appBrightness = v / 100f) }
        }
        LabeledSlider("Icon size", cfg.appIconSize, 32f..60f, PreviewMode.APPS) { v ->
            Prefs.updateIsland { it.copy(appIconSize = v) }
        }
        LabeledSlider("Icons per row", cfg.appColumns.toFloat(), 3f..7f, PreviewMode.APPS, unit = "", steps = 3) { v ->
            Prefs.updateIsland { it.copy(appColumns = v.roundToInt()) }
        }
    }

    if (picking) {
        AppPickerDialog(
            selected = cfg.menuApps,
            themed = cfg.themedIcons,
            onDismiss = { picking = false },
            onSave = { chosen ->
                Prefs.updateIsland { it.copy(menuApps = chosen) }
                picking = false
            },
        )
    }
}

@Composable
private fun StyleChip(label: String, selected: Boolean, modifier: Modifier, onClick: () -> Unit) {
    if (selected) {
        Button(onClick = onClick, modifier = modifier) { Text(label, fontSize = 13.sp, maxLines = 1) }
    } else {
        OutlinedButton(onClick = onClick, modifier = modifier) { Text(label, fontSize = 13.sp, maxLines = 1) }
    }
}

@Composable
private fun PopupReplacementRow(enabled: Boolean) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(HeadsUp.canControl(context)) }
    LifecycleResumeEffect(Unit) {
        allowed = HeadsUp.canControl(context)
        onPauseOrDispose { }
    }
    ToggleRow("Hide the normal notification pop-ups", enabled && allowed) { v ->
        if (!allowed) return@ToggleRow
        Prefs.updateIsland { it.copy(hideSystemPopups = v) }
        if (!v) HeadsUp.setSystemPopups(context, enabled = true)
    }
    if (!allowed) {
        val cmd = HeadsUp.grantCommand(context)
        Text(
            "Android only lets a computer grant this. With your phone plugged in (USB debugging on), run once:",
            color = Muted,
            fontSize = 12.sp,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            cmd,
            fontFamily = FontFamily.Monospace,
            fontSize = 12.sp,
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(10.dp))
                .background(MaterialTheme.colorScheme.surfaceVariant)
                .padding(10.dp),
        )
        Spacer(Modifier.height(6.dp))
        OutlinedButton(onClick = {
            val cm = context.getSystemService(ClipboardManager::class.java)
            cm.setPrimaryClip(ClipData.newPlainText("adb command", cmd))
            Toast.makeText(context, "Copied", Toast.LENGTH_SHORT).show()
        }) { Text("Copy command") }
    } else {
        Text(
            "Notifications still go to the shade and lock screen; only the banner is replaced by the island.",
            color = Muted,
            fontSize = 12.sp,
        )
    }
}

@Composable
private fun ToggleRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().clickable { onChange(!checked) }.padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = onChange)
    }
}

@Composable
private fun LabeledSlider(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    preview: PreviewMode = PreviewMode.GLOW,
    unit: String = " dp",
    steps: Int = 0,
    onChange: (Float) -> Unit,
) {
    Column(Modifier.padding(top = 6.dp)) {
        Row {
            Text(label, fontSize = 13.sp, modifier = Modifier.weight(1f))
            Text("${value.roundToInt()}$unit", fontSize = 13.sp, color = Muted)
        }
        Slider(
            value = value,
            onValueChange = {
                IslandPreview.show(preview)
                onChange(it)
            },
            onValueChangeFinished = { IslandPreview.release() },
            valueRange = range,
            steps = steps,
        )
    }
}

@Composable
private fun AppPickerDialog(
    selected: List<String>,
    themed: Boolean,
    onDismiss: () -> Unit,
    onSave: (List<String>) -> Unit,
) {
    val context = LocalContext.current
    val apps by produceState(initialValue = emptyList<AppEntry>()) {
        value = withContext(Dispatchers.IO) { Apps.launchable(context, themed) }
    }
    val chosen = remember { mutableStateListOf<String>().apply { addAll(selected) } }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Island app menu") },
        text = {
            if (apps.isEmpty()) {
                Box(Modifier.fillMaxWidth().height(120.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator()
                }
            } else {
                LazyColumn(Modifier.heightIn(max = 440.dp)) {
                    items(apps, key = { it.packageName }) { app ->
                        val isOn = app.packageName in chosen
                        val toggle = {
                            if (isOn) chosen.remove(app.packageName) else chosen.add(app.packageName)
                            Unit
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth().clickable(onClick = toggle).padding(vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Image(app.icon, contentDescription = null, modifier = Modifier.size(36.dp))
                            Spacer(Modifier.width(12.dp))
                            Text(app.label, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Checkbox(checked = isOn, onCheckedChange = { toggle() })
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = { onSave(chosen.toList()) }) { Text("Save") } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}

/** Briefly opens the island on the app tab so a toggle's effect is visible. */
private fun flashAppsPreview() {
    IslandPreview.show(PreviewMode.APPS)
    IslandPreview.release(2_000)
}

// ---------------------------------------------------------------- doorbell

@Composable
private fun DoorbellCard() {
    val context = LocalContext.current
    val cfg by Prefs.island.collectAsState()
    var latest by remember { mutableStateOf<DoorbellStore.Event?>(null) }
    LifecycleResumeEffect(Unit) {
        latest = DoorbellStore.latest(context)
        onPauseOrDispose { }
    }
    val hasHomeApp = remember { DoorbellStore.openAppIntent(context) != null }

    Section("Doorbell camera") {
        Text(
            "Uses the snapshots the Google Home app attaches to doorbell and camera alerts, so there's " +
                "nothing to link. Make sure Google Home's doorbell notifications are on.",
            color = Muted,
            fontSize = 13.sp,
        )
        if (!hasHomeApp) {
            Spacer(Modifier.height(6.dp))
            Text("Google Home app not found on this phone.", color = Color(0xFFFFB4A9), fontSize = 13.sp)
        }
        Spacer(Modifier.height(8.dp))
        ToggleRow("Show on the Spotify widget for 2 min after a ring", cfg.doorbellTakeover) { v ->
            Prefs.updateIsland { it.copy(doorbellTakeover = v) }
        }
        latest?.let { e ->
            Spacer(Modifier.height(6.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                CoverImage(e.snapshot, 56)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text("Last event", color = Muted, fontSize = 12.sp)
                    Text(e.title.ifBlank { "Doorbell" }, fontWeight = FontWeight.SemiBold, maxLines = 1)
                    Text(
                        android.text.format.DateFormat.getTimeFormat(context).format(java.util.Date(e.time)),
                        color = Muted,
                        fontSize = 12.sp,
                    )
                }
            }
        }
        Spacer(Modifier.height(10.dp))
        FilledTonalButton(onClick = {
            val awm = AppWidgetManager.getInstance(context)
            if (awm.isRequestPinAppWidgetSupported) {
                awm.requestPinAppWidget(ComponentName(context, DoorbellWidgetReceiver::class.java), null, null)
            }
        }) { Text("Add doorbell widget") }
    }
}

// ---------------------------------------------------------- quick controls

@Composable
private fun ControlsCard() {
    val context = LocalContext.current
    val cfg by Prefs.island.collectAsState()
    var canWrite by remember { mutableStateOf(Controls.canWriteSettings(context)) }
    var hasPolicy by remember { mutableStateOf(Controls.hasPolicyAccess(context)) }
    LifecycleResumeEffect(Unit) {
        canWrite = Controls.canWriteSettings(context)
        hasPolicy = Controls.hasPolicyAccess(context)
        onPauseOrDispose { }
    }
    val chosen = cfg.controls.mapNotNull { runCatching { ControlKind.valueOf(it) }.getOrNull() }
    val btLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) BtDevices.start(context)
    }

    Section("Island quick controls") {
        Text(
            "Shown at the top of the island's app tab. Sliders go on top, buttons sit in the grid with your apps.",
            color = Muted,
            fontSize = 13.sp,
        )
        Spacer(Modifier.height(6.dp))
        ControlKind.entries.forEach { kind ->
            val on = kind in chosen
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable {
                        val next = if (on) chosen - kind else chosen + kind
                        Prefs.updateIsland { it.copy(controls = next.map { k -> k.name }) }
                        if (!on && kind.needsBluetooth) {
                            if (BtDevices.hasPermission(context)) BtDevices.start(context)
                            else if (Build.VERSION.SDK_INT >= 31) btLauncher.launch(Manifest.permission.BLUETOOTH_CONNECT)
                        }
                        flashAppsPreview()
                    }
                    .padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Image(
                    painter = painterResource(kind.icon),
                    contentDescription = null,
                    modifier = Modifier.size(22.dp),
                    colorFilter = ColorFilter.tint(if (on) MaterialTheme.colorScheme.primary else Muted),
                )
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(kind.label)
                    if (kind.isSlider) Text("Slider", color = Muted, fontSize = 11.sp)
                }
                Checkbox(checked = on, onCheckedChange = null)
            }
        }

        val needWrite = chosen.any { it.needsWriteSettings } && !canWrite
        val needPolicy = chosen.any { it.needsPolicyAccess } && !hasPolicy
        if (needWrite || needPolicy) {
            Spacer(Modifier.height(8.dp))
            Text("A couple of controls need one more permission:", color = Muted, fontSize = 13.sp)
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (needWrite) {
                    Button(onClick = { context.startActivity(Controls.writeSettingsIntent(context)) }) {
                        Text("Modify system settings", fontSize = 12.sp)
                    }
                }
                if (needPolicy) {
                    Button(onClick = { context.startActivity(Controls.policyAccessIntent()) }) {
                        Text("Do Not Disturb access", fontSize = 12.sp)
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- gestures

@Composable
private fun GesturesCard() {
    val cfg by Prefs.island.collectAsState()
    var picking by remember { mutableStateOf(false) }
    val current = Shortcut.from(cfg.doubleTap)
    Section("Gestures") {
        GestureLine("Tap", "Open the island (music, timer, or app menu)")
        GestureLine("Long press", "Open the app that's showing (like tapping on iPhone)")
        GestureLine("Swipe left / right", "Next / previous song while music plays")
        GestureLine("Swipe a notification", "Sideways removes it, up tucks it away")
        GestureLine("📌 on the music card", "Pin it open (tap again to unpin)")
        GestureLine("⧉ on the music card", "Pop the video out into a floating window")
        GestureLine("Share → Play in island", "Plays a YouTube video inside the island")
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Double tap", fontWeight = FontWeight.Medium)
                Text(current.label, color = Muted, fontSize = 13.sp)
            }
            OutlinedButton(onClick = { picking = true }) { Text("Change") }
        }
    }
    if (picking) {
        AlertDialog(
            onDismissRequest = { picking = false },
            title = { Text("Double tap does…") },
            text = {
                LazyColumn(Modifier.heightIn(max = 440.dp)) {
                    items(Shortcut.entries.filter { it.available }) { sc ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    Prefs.updateIsland { it.copy(doubleTap = sc.name) }
                                    picking = false
                                }
                                .padding(vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Image(
                                painter = painterResource(sc.icon),
                                contentDescription = null,
                                modifier = Modifier.size(20.dp),
                                colorFilter = ColorFilter.tint(if (sc == current) MaterialTheme.colorScheme.primary else Muted),
                            )
                            Spacer(Modifier.width(12.dp))
                            Text(sc.label, modifier = Modifier.weight(1f))
                            if (sc == current) Text("✓", color = MaterialTheme.colorScheme.primary)
                        }
                    }
                }
            },
            confirmButton = { TextButton(onClick = { picking = false }) { Text("Close") } },
        )
    }
}

@Composable
private fun GestureLine(gesture: String, what: String) {
    Row(Modifier.padding(vertical = 3.dp)) {
        Text(gesture, fontWeight = FontWeight.Medium, fontSize = 14.sp, modifier = Modifier.width(130.dp))
        Text(what, color = Muted, fontSize = 13.sp)
    }
}

// ------------------------------------------------- live activities + alerts

@Composable
private fun LiveCard() {
    val context = LocalContext.current
    val cfg by Prefs.island.collectAsState()
    val btLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        Prefs.updateIsland { it.copy(alertBluetooth = granted) }
        if (granted) BtDevices.start(context)
    }
    Section("Live activities & alerts") {
        ToggleRow("Live activities (timers, calls, navigation)", cfg.liveActivities) { v ->
            Prefs.updateIsland { it.copy(liveActivities = v) }
        }
        Text(
            "Running timers and stopwatches, calls and navigation stay in the island. With music " +
                "playing too, the music moves into a small bubble next to it, like on iPhone.",
            color = Muted,
            fontSize = 12.sp,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            "Android 16 and Samsung also show their own timer pill in the status bar. To hide it, " +
                "turn off \"Live updates\" (Samsung: \"Live notifications\") for the Clock app. " +
                "The island keeps working. The green call chip can't be turned off.",
            color = Muted,
            fontSize = 12.sp,
        )
        val clockPkg = remember {
            listOf("com.google.android.deskclock", "com.sec.android.app.clockpackage", "com.android.deskclock")
                .firstOrNull { pkg -> runCatching { context.packageManager.getPackageInfo(pkg, 0) }.isSuccess }
        }
        if (clockPkg != null) {
            OutlinedButton(onClick = {
                runCatching {
                    context.startActivity(
                        android.content.Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                            .putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, clockPkg)
                            .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
                    )
                }
            }) { Text("Open Clock notification settings") }
        }
        Spacer(Modifier.height(10.dp))
        Text("Quick alerts", fontWeight = FontWeight.Medium)
        ToggleRow("Charging", cfg.alertCharging) { v -> Prefs.updateIsland { it.copy(alertCharging = v) } }
        ToggleRow("Low battery (20%, 10%, 5%)", cfg.alertLowBattery) { v -> Prefs.updateIsland { it.copy(alertLowBattery = v) } }
        ToggleRow("Sound / vibrate / silent", cfg.alertRinger) { v -> Prefs.updateIsland { it.copy(alertRinger = v) } }
        ToggleRow("Do Not Disturb", cfg.alertDnd) { v -> Prefs.updateIsland { it.copy(alertDnd = v) } }
        ToggleRow("Unlocked", cfg.alertUnlock) { v -> Prefs.updateIsland { it.copy(alertUnlock = v) } }
        ToggleRow("Bluetooth device connected", cfg.alertBluetooth) { v ->
            if (v && Build.VERSION.SDK_INT >= 31 &&
                context.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED
            ) {
                btLauncher.launch(Manifest.permission.BLUETOOTH_CONNECT)
            } else {
                Prefs.updateIsland { it.copy(alertBluetooth = v) }
            }
        }
        Text(
            "Turning alerts or the Bluetooth permission on takes effect after toggling the island's " +
                "accessibility service off and on (or a restart).",
            color = Muted,
            fontSize = 11.sp,
        )
    }
}

@Composable
private fun RealStatusBarRow(enabled: Boolean) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(Settings.canDrawOverlays(context)) }
    LifecycleResumeEffect(Unit) {
        allowed = Settings.canDrawOverlays(context)
        onPauseOrDispose { }
    }
    ToggleRow("Show the real status bar on top of the island", enabled && allowed) { v ->
        if (v && !allowed) {
            context.startActivity(
                Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${context.packageName}"))
            )
        } else {
            Prefs.updateIsland { it.copy(realStatusBar = v) }
            IslandPreview.show(PreviewMode.EXPANDED)
            IslandPreview.release(2_500)
        }
    }
    val layer by LayerStatus.text.collectAsState()
    if (enabled && allowed) {
        Text(layer, color = if (layer == LayerStatus.UNDER) SpotifyGreen else MaterialTheme.colorScheme.error, fontSize = 12.sp)
    }
    Text(
        if (!allowed) "Needs \"Display over other apps\": tap the switch, allow it, come back and tap it again."
        else "Android's own clock, signal and battery show over the island. In apps with a light top bar " +
            "Android makes those icons dark, so they're hard to see on the black island there.",
        color = Muted,
        fontSize = 12.sp,
    )
}

// -------------------------------------------------------------- extra tabs

@Composable
private fun TabsCard() {
    val context = LocalContext.current
    val cfg by Prefs.island.collectAsState()
    fun has(p: String) = context.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED
    val locationLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        Prefs.updateIsland { c -> c.copy(tabWeather = true) }
    }
    val contactsLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        Prefs.updateIsland { c -> c.copy(tabContacts = ok) }
    }
    val callLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }
    val cameraLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        Prefs.updateIsland { c -> c.copy(tabCamera = ok) }
    }
    var city by remember { mutableStateOf(cfg.weatherCity) }

    Section("Island tabs") {
        Text("Extra pages you can swipe to after the app menu.", color = Muted, fontSize = 13.sp)
        Spacer(Modifier.height(6.dp))

        ToggleRow("Weather", cfg.tabWeather) { v ->
            if (v && cfg.weatherCity.isBlank() && !has(Manifest.permission.ACCESS_COARSE_LOCATION)) {
                locationLauncher.launch(Manifest.permission.ACCESS_COARSE_LOCATION)
            } else {
                Prefs.updateIsland { it.copy(tabWeather = v) }
            }
        }
        if (cfg.tabWeather) {
            OutlinedTextField(
                value = city,
                onValueChange = {
                    city = it
                    Prefs.updateIsland { c -> c.copy(weatherCity = it.trim()) }
                },
                label = { Text("City (leave empty to use your location)") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth().padding(bottom = 6.dp),
            )
        }

        ToggleRow("Contacts (call & text)", cfg.tabContacts) { v ->
            if (v && !has(Manifest.permission.READ_CONTACTS)) contactsLauncher.launch(Manifest.permission.READ_CONTACTS)
            else Prefs.updateIsland { it.copy(tabContacts = v) }
        }
        if (cfg.tabContacts && !has(Manifest.permission.CALL_PHONE)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "Calls open the dialer first. Allow phone calls to call straight away.",
                    color = Muted,
                    fontSize = 12.sp,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { callLauncher.launch(Manifest.permission.CALL_PHONE) }) { Text("Allow") }
            }
        }

        ToggleRow("Camera mirror & selfies", cfg.tabCamera) { v ->
            if (v && !has(Manifest.permission.CAMERA)) cameraLauncher.launch(Manifest.permission.CAMERA)
            else Prefs.updateIsland { it.copy(tabCamera = v) }
        }
        if (cfg.tabCamera) {
            Text(
                "Uses the front camera only while that tab is showing. Selfies go to Photos › Maze Island.",
                color = Muted,
                fontSize = 12.sp,
            )
        }
    }
}
