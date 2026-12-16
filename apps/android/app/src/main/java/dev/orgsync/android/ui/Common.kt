package dev.orgsync.android.ui

import androidx.compose.foundation.background
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.clip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AlarmOn
import androidx.compose.material.icons.outlined.CalendarToday
import androidx.compose.material.icons.outlined.Event
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.orgsync.android.repository
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import kotlinx.coroutines.launch
import uniffi.orgsync_mobile.MobileException
import uniffi.orgsync_mobile.NodeItem
import uniffi.orgsync_mobile.Replica
import uniffi.orgsync_mobile.Stamp

val LocalSnackbar = staticCompositionLocalOf { SnackbarHostState() }

@Composable
fun <T> rememberQuery(vararg keys: Any?, block: (Replica) -> T): T? {
    val repository = LocalContext.current.repository
    val version by repository.changes.collectAsStateWithLifecycle()
    var value by remember(*keys) { mutableStateOf<T?>(null) }
    LaunchedEffect(version, *keys) {
        value = runCatching { repository.read(block) }.getOrNull()
    }
    return value
}

class Editor(private val run: ((Replica) -> Unit, () -> Unit) -> Unit) {
    operator fun invoke(onSuccess: () -> Unit = {}, block: (Replica) -> Unit) = run(block, onSuccess)
}

@Composable
fun rememberEditor(): Editor {
    val repository = LocalContext.current.repository
    val snackbar = LocalSnackbar.current
    val scope = rememberCoroutineScope()
    return remember(repository, snackbar, scope) {
        Editor { block, onSuccess ->
            scope.launch {
                repository.edit(block)
                    .onSuccess { onSuccess() }
                    .onFailure { snackbar.showSnackbar(it.describe()) }
            }
        }
    }
}

fun Throwable.describe(): String = when (this) {
    is MobileException.NotConfigured -> "Not connected to a server"
    is MobileException.NotFound -> "This heading no longer exists"
    is MobileException.Invalid -> reason
    is MobileException.Server -> reason
    is MobileException.Storage -> reason
    else -> message?.takeIf { it.isNotBlank() } ?: toString()
}

private val dayFormat = DateTimeFormatter.ofPattern("EEE d MMM")

fun Stamp.describe(): String = buildString {
    append(LocalDate.parse(date).format(dayFormat))
    time?.let { append(" $it") }
    repeater?.let { append(" $it") }
}

@Composable
fun KeywordBadge(keyword: String?, done: Boolean) {
    if (keyword == null) return
    val scheme = MaterialTheme.colorScheme
    val (container, content) = when {
        done -> scheme.surfaceContainerHighest to scheme.onSurfaceVariant
        keyword == "TODO" -> scheme.primaryContainer to scheme.onPrimaryContainer
        else -> scheme.tertiaryContainer to scheme.onTertiaryContainer
    }
    Pill(keyword, container, content)
}

@Composable
fun PriorityBadge(priority: String?) {
    if (priority == null) return
    val scheme = MaterialTheme.colorScheme
    val (container, content) = when (priority) {
        "A" -> scheme.errorContainer to scheme.onErrorContainer
        "B" -> scheme.secondaryContainer to scheme.onSecondaryContainer
        else -> scheme.surfaceContainerHighest to scheme.onSurfaceVariant
    }
    Pill(priority, container, content)
}

@Composable
private fun Pill(text: String, container: Color, content: Color) {
    Text(
        text,
        modifier = Modifier
            .background(container, RoundedCornerShape(6.dp))
            .padding(horizontal = 6.dp, vertical = 2.dp),
        style = MaterialTheme.typography.labelSmall,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.4.sp,
        color = content,
    )
}

@Composable
fun TagChip(tag: String) {
    Text(
        "#$tag",
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.primary,
    )
}

@Composable
fun PlanningLine(item: NodeItem, today: LocalDate = LocalDate.now()) {
    val scheduled = item.scheduled
    val deadline = item.deadline
    if (scheduled == null && deadline == null) return
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        scheduled?.let { IconText(Icons.Outlined.CalendarToday, it.describe(), null) }
        deadline?.let {
            val days = ChronoUnit.DAYS.between(today, LocalDate.parse(it.date))
            when {
                !item.isDone && days < 0 -> IconText(Icons.Outlined.WarningAmber, "Overdue ${-days}d · ${it.describe()}", StatusColors.critical)
                !item.isDone && days <= 7 -> IconText(
                    Icons.Outlined.AlarmOn,
                    (if (days == 0L) "Due today" else "Due in ${days}d") + " · ${it.describe()}",
                    StatusColors.serious,
                )
                else -> IconText(Icons.Outlined.Event, it.describe(), null)
            }
        }
    }
}

