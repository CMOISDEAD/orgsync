package dev.orgsync.android.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CalendarToday
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import uniffi.orgsync_mobile.Keywords
import uniffi.orgsync_mobile.NodeEdit
import uniffi.orgsync_mobile.NodeItem

private val PRIORITIES = listOf("A", "B", "C")
private val dateLabel = DateTimeFormatter.ofPattern("EEE d MMM yyyy")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NodeEditorScreen(nodeId: String, onDone: () -> Unit) {
    val loaded = rememberQuery(nodeId) { replica ->
        replica.node(nodeId)?.let { node -> node to replica.keywords(node.documentId) }
    }
    val edit = rememberEditor()
    var confirmDelete by remember { mutableStateOf(false) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Edit heading") },
                navigationIcon = { IconButton(onClick = onDone) { Icon(Icons.Outlined.Close, "Close") } },
                actions = {
                    IconButton(onClick = { confirmDelete = true }, enabled = loaded != null) { Icon(Icons.Outlined.Delete, "Delete") }
                },
            )
        },
    ) { padding ->
        val (node, keywords) = loaded ?: return@Scaffold
        EditorForm(
            node = node,
            keywords = keywords,
            edit = edit,
            modifier = Modifier.padding(padding),
            onSave = { change -> edit(onSuccess = onDone) { replica -> replica.updateNode(nodeId, change) } },
        )
    }
    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            title = { Text("Delete heading?") },
            text = { Text("The heading and all its sub-headings will be deleted.") },
            confirmButton = {
                TextButton(onClick = {
                    confirmDelete = false
                    edit(onSuccess = onDone) { replica -> replica.deleteNode(nodeId) }
                }) { Text("Delete") }
            },
            dismissButton = { TextButton(onClick = { confirmDelete = false }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun EditorForm(node: NodeItem, keywords: Keywords, edit: Editor, modifier: Modifier, onSave: (NodeEdit) -> Unit) {
    var keyword by rememberSaveable(node.id) { mutableStateOf(node.keyword) }
    var priority by rememberSaveable(node.id) { mutableStateOf(node.priority) }
    var title by rememberSaveable(node.id) { mutableStateOf(node.title) }
    var tags by rememberSaveable(node.id) { mutableStateOf(node.tags.joinToString(" ")) }
    var scheduled by rememberSaveable(node.id) { mutableStateOf(node.scheduled?.date) }
    var deadline by rememberSaveable(node.id) { mutableStateOf(node.deadline?.date) }
    var body by rememberSaveable(node.id) { mutableStateOf(node.body.trimEnd()) }
    val options = (keywords.todo + keywords.done + listOfNotNull(node.keyword)).distinct()

    Column(
        modifier
            .fillMaxSize()
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Section("State") {
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                FilterChip(selected = keyword == null, onClick = { keyword = null }, label = { Text("None") })
                options.forEach { item ->
                    FilterChip(
                        selected = keyword == item,
                        onClick = { keyword = item },
                        label = { Text(item, fontFamily = FontFamily.Monospace) },
                    )
                }
            }
        }
        Section("Priority") {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                FilterChip(selected = priority == null, onClick = { priority = null }, label = { Text("None") })
                (PRIORITIES + listOfNotNull(node.priority)).distinct().forEach { item ->
                    FilterChip(selected = priority == item, onClick = { priority = item }, label = { Text(item) })
                }
            }
        }
        OutlinedTextField(title, { title = it }, label = { Text("Title") }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(
            tags,
            { tags = it },
            label = { Text("Tags") },
            placeholder = { Text("work bug") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        DateRow("Scheduled", scheduled) { scheduled = it }
        DateRow("Deadline", deadline) { deadline = it }
        ClockSection(node, edit)
        OutlinedTextField(
            body,
            { body = it },
            label = { Text("Notes") },
            textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
            modifier = Modifier.fillMaxWidth().heightIn(min = 160.dp),
        )
        Button(
            onClick = {
                onSave(
                    NodeEdit(
                        keyword = keyword,
                        priority = priority,
                        title = title,
                        tags = tags.split(' ', ':').filter { it.isNotBlank() },
                        scheduled = scheduled,
                        deadline = deadline,
                        body = body,
                    ),
                )
            },
            enabled = title.isNotBlank(),
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Save") }
    }
}

@Composable
private fun Section(label: String, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(label, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        content()
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DateRow(label: String, value: String?, onChange: (String?) -> Unit) {
    var picking by remember { mutableStateOf(false) }
    Section(label) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            AssistChip(
                onClick = { picking = true },
                leadingIcon = { Icon(Icons.Outlined.CalendarToday, null) },
                label = { Text(value?.let { LocalDate.parse(it).format(dateLabel) } ?: "None") },
            )
            if (value != null) {
                IconButton(onClick = { onChange(null) }) { Icon(Icons.Outlined.Close, "Clear $label") }
            }
        }
    }
    if (picking) {
        val initial = (value?.let(LocalDate::parse) ?: LocalDate.now()).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli()
        val state = rememberDatePickerState(initialSelectedDateMillis = initial)
        DatePickerDialog(
            onDismissRequest = { picking = false },
            confirmButton = {
                TextButton(onClick = {
                    state.selectedDateMillis?.let { millis ->
                        onChange(Instant.ofEpochMilli(millis).atZone(ZoneOffset.UTC).toLocalDate().toString())
                    }
                    picking = false
                }) { Text("OK") }
            },
            dismissButton = { TextButton(onClick = { picking = false }) { Text("Cancel") } },
        ) {
            DatePicker(state = state)
        }
    }
}
