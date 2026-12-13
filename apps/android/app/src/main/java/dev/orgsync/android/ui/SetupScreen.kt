package dev.orgsync.android.ui

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import dev.orgsync.android.repository
import kotlinx.coroutines.launch

@Composable
fun SetupScreen(onConnected: () -> Unit) {
    val repository = LocalContext.current.repository
    val scope = rememberCoroutineScope()
    var server by rememberSaveable { mutableStateOf("http://") }
    val tokenState = rememberTextFieldState()
    val token = tokenState.text.toString()
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    var pending by rememberSaveable { mutableStateOf(false) }
    val connect = {
        pending = true
        error = null
        scope.launch {
            repository.configure(server, token)
                .onSuccess { onConnected() }
                .onFailure { error = it.describe() }
            pending = false
        }
    }
    val localNetwork = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { connect() }

    Column(
        Modifier
            .fillMaxSize()
            .safeDrawingPadding()
            .imePadding()
            .padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("orgsync", style = MaterialTheme.typography.headlineMedium)
        Text(
            "Connect to your server. Create a token with: orgsync-server device add phone",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        OutlinedTextField(
            value = server,
            onValueChange = { server = it },
            label = { Text("Server URL") },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedSecureTextField(
            state = tokenState,
            label = { Text("Device token") },
            modifier = Modifier.fillMaxWidth(),
        )
        error?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
        Button(
            onClick = {
                if (Build.VERSION.SDK_INT >= 37) {
                    localNetwork.launch(Manifest.permission.ACCESS_LOCAL_NETWORK)
                } else {
                    connect()
                }
            },
            enabled = !pending && server.length > "http://".length && token.isNotBlank(),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(if (pending) "Connecting…" else "Connect")
        }
    }
}