@Composable
fun IconText(icon: ImageVector, text: String, tint: Color?) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, null, Modifier.size(14.dp), tint = tint ?: MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.width(4.dp))
        Text(
            text,
            style = MaterialTheme.typography.labelMedium,
            color = if (tint != null) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
fun SubtaskProgress(done: UInt, total: UInt) {
    if (total == 0u) return
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        LinearProgressIndicator(
            progress = { done.toFloat() / total.toFloat() },
            modifier = Modifier.width(40.dp).height(4.dp),
            drawStopIndicator = {},
            gapSize = 0.dp,
        )
        Text("$done/$total", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

fun treeGuides(depths: List<Int>): List<BooleanArray> {
    val open = BooleanArray((depths.maxOrNull() ?: 0) + 1)
    val result = MutableList(depths.size) { BooleanArray(0) }
    for (index in depths.indices.reversed()) {
        val depth = depths[index]
        result[index] = BooleanArray(depth) { open[it] }
        for (level in depth until open.size) open[level] = false
        if (depth > 0) open[depth - 1] = true
    }
    return result
}

private val rowStart = 8.dp
private val indentStep = 22.dp
private val checkCenter = 20.dp
private val rowTop = 4.dp

private fun Modifier.guides(depth: Int, continues: BooleanArray?, leadingWidth: Dp, color: Color): Modifier =
    if (depth == 0 || continues == null) this else drawBehind {
        val stroke = 1.5.dp.toPx()
        fun x(level: Int) = (rowStart + leadingWidth + indentStep * level + checkCenter).toPx()
        val elbow = (rowTop + checkCenter).toPx()
        for (level in 0 until depth - 1) {
            if (continues[level]) drawLine(color, Offset(x(level), 0f), Offset(x(level), size.height), stroke)
        }
        val parent = x(depth - 1)
        drawLine(color, Offset(parent, 0f), Offset(parent, if (continues[depth - 1]) size.height else elbow), stroke)
        drawLine(color, Offset(parent, elbow), Offset(x(depth) - 13.dp.toPx(), elbow), stroke)
    }

fun Modifier.groupCard(first: Boolean, last: Boolean, color: Color): Modifier {
    val radius = 16.dp
    val shape = RoundedCornerShape(
        topStart = if (first) radius else 0.dp,
        topEnd = if (first) radius else 0.dp,
        bottomStart = if (last) radius else 0.dp,
        bottomEnd = if (last) radius else 0.dp,
    )
    return fillMaxWidth()
        .padding(start = 12.dp, end = 12.dp, top = if (first) 6.dp else 0.dp, bottom = if (last) 6.dp else 0.dp)
        .clip(shape)
        .background(color)
        .padding(top = if (first) 4.dp else 0.dp, bottom = if (last) 4.dp else 0.dp)
}

@Composable
fun GroupHeader(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier = modifier.padding(start = 16.dp, end = 16.dp, top = 6.dp),
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

@Composable
fun NodeRow(
    item: NodeItem,
    onToggle: () -> Unit,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    depth: Int = 0,
    continues: BooleanArray? = null,
    emphasized: Boolean = depth == 0,
    context: String? = null,
    showBody: Boolean = false,
    onLongClick: (() -> Unit)? = null,
    leadingWidth: Dp = 0.dp,
    leading: (@Composable () -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val guideColor = MaterialTheme.colorScheme.outlineVariant
    Row(
        modifier = modifier
            .fillMaxWidth()
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
            .guides(depth, continues, leadingWidth, guideColor)
            .padding(start = rowStart + indentStep * depth, end = 8.dp, top = rowTop, bottom = rowTop),
        verticalAlignment = Alignment.Top,
    ) {
        if (leading != null) Box(Modifier.width(leadingWidth)) { leading() }
        Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) {
            if (item.keyword != null) {
                Checkbox(checked = item.isDone, onCheckedChange = { onToggle() })
            } else {
                Box(Modifier.size(7.dp).clip(CircleShape).background(MaterialTheme.colorScheme.outline))
            }
        }
        Column(
            Modifier
                .weight(1f)
                .padding(start = 4.dp, top = 9.dp, bottom = 8.dp),
            verticalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            context?.let {
                Text(
                    it,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                item.title.ifBlank { "Untitled" },
                style = if (emphasized) MaterialTheme.typography.titleMedium else MaterialTheme.typography.bodyLarge,
                fontWeight = if (emphasized) FontWeight.SemiBold else FontWeight.Normal,
                textDecoration = if (item.isDone) TextDecoration.LineThrough else null,
                color = if (item.isDone) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
            )
            val hasMeta = item.keyword != null || item.priority != null || item.tags.isNotEmpty() || item.subtasks > 0u || item.clocks.isNotEmpty()
            if (hasMeta) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                    itemVerticalAlignment = Alignment.CenterVertically,
                ) {
                    KeywordBadge(item.keyword, item.isDone)
                    PriorityBadge(item.priority)
                    SubtaskProgress(item.subtasksDone, item.subtasks)
                    item.tags.forEach { TagChip(it) }
                    ClockedTime(item)
                }
            }
            PlanningLine(item)
            if (showBody && item.body.isNotBlank()) {
                Text(
                    item.body.trim(),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        trailing?.invoke()
    }
}

@Composable
fun EmptyState(text: String, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
        Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
