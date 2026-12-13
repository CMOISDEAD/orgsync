package dev.orgsync.android.ui

import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CloudOff
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Badge
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.orgsync.android.reminders.Reminders
import dev.orgsync.android.repository
import kotlinx.coroutines.launch

@Composable
fun SyncAction() {
    val context = LocalContext.current
    val repository = context.repository
    val status by repository.status.collectAsStateWithLifecycle()
    val snackbar = LocalSnackbar.current
    val scope = rememberCoroutineScope()
    IconButton(
        onClick = {
            scope.launch {
                repository.sync()
                    .onSuccess { report ->
                        Reminders.schedule(context)
                        val message = when {
                            report.offline != null -> "Offline, ${report.pending} changes waiting"
                            report.conflicts > 0u -> "Synced with ${report.conflicts} conflict copies"
                            else -> "Synced"
                        }
                        snackbar.showSnackbar(message)
                    }
                    .onFailure { snackbar.showSnackbar(it.describe()) }
            }
        },
        enabled = !status.running,
    ) {
        when {
            status.running -> CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
            else -> BadgedBox(badge = { if (status.pending > 0) Badge { Text("${status.pending}") } }) {
                Icon(if (status.offline != null) Icons.Outlined.CloudOff else Icons.Outlined.Sync, "Sync")
            }
        }
    }
}
