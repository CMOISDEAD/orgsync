package dev.orgsync.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.clickable

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DocumentsScreen(onOpen: (String) -> Unit) {
    val documents = rememberQuery { it.documents() }
    var creating by rememberSaveable { mutableStateOf(false) }

    Scaffold(
        topBar = { TopAppBar(title = { Text("Documents") }, actions = { SyncAction() }) },
        floatingActionButton = {
            FloatingActionButton(onClick = { creating = true }) { Icon(Icons.Outlined.Add, "New document") }
        },
    ) { padding ->
        LazyColumn(Modifier.fillMaxSize().padding(padding)) {
            if (documents?.isEmpty() == true) item { EmptyState("No documents yet. Sync or create one.") }
            items(documents.orEmpty(), key = { it.id }) { document ->
                ListItem(modifier = Modifier.clickable { onOpen(document.id) },
                    leadingContent = { Icon(Icons.Outlined.Description, null) },
                    supportingContent = { Text(document.path, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall) },
                    trailingContent = {
                        if (document.open + document.done > 0u) {
                            Text("${document.done}/${document.open + document.done}", style = MaterialTheme.typography.labelMedium)
                        }
                    }) { Text(document.title) }
            }
        }
    }
    if (creating) NewDocumentDialog(onDismiss = { creating = false }, onCreated = { creating = false; onOpen(it) })
}

@Composable
private fun NewDocumentDialog(onDismiss: () -> Unit, onCreated: (String) -> Unit) {
    var path by rememberSaveable { mutableStateOf("") }
    var title by rememberSaveable { mutableStateOf("") }
    val edit = rememberEditor()
    var created by rememberSaveable { mutableStateOf<String?>(null) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("New document") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(path, { path = it }, label = { Text("Path, e.g. work/sprint-43.org") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(title, { title = it }, label = { Text("Title (optional)") }, singleLine = true, modifier = Modifier.fillMaxWidth())
            }
        },
        confirmButton = {
            TextButton(
                enabled = path.isNotBlank(),
                onClick = {
                    edit(onSuccess = { created?.let(onCreated) }) { replica ->
                        created = replica.createDocument(path, title.ifBlank { null })
                    }
                },
            ) { Text("Create") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}
