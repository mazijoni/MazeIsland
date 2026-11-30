package com.mazedev.island.island

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import kotlinx.coroutines.delay

/**
 * Low-cost replacements for always-running animations and tickers in the overlay.
 *
 * The island lives in a window on top of every app, so anything that redraws it every vsync
 * (60–120 times a second) costs GPU time and keeps the whole screen at its highest refresh
 * rate, which is what made the rest of the phone feel laggy. These run at a capped rate,
 * stop completely when [running] is false, and wait for a real frame before each step, so
 * they also pause on their own while the screen is off.
 */

/**
 * Seconds since start, stepped at most [fps] times a second. Read `.value` inside a draw
 * lambda (drawBehind / graphicsLayer) so each step only redraws, never recomposes or re-lays out.
 */
@Composable
fun rememberAnimSeconds(running: Boolean, fps: Int = 24): State<Float> {
    val t = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(running, fps) {
        if (!running) return@LaunchedEffect
        val stepMs = 1_000L / fps.coerceIn(1, 60)
        var start = -1L
        while (true) {
            withFrameNanos { now ->
                if (start < 0) start = now - (t.floatValue * 1e9f).toLong()
                t.floatValue = (now - start) / 1e9f
            }
            delay(stepMs)
        }
    }
    return t
}

/**
 * Wall-clock millis that ticks once per second, right on the second boundary (enough for
 * timers that show seconds, at half the wake-ups of a 500 ms loop). Pauses while the screen is off.
 */
@Composable
fun rememberSecondClock(): State<Long> {
    val t = remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            withFrameNanos { }
            val now = System.currentTimeMillis()
            t.longValue = now
            delay(1_000L - now % 1_000L + 5L)
        }
    }
    return t
}
