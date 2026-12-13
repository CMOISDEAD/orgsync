package dev.orgsync.android.ui

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.orgsync.android.reminders.Reminders
import dev.orgsync.android.repository
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.launch

private val syncFormat = DateTimeFormatter.ofPattern("d MMM HH:mm").withZone(ZoneId.systemDefault())

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(onSignedOut: () -> Unit) {
    val context = LocalContext.current
    val repository = context.repository
    val status by repository.status.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    var confirm by remember { mutableStateOf(false) }

    Scaffold(topBar = { TopAppBar(title = { Text("Settings") }, actions = { SyncAction() }) }) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState())) {
            ListItem(supportingContent = { Text(repository.server().orEmpty()) }) { Text("Server") }
            ListItem(supportingContent = {
                    Text(
                        when {
                            status.error != null -> "Failed: ${status.error}"
                            status.offline != null -> "Offline: ${status.offline}"
                            status.lastSync != null -> syncFormat.format(status.lastSync)
                            else -> "Never"
                        },
                    )
                }) { Text("Last sync") }
            ListItem(supportingContent = { Text("${status.pending}") }) { Text("Changes waiting to sync") }
            HorizontalDivider()
            ListItem(supportingContent = {
                    Text("Daily agenda at 08:00 and a notification at the time of scheduled items and deadlines that have one.")
                }) { Text("Reminders") }
            Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(
                    onClick = {
                        context.startActivity(
                            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName),
                        )
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Notification settings") }
                OutlinedButton(
                    onClick = { context.startActivity(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, Uri.parse("package:${context.packageName}"))) },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Allow exact reminder times") }
            }
            HorizontalDivider(Modifier.padding(top = 16.dp))
            TextButton(onClick = { confirm = true }, modifier = Modifier.padding(8.dp)) {
                Text("Sign out", color = MaterialTheme.colorScheme.error)
            }
        }
    }
    if (confirm) {
        AlertDialog(
            onDismissRequest = { confirm = false },
            title = { Text("Sign out?") },
            text = {
                Text(
                    if (status.pending > 0) "${status.pending} changes have not been synced and will be lost."
                    else "Local data is removed from this phone. The server keeps everything.",
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    confirm = false
                    scope.launch {
                        repository.signOut()
                        Reminders.cancelAll(context)
                        onSignedOut()
                    }
                }) { Text("Sign out") }
            },
            dismissButton = { TextButton(onClick = { confirm = false }) { Text("Cancel") } },
        )
    }
}
