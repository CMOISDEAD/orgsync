package dev.orgsync.android.reminders

import android.Manifest
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import dev.orgsync.android.MainActivity
import dev.orgsync.android.R
import dev.orgsync.android.repository
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import uniffi.orgsync_mobile.AgendaKindItem

class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        CoroutineScope(Dispatchers.IO).launch {
            try {
                when (intent.getStringExtra(Reminders.EXTRA_KIND)) {
                    Reminders.KIND_ITEM -> notify(
                        context,
                        intent.getIntExtra(Reminders.EXTRA_ID, 0),
                        Reminders.CHANNEL_REMINDERS,
                        intent.getStringExtra(Reminders.EXTRA_TITLE).orEmpty(),
                        intent.getStringExtra(Reminders.EXTRA_TEXT).orEmpty(),
                    )
                    Reminders.KIND_DIGEST -> {
                        digest(context)
                        Reminders.schedule(context)
                    }
                }
            } finally {
                pending.finish()
            }
        }
    }

    private suspend fun digest(context: Context) {
        val repository = context.repository
        if (!repository.isConfigured()) return
        val today = LocalDate.now().toString()
        val items = repository.read { it.agenda(today, today, today) }.filter { !it.node.isDone }
        if (items.isEmpty()) return
        val overdue = items.count {
            it.kind == AgendaKindItem.DEADLINE_OVERDUE || it.kind == AgendaKindItem.SCHEDULED_PAST
        }
        val title = buildString {
            append("${items.size} on today's agenda")
            if (overdue > 0) append(" · $overdue overdue")
        }
        val text = items.take(6).joinToString("\n") { item ->
            listOfNotNull(item.time, item.node.keyword, item.node.title).joinToString(" ")
        }
        notify(context, DIGEST_NOTIFICATION, Reminders.CHANNEL_DIGEST, title, text)
    }

    private fun notify(context: Context, id: Int, channel: String, title: String, text: String) {
        val granted = ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        if (!granted) return
        val open = PendingIntent.getActivity(
            context,
            0,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = NotificationCompat.Builder(context, channel)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
            .setContentText(text.lineSequence().firstOrNull())
            .setStyle(NotificationCompat.BigTextStyle().bigText(text))
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        NotificationManagerCompat.from(context).notify(id, notification)
    }

    private companion object {
        const val DIGEST_NOTIFICATION = 1
    }
}
