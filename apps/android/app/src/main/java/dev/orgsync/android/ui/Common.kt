package dev.orgsync.android.ui

import androidx.compose.foundation.background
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
import androidx.compose.material3.Surface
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
import androidx.compose.ui.text.font.FontFamily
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
    Surface(
        shape = RoundedCornerShape(6.dp),
        color = if (done) MaterialTheme.colorScheme.surfaceVariant else MaterialTheme.colorScheme.secondaryContainer,
    ) {
        Text(
            keyword,
            modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp),
            style = MaterialTheme.typography.labelSmall,
            fontFamily = FontFamily.Monospace,
            color = if (done) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSecondaryContainer,
        )
    }
}

@Composable
fun TagChip(tag: String) {
    Text(
        ":$tag:",
        modifier = Modifier
            .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(4.dp))
            .padding(horizontal = 4.dp, vertical = 1.dp),
        style = MaterialTheme.typography.labelSmall,
        fontFamily = FontFamily.Monospace,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
fun PlanningLine(item: NodeItem, today: LocalDate = LocalDate.now()) {
    val scheduled = item.scheduled
    val deadline = item.deadline
    if (scheduled == null && deadline == null) return
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        scheduled?.let { IconText(Icons.Outlined.CalendarToday, it.describe(), null) }
        deadline?.let {
            val days = ChronoUnit.DAYS.between(today, LocalDate.parse(it.date))
            when {
                !item.isDone && days < 0 -> IconText(Icons.Outlined.WarningAmber, "Overdue · ${it.describe()}", StatusColors.critical)
                !item.isDone && days <= 7 -> IconText(
                    Icons.Outlined.AlarmOn,
                    (if (days == 0L) "Due today" else "Due in ${days}d") + " · ${it.describe()}",
                    StatusColors.serious,
                )
                else -> IconText(Icons.Outlined.Event, "Deadline · ${it.describe()}", null)
            }
        }
    }
}

@Composable
private fun IconText(icon: ImageVector, text: String, tint: Color?) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, null, Modifier.size(14.dp), tint = tint ?: MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.width(4.dp))
        Text(
            text,
            style = MaterialTheme.typography.bodySmall,
            color = if (tint != null) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
fun NodeRow(
    item: NodeItem,
    onToggle: () -> Unit,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    indent: Dp = 0.dp,
    showBody: Boolean = false,
    onLongClick: (() -> Unit)? = null,
    leading: (@Composable () -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
            .padding(start = 8.dp + indent, end = 8.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.Top,
    ) {
        leading?.invoke()
        Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) {
            if (item.keyword != null) {
                Checkbox(checked = item.isDone, onCheckedChange = { onToggle() })
            }
        }
        Column(
            Modifier
                .weight(1f)
                .padding(top = 10.dp, bottom = 6.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                KeywordBadge(item.keyword, item.isDone)
                item.priority?.let {
                    Text("[#$it]", style = MaterialTheme.typography.labelMedium, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.SemiBold)
                }
                Text(
                    item.title.ifBlank { "Untitled" },
                    style = MaterialTheme.typography.bodyLarge,
                    fontWeight = if (item.level == 1u && item.keyword == null) FontWeight.SemiBold else FontWeight.Normal,
                    textDecoration = if (item.isDone) TextDecoration.LineThrough else null,
                    color = if (item.isDone) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                )
                item.tags.forEach { TagChip(it) }
            }
            PlanningLine(item)
            if (showBody && item.body.isNotBlank()) {
                Text(
                    item.body.trimEnd(),
                    style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace, lineHeight = 16.sp),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 6,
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
