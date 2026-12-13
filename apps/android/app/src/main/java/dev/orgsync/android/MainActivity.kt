package dev.orgsync.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import dev.orgsync.android.ui.OrgsyncApp
import dev.orgsync.android.ui.OrgsyncTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            OrgsyncTheme {
                OrgsyncApp()
            }
        }
    }
}
