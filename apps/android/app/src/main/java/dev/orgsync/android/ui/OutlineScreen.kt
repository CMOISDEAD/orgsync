package dev.orgsync.android.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.FormatIndentDecrease
import androidx.compose.material.icons.automirrored.outlined.FormatIndentIncrease
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.ArrowDownward
import androidx.compose.material.icons.outlined.ArrowUpward
import androidx.compose.material.icons.outlined.Code
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.ExpandMore
import androidx.compose.material.icons.outlined.ChevronRight
import androidx.compose.material.icons.outlined.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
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
import androidx.compose.ui.unit.sp
import uniffi.orgsync_mobile.Keywords
import uniffi.orgsync_mobile.MoveDirection
import uniffi.orgsync_mobile.NodeItem

private data class NewHeading(val parentId: String?, val parentTitle: String?)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OutlineScreen(documentId: String, onBack: () -> Unit, onOpenNode: (String) -> Unit) {
    val document = rememberQuery(documentId) { replica -> replica.documents().firstOrNull { it.id == documentId } }
    val nodes = rememberQuery(documentId) { it.outline(documentId) }
    var collapsed by rememberSaveable { mutableStateOf(setOf<String>()) }
    var adding by remember { mutableStateOf<NewHeading?>(null) }
    var showSource by rememberSaveable { mutableStateOf(false) }
    val edit = rememberEditor()

    val visible = remember(nodes, collapsed) {
        val hidden = mutableSetOf<String>()
        nodes.orEmpty().filter { node ->
            val parent = node.parentId
            if (parent != null && (parent in hidden || parent in collapsed)) {
                hidden += node.id
                false
            } else {
                true
            }
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Column {
                        Text(document?.title ?: "", maxLines = 1)
                        Text(document?.path ?: "", style = MaterialTheme.typography.labelSmall, fontFamily = FontFamily.Monospace)
                    }
                },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Outlined.ArrowBack, "Back") } },
                actions = {
                    IconButton(onClick = { showSource = true }) { Icon(Icons.Outlined.Code, "Org source") }
                    SyncAction()
                },
            )
        },
        floatingActionButton = {
            FloatingActionButton(onClick = { adding = NewHeading(null, null) }) { Icon(Icons.Outlined.Add, "New heading") }
        },
    ) { padding ->
        LazyColumn(Modifier.fillMaxSize().padding(padding)) {
            if (nodes?.isEmpty() == true) item { EmptyState("No headings yet") }
            items(visible, key = { it.id }) { node ->
                NodeRow(
                    item = node,
                    indent = ((node.level.toInt() - 1) * 16).dp,
                    showBody = true,
                    onToggle = { edit { replica -> replica.toggleDone(node.id) } },
                    onClick = { onOpenNode(node.id) },
                    leading = {
                        Box(Modifier.size(width = 24.dp, height = 40.dp), contentAlignment = Alignment.Center) {
                            if (node.hasChildren) {
                                IconButton(onClick = { collapsed = if (node.id in collapsed) collapsed - node.id else collapsed + node.id }) {
                                    Icon(if (node.id in collapsed) Icons.Outlined.ChevronRight else Icons.Outlined.ExpandMore, "Toggle children")
                                }
                            }
                        }
                    },
                    trailing = {
                        NodeMenu(
                            onAddChild = { adding = NewHeading(node.id, node.title) },
                            onMove = { direction -> edit { replica -> replica.moveNode(node.id, direction) } },
                            onDelete = { edit { replica -> replica.deleteNode(node.id) } },
                        )
                    },
                )
                HorizontalDivider(Modifier.padding(start = 56.dp + ((node.level.toInt() - 1) * 16).dp))
            }
        }
    }

    adding?.let { target ->
        NewHeadingDialog(
            target = target,
            keywords = document?.keywords ?: Keywords(listOf("TODO"), listOf("DONE")),
            onDismiss = { adding = null },
            onCreate = { title, keyword ->
                edit(onSuccess = { adding = null }) { replica ->
                    replica.createNode(documentId, target.parentId, title, keyword)
                }
            },
        )
    }
    if (showSource) SourceDialog(documentId, onDismiss = { showSource = false })
}

@Composable
private fun NodeMenu(onAddChild: () -> Unit, onMove: (MoveDirection) -> Unit, onDelete: () -> Unit) {
    var open by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }) { Icon(Icons.Outlined.MoreVert, "Heading actions") }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(text = { Text("Add sub-heading") }, leadingIcon = { Icon(Icons.Outlined.Add, null) }, onClick = { open = false; onAddChild() })
            HorizontalDivider()
            DropdownMenuItem(text = { Text("Move up") }, leadingIcon = { Icon(Icons.Outlined.ArrowUpward, null) }, onClick = { open = false; onMove(MoveDirection.UP) })
            DropdownMenuItem(text = { Text("Move down") }, leadingIcon = { Icon(Icons.Outlined.ArrowDownward, null) }, onClick = { open = false; onMove(MoveDirection.DOWN) })
            DropdownMenuItem(text = { Text("Demote") }, leadingIcon = { Icon(Icons.AutoMirrored.Outlined.FormatIndentIncrease, null) }, onClick = { open = false; onMove(MoveDirection.DEMOTE) })
            DropdownMenuItem(text = { Text("Promote") }, leadingIcon = { Icon(Icons.AutoMirrored.Outlined.FormatIndentDecrease, null) }, onClick = { open = false; onMove(MoveDirection.PROMOTE) })
            HorizontalDivider()
            DropdownMenuItem(text = { Text("Delete") }, leadingIcon = { Icon(Icons.Outlined.Delete, null) }, onClick = { open = false; confirm = true })
        }
    }
    if (confirm) {
        AlertDialog(
            onDismissRequest = { confirm = false },
            title = { Text("Delete heading?") },
            text = { Text("The heading and all its sub-headings will be deleted.") },
            confirmButton = { TextButton(onClick = { confirm = false; onDelete() }) { Text("Delete") } },
            dismissButton = { TextButton(onClick = { confirm = false }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun NewHeadingDialog(
    target: NewHeading,
    keywords: Keywords,
    onDismiss: () -> Unit,
    onCreate: (String, String?) -> Unit,
) {
    var title by rememberSaveable { mutableStateOf("") }
    var keyword by rememberSaveable { mutableStateOf(keywords.todo.firstOrNull()) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (target.parentId == null) "New heading" else "New sub-heading") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                target.parentTitle?.let { Text("Under “$it”", style = MaterialTheme.typography.bodySmall) }
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilterChip(selected = keyword == null, onClick = { keyword = null }, label = { Text("None") })
                    keywords.todo.forEach { item ->
                        FilterChip(selected = keyword == item, onClick = { keyword = item }, label = { Text(item) })
                    }
                }
                OutlinedTextField(title, { title = it }, label = { Text("Title") }, singleLine = true, modifier = Modifier.fillMaxWidth())
            }
        },
        confirmButton = { TextButton(enabled = title.isNotBlank(), onClick = { onCreate(title, keyword) }) { Text("Add") } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}

@Composable
private fun SourceDialog(documentId: String, onDismiss: () -> Unit) {
    val source = rememberQuery(documentId) { it.orgSource(documentId) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Org source") },
        text = {
            Text(
                source ?: "Loading…",
                modifier = Modifier
                    .heightIn(max = 480.dp)
                    .verticalScroll(rememberScrollState())
                    .horizontalScroll(rememberScrollState()),
                fontFamily = FontFamily.Monospace,
                fontSize = 12.sp,
            )
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text("Close") } },
    )
}
