package dev.orgsync.android.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.temporal.TemporalAdjusters
import uniffi.orgsync_mobile.AgendaItem
import uniffi.orgsync_mobile.AgendaKindItem

private val headerFormat = DateTimeFormatter.ofPattern("EEEE d MMMM")
private val rangeFormat = DateTimeFormatter.ofPattern("d MMM")

fun AgendaItem.label(): String = when (kind) {
    AgendaKindItem.DEADLINE_OVERDUE -> "Deadline ${days}d ago"
    AgendaKindItem.DEADLINE -> "Deadline"
    AgendaKindItem.DEADLINE_UPCOMING -> "Due in ${days}d"
    AgendaKindItem.SCHEDULED_PAST -> "Scheduled ${days}d ago"
    AgendaKindItem.SCHEDULED -> "Scheduled"
    AgendaKindItem.EVENT -> "Event"
}

private fun AgendaItem.timeRange(): String? = time?.let { start -> endTime?.let { "$start–$it" } ?: start }

@Composable
private fun AgendaItem.tint() = when (kind) {
    AgendaKindItem.DEADLINE_OVERDUE -> StatusColors.critical
    AgendaKindItem.DEADLINE, AgendaKindItem.DEADLINE_UPCOMING -> StatusColors.serious
    else -> MaterialTheme.colorScheme.onSurfaceVariant
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AgendaScreen(onOpenNode: (String) -> Unit) {
    val today = LocalDate.now()
    val thisWeek = today.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))
    var start by rememberSaveable { mutableStateOf(thisWeek.toEpochDay()) }
    val from = LocalDate.ofEpochDay(start)
    val to = from.plusDays(6)
    val items = rememberQuery(from, to) { it.agenda(from.toString(), to.toString(), today.toString()) }
    val edit = rememberEditor()
    val byDay = items.orEmpty().groupBy { it.date }
    val cardColor = MaterialTheme.colorScheme.surfaceContainerLow

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Agenda") },
                actions = {
                    IconButton(onClick = { start -= 7 }) { Icon(Icons.AutoMirrored.Outlined.KeyboardArrowLeft, "Previous week") }
                    TextButton(onClick = { start = thisWeek.toEpochDay() }) {
                        Text("${from.format(rangeFormat)} – ${to.format(rangeFormat)}")
                    }
                    IconButton(onClick = { start += 7 }) { Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, "Next week") }
                    SyncAction()
                },
            )
        },
    ) { padding ->
        LazyColumn(Modifier.fillMaxSize().padding(padding)) {
            for (offset in 0L..6L) {
                val day = from.plusDays(offset)
                val entries = byDay[day.toString()].orEmpty().groupBy { it.node.id }.values.toList()
                item(key = "header-$day") {
                    Row(
                        Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            day.format(headerFormat),
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = if (day == today) FontWeight.Bold else FontWeight.Medium,
                            color = if (day == today) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.weight(1f),
                        )
                        if (day == today) Text("Today", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                    }
                }
                if (entries.isEmpty()) {
                    item(key = "empty-$day") {
                        Text(
                            "Nothing planned",
                            Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                itemsIndexed(entries, key = { _, group -> "${day}-${group.first().node.id}" }) { index, group ->
                    val entry = group.first()
                    NodeRow(
                        item = entry.node,
                        emphasized = false,
                        context = (listOf(entry.path) + entry.node.ancestors).joinToString("  ›  "),
                        onToggle = { edit { replica -> replica.toggleDone(entry.node.id) } },
                        onClick = { onOpenNode(entry.node.id) },
                        modifier = Modifier.groupCard(first = index == 0, last = index == entries.lastIndex, color = cardColor),
                        trailing = {
                            Column(horizontalAlignment = Alignment.End, modifier = Modifier.padding(top = 10.dp, start = 8.dp)) {
                                group.sortedBy { it.kind.ordinal }.forEach {
                                    Text(
                                        listOfNotNull(it.timeRange(), it.label()).joinToString(" · "),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = it.tint(),
                                    )
                                }
                            }
                        },
                    )
                }
            }
        }
    }
}
