package dev.orgsync.android.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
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
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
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

private data class OutlineRow(val node: NodeItem, val depth: Int)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OutlineScreen(documentId: String, onBack: () -> Unit, onOpenNode: (String) -> Unit) {
    val document = rememberQuery(documentId) { replica -> replica.documents().firstOrNull { it.id == documentId } }
    val nodes = rememberQuery(documentId) { it.outline(documentId) }
    var collapsed by rememberSaveable { mutableStateOf(setOf<String>()) }
    var adding by remember { mutableStateOf<NewHeading?>(null) }
    var showSource by rememberSaveable { mutableStateOf(false) }
    val edit = rememberEditor()

    var acting by remember { mutableStateOf<NodeItem?>(null) }
    val cardColor = MaterialTheme.colorScheme.surfaceContainerLow

    val visible = remember(nodes, collapsed) {
        val hidden = mutableSetOf<String>()
        val depths = mutableMapOf<String, Int>()
        nodes.orEmpty().mapNotNull { node ->
            val parent = node.parentId
            val depth = parent?.let { depths[it]?.plus(1) } ?: 0
            depths[node.id] = depth
            if (parent != null && (parent in hidden || parent in collapsed)) {
                hidden += node.id
                null
            } else {
                OutlineRow(node, depth)
            }
        }
    }
    val guides = remember(visible) { treeGuides(visible.map { it.depth }) }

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
        LazyColumn(Modifier.fillMaxSize().padding(padding), contentPadding = PaddingValues(bottom = 96.dp)) {
            if (nodes?.isEmpty() == true) item { EmptyState("No headings yet") }
            itemsIndexed(visible, key = { _, row -> row.node.id }) { index, row ->
                val node = row.node
                val last = index == visible.lastIndex || visible[index + 1].depth == 0
                NodeRow(
                    item = node,
                    depth = row.depth,
                    continues = guides[index],
                    showBody = true,
                    onToggle = { edit { replica -> replica.toggleDone(node.id) } },
                    onClick = { onOpenNode(node.id) },
                    onLongClick = { acting = node },
                    modifier = Modifier.groupCard(first = row.depth == 0, last = last, color = cardColor),
                    leadingWidth = 28.dp,
                    leading = {
                        if (node.hasChildren) {
                            IconButton(
                                onClick = { collapsed = if (node.id in collapsed) collapsed - node.id else collapsed + node.id },
                                modifier = Modifier.size(width = 28.dp, height = 40.dp),
                            ) {
                                Icon(
                                    if (node.id in collapsed) Icons.Outlined.ChevronRight else Icons.Outlined.ExpandMore,
                                    if (node.id in collapsed) "Expand" else "Collapse",
                                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    },
                    trailing = {
                        IconButton(onClick = { acting = node }, modifier = Modifier.size(36.dp)) {
                            Icon(Icons.Outlined.MoreVert, "Heading actions", tint = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    },
                )
            }
        }
    }

    acting?.let { node ->
        NodeActionsSheet(
            node = node,
            onDismiss = { acting = null },
            onAddChild = { acting = null; adding = NewHeading(node.id, node.title) },
            onMove = { direction -> edit { replica -> replica.moveNode(node.id, direction) } },
            onDelete = { acting = null; edit { replica -> replica.deleteNode(node.id) } },
        )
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun NodeActionsSheet(
    node: NodeItem,
    onDismiss: () -> Unit,
    onAddChild: () -> Unit,
    onMove: (MoveDirection) -> Unit,
    onDelete: () -> Unit,
) {
    var confirm by remember { mutableStateOf(false) }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(Modifier.padding(bottom = 24.dp)) {
            Text(
                node.title.ifBlank { "Untitled" },
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
                maxLines = 2,
            )
            if (node.ancestors.isNotEmpty()) {
                Text(
                    node.ancestors.joinToString("  ›  "),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(horizontal = 24.dp),
                    maxLines = 1,
                )
            }
            Spacer(Modifier.height(8.dp))
            SheetAction(Icons.Outlined.Add, "Add sub-heading", onAddChild)
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                MoveButton(Icons.Outlined.ArrowUpward, "Up", Modifier.weight(1f)) { onMove(MoveDirection.UP) }
                MoveButton(Icons.Outlined.ArrowDownward, "Down", Modifier.weight(1f)) { onMove(MoveDirection.DOWN) }
                MoveButton(Icons.AutoMirrored.Outlined.FormatIndentDecrease, "Out", Modifier.weight(1f)) { onMove(MoveDirection.PROMOTE) }
                MoveButton(Icons.AutoMirrored.Outlined.FormatIndentIncrease, "In", Modifier.weight(1f)) { onMove(MoveDirection.DEMOTE) }
            }
            SheetAction(Icons.Outlined.Delete, "Delete", { confirm = true }, MaterialTheme.colorScheme.error)
        }
    }
    if (confirm) {
        AlertDialog(
            onDismissRequest = { confirm = false },
            title = { Text("Delete heading?") },
            text = { Text("“${node.title}” and all its sub-headings will be deleted.") },
            confirmButton = { TextButton(onClick = { confirm = false; onDelete() }) { Text("Delete") } },
            dismissButton = { TextButton(onClick = { confirm = false }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun SheetAction(icon: ImageVector, label: String, onClick: () -> Unit, tint: Color = Color.Unspecified) {
    ListItem(
        modifier = Modifier.clickable(onClick = onClick),
        leadingContent = { Icon(icon, null, tint = if (tint == Color.Unspecified) MaterialTheme.colorScheme.onSurfaceVariant else tint) },
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
    ) { Text(label, color = if (tint == Color.Unspecified) MaterialTheme.colorScheme.onSurface else tint) }
}

@Composable
private fun MoveButton(icon: ImageVector, label: String, modifier: Modifier, onClick: () -> Unit) {
    FilledTonalButton(onClick = onClick, modifier = modifier, contentPadding = PaddingValues(horizontal = 4.dp, vertical = 8.dp)) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Icon(icon, null, Modifier.size(20.dp))
            Text(label, style = MaterialTheme.typography.labelSmall)
        }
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
