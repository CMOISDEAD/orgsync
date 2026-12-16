package dev.orgsync.android.ui

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.List
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import dev.orgsync.android.reminders.Reminders
import dev.orgsync.android.repository

private data class Tab(val route: String, val label: String, val icon: ImageVector)

private val tabs = listOf(
    Tab("agenda", "Agenda", Icons.Outlined.CalendarMonth),
    Tab("tasks", "Tasks", Icons.AutoMirrored.Outlined.List),
    Tab("documents", "Documents", Icons.Outlined.Description),
    Tab("settings", "Settings", Icons.Outlined.Settings),
)

@Composable
fun OrgsyncApp() {
    val repository = LocalContext.current.repository
    var configured by rememberSaveable { mutableStateOf(repository.isConfigured()) }
    val snackbar = remember { SnackbarHostState() }
    CompositionLocalProvider(LocalSnackbar provides snackbar) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            if (configured) {
                MainScaffold(snackbar, onSignedOut = { configured = false })
            } else {
                SetupScreen(onConnected = { configured = true })
            }
        }
    }
}

@Composable
private fun MainScaffold(snackbar: SnackbarHostState, onSignedOut: () -> Unit) {
    val context = LocalContext.current
    val navController = rememberNavController()
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    LaunchedEffect(Unit) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            permission.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        context.repository.sync()
        Reminders.schedule(context)
    }
    val entry by navController.currentBackStackEntryAsState()
    val route = entry?.destination?.route
    Scaffold(
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            if (tabs.any { it.route == route }) {
                Column {
                    ActiveClockBar(onOpen = { navController.navigate("node/$it") })
                    NavigationBar {
                        tabs.forEach { tab ->
                            NavigationBarItem(
                                selected = route == tab.route,
                                onClick = { navController.openTab(tab.route) },
                                icon = { Icon(tab.icon, null) },
                                label = { Text(tab.label) },
                            )
                        }
                    }
                }
            }
        },
    ) { padding ->
        NavHost(navController, startDestination = "agenda", modifier = Modifier.padding(bottom = padding.calculateBottomPadding())) {
            composable("agenda") { AgendaScreen(onOpenNode = { navController.navigate("node/$it") }) }
            composable("tasks") { TasksScreen(onOpenNode = { navController.navigate("node/$it") }) }
            composable("documents") { DocumentsScreen(onOpen = { navController.navigate("document/$it") }) }
            composable("settings") { SettingsScreen(onSignedOut = onSignedOut) }
            composable("document/{id}") { backStack ->
                OutlineScreen(
                    documentId = backStack.arguments?.getString("id").orEmpty(),
                    onBack = { navController.popBackStack() },
                    onOpenNode = { navController.navigate("node/$it") },
                )
            }
            composable("node/{id}") { backStack ->
                NodeEditorScreen(
                    nodeId = backStack.arguments?.getString("id").orEmpty(),
                    onDone = { navController.popBackStack() },
                )
            }
        }
    }
}

private fun NavHostController.openTab(route: String) {
    navigate(route) {
        popUpTo(graph.findStartDestination().id) { saveState = true }
        launchSingleTop = true
        restoreState = true
    }
}
