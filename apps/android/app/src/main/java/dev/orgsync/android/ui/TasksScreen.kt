package dev.orgsync.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import uniffi.orgsync_mobile.TaskGroup

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TasksScreen(onOpenNode: (String) -> Unit) {
    var query by rememberSaveable { mutableStateOf("") }
    var includeDone by rememberSaveable { mutableStateOf(false) }
    val groups = rememberQuery(query, includeDone) { it.tasks(query, includeDone) }
    val edit = rememberEditor()
    val cardColor = MaterialTheme.colorScheme.surfaceContainerLow

    Scaffold(topBar = { TopAppBar(title = { Text("Tasks") }, actions = { SyncAction() }) }) { padding ->
        LazyColumn(
            Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(bottom = 16.dp),
        ) {
            item(key = "filters") {
                TaskFilters(query, { query = it }, includeDone, { includeDone = !includeDone }, groups)
            }
            val list = groups.orEmpty()
            if (groups != null && list.isEmpty()) {
                item(key = "empty") { EmptyState(if (query.isBlank()) "Nothing left to do" else "No matching tasks") }
            }
            list.forEach { group ->
                val root = group.entries.first().node
                val guides = treeGuides(group.entries.map { it.depth.toInt() })
                item(key = "header-${root.id}") {
                    GroupHeader(group.header(), Modifier.groupCard(first = true, last = false, color = cardColor))
                }
                itemsIndexed(group.entries, key = { _, entry -> entry.node.id }) { index, entry ->
                    NodeRow(
                        item = entry.node,
                        depth = entry.depth.toInt(),
                        continues = guides[index],
                        onToggle = { edit { replica -> replica.toggleDone(entry.node.id) } },
                        onClick = { onOpenNode(entry.node.id) },
                        trailing = { ClockToggle(entry.node, edit) },
                        modifier = Modifier.groupCard(first = false, last = index == group.entries.lastIndex, color = cardColor),
                    )
                }
            }
        }
    }
}

private fun TaskGroup.header(): String = (listOf(path) + breadcrumb).joinToString("  ›  ")

@Composable
private fun TaskFilters(
    query: String,
    onQuery: (String) -> Unit,
    includeDone: Boolean,
    onToggleDone: () -> Unit,
    groups: List<TaskGroup>?,
) {
    val count = remember(groups) { groups.orEmpty().sumOf { it.entries.count { entry -> !entry.node.isDone } } }
    TextField(
        value = query,
        onValueChange = onQuery,
        placeholder = { Text("Search tasks, notes, #tags") },
        leadingIcon = { Icon(Icons.Outlined.Search, null) },
        trailingIcon = {
            if (query.isNotEmpty()) IconButton(onClick = { onQuery("") }) { Icon(Icons.Outlined.Close, "Clear") }
        },
        singleLine = true,
        shape = RoundedCornerShape(28.dp),
        colors = TextFieldDefaults.colors(
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
            unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
        ),
        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp),
    )
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            "$count open",
            style = MaterialTheme.typography.labelLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.weight(1f),
        )
        FilterChip(selected = includeDone, onClick = onToggleDone, label = { Text("Show done") })
    }
}
