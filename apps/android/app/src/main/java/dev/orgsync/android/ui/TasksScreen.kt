package dev.orgsync.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TasksScreen(onOpenNode: (String) -> Unit) {
    var query by rememberSaveable { mutableStateOf("") }
    var includeDone by rememberSaveable { mutableStateOf(false) }
    val items = rememberQuery(query, includeDone) { it.tasks(query, includeDone) }
    val edit = rememberEditor()

    Scaffold(topBar = { TopAppBar(title = { Text("Tasks") }, actions = { SyncAction() }) }) { padding ->
        LazyColumn(Modifier.fillMaxSize().padding(padding)) {
            item(key = "filters") {
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = query,
                        onValueChange = { query = it },
                        placeholder = { Text("Search titles, notes, tags") },
                        leadingIcon = { Icon(Icons.Outlined.Search, null) },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    FilterChip(selected = includeDone, onClick = { includeDone = !includeDone }, label = { Text("Done") })
                }
            }
            val list = items.orEmpty()
            if (items != null && list.isEmpty()) {
                item(key = "empty") { EmptyState("No matching tasks") }
            } else if (list.isNotEmpty()) {
                item(key = "count") {
                    Text(
                        "${list.size} tasks",
                        Modifier.padding(horizontal = 16.dp),
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            items(list, key = { it.id }) { node ->
                NodeRow(
                    item = node,
                    onToggle = { edit { replica -> replica.toggleDone(node.id) } },
                    onClick = { onOpenNode(node.id) },
                )
            }
        }
    }
}
