package dev.orgsync.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Timer
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.Duration
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.delay
import uniffi.orgsync_mobile.NodeItem

private val entryFormat = DateTimeFormatter.ofPattern("EEE d MMM · HH:mm")

@Composable
fun rememberNow(intervalMillis: Long = 1_000): LocalDateTime {
    var now by remember { mutableStateOf(LocalDateTime.now()) }
    LaunchedEffect(intervalMillis) {
        while (true) {
            delay(intervalMillis)
            now = LocalDateTime.now()
        }
    }
    return now
}

fun formatMinutes(minutes: Long): String {
    val hours = minutes / 60
    val rest = minutes % 60
    return when {
        hours == 0L -> "${rest}m"
        rest == 0L -> "${hours}h"
        else -> "${hours}h ${rest}m"
    }
}

private fun formatElapsed(seconds: Long): String {
    val safe = seconds.coerceAtLeast(0)
    return "%d:%02d:%02d".format(safe / 3600, (safe % 3600) / 60, safe % 60)
}

private fun NodeItem.runningSeconds(now: LocalDateTime): Long =
    clockStart?.let { Duration.between(LocalDateTime.parse(it), now).seconds.coerceAtLeast(0) } ?: 0

fun NodeItem.totalMinutes(now: LocalDateTime): Long = clockedMinutes.toLong() + runningSeconds(now) / 60

@Composable
fun ClockedTime(item: NodeItem) {
    if (item.clocks.isEmpty()) return
    val now = if (item.clockStart != null) rememberNow(30_000) else LocalDateTime.now()
    IconText(
        Icons.Outlined.Timer,
        formatMinutes(item.totalMinutes(now)),
        if (item.clockStart != null) StatusColors.good else null,
    )
}

@Composable
fun ClockToggle(item: NodeItem, edit: Editor) {
    val running = item.clockStart != null
    IconButton(onClick = {
        edit { replica -> if (running) replica.clockOut(item.id) else replica.clockIn(item.id) }
    }) {
        if (running) {
            Icon(Icons.Filled.Stop, "Clock out", tint = StatusColors.good)
        } else {
            Icon(Icons.Outlined.PlayArrow, "Clock in", tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
fun ActiveClockBar(onOpen: (String) -> Unit) {
    val active = rememberQuery { it.activeClock() } ?: return
    val edit = rememberEditor()
    val now = rememberNow()
    val elapsed = Duration.between(LocalDateTime.parse(active.start), now).seconds
    Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh) {
        Row(
            Modifier
                .fillMaxWidth()
                .clickable { onOpen(active.node.id) }
                .padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(StatusColors.good))
            Column(Modifier.weight(1f)) {
                Text(active.node.title, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(active.path, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Text(formatElapsed(elapsed), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodyMedium)
            IconButton(onClick = { edit { replica -> replica.clockOut(active.node.id) } }) {
                Icon(Icons.Filled.Stop, "Clock out", tint = StatusColors.good)
            }
        }
    }
}

@Composable
fun ClockSection(item: NodeItem, edit: Editor) {
    val running = item.clockStart != null
    val now = if (running) rememberNow() else LocalDateTime.now()
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Time", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(
                    if (running) "${formatMinutes(item.totalMinutes(now))} · running ${formatElapsed(item.runningSeconds(now))}"
                    else formatMinutes(item.totalMinutes(now)),
                    style = MaterialTheme.typography.bodyLarge,
                )
            }
            FilledTonalButton(onClick = {
                edit { replica -> if (running) replica.clockOut(item.id) else replica.clockIn(item.id) }
            }) {
                Icon(if (running) Icons.Filled.Stop else Icons.Outlined.PlayArrow, null, Modifier.size(18.dp))
                Text(if (running) "Clock out" else "Clock in", Modifier.padding(start = 6.dp))
            }
        }
        item.clocks.take(5).forEach { clock ->
            Row(Modifier.fillMaxWidth()) {
                Text(
                    LocalDateTime.parse(clock.start).format(entryFormat),
                    Modifier.weight(1f),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    if (clock.end == null) "running" else formatMinutes(clock.minutes.toLong()),
                    style = MaterialTheme.typography.bodySmall,
                    fontFamily = FontFamily.Monospace,
                )
            }
        }
    }
}
