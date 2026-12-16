package dev.orgsync.android.reminders

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.content.edit
import dev.orgsync.android.repository
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import uniffi.orgsync_mobile.AgendaKindItem

object Reminders {
    const val CHANNEL_REMINDERS = "reminders"
    const val CHANNEL_DIGEST = "digest"
    const val EXTRA_KIND = "kind"
    const val EXTRA_TITLE = "title"
    const val EXTRA_TEXT = "text"
    const val EXTRA_ID = "id"
    const val KIND_DIGEST = "digest"
    const val KIND_ITEM = "item"

    private val DIGEST_TIME: LocalTime = LocalTime.of(8, 0)
    private const val PREFS = "reminders"
    private const val SCHEDULED = "scheduled"
    private const val DIGEST_CODE = 1
    private val REMINDED = setOf(AgendaKindItem.SCHEDULED, AgendaKindItem.DEADLINE, AgendaKindItem.EVENT)

    fun createChannels(context: Context) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_REMINDERS, "Reminders", NotificationManager.IMPORTANCE_HIGH).apply {
                description = "Scheduled items and deadlines with a time"
            },
        )
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_DIGEST, "Daily agenda", NotificationManager.IMPORTANCE_DEFAULT).apply {
                description = "Morning summary of today's agenda"
            },
        )
    }

    suspend fun schedule(context: Context) {
        val repository = context.repository
        if (!repository.isConfigured()) {
            cancelAll(context)
            return
        }
        val today = LocalDate.now()
        val items = repository.read { it.agenda(today.toString(), today.plusDays(1).toString(), today.toString()) }
        val now = LocalDateTime.now()
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val previous = prefs.getStringSet(SCHEDULED, emptySet()).orEmpty()
        val next = mutableSetOf<String>()

        for (item in items) {
            val time = item.time ?: continue
            if (item.node.isDone) continue
            if (item.kind !in REMINDED) continue
            val at = LocalDateTime.of(LocalDate.parse(item.date), LocalTime.parse(time))
            if (!at.isAfter(now)) continue
            val key = "${item.node.id}|${item.date}|${item.kind}"
            val label = when (item.kind) {
                AgendaKindItem.DEADLINE -> "Deadline"
                AgendaKindItem.EVENT -> "Event"
                else -> "Scheduled"
            }
            val intent = Intent(context, ReminderReceiver::class.java)
                .putExtra(EXTRA_KIND, KIND_ITEM)
                .putExtra(EXTRA_ID, key.hashCode())
                .putExtra(EXTRA_TITLE, item.node.title)
                .putExtra(EXTRA_TEXT, "$label $time · ${item.path}")
            set(context, key.hashCode(), at, intent)
            next += key
        }
        for (stale in previous - next) {
            cancel(context, stale.hashCode())
        }
        prefs.edit { putStringSet(SCHEDULED, next) }
        scheduleDigest(context)
    }

    fun scheduleDigest(context: Context) {
        val now = LocalDateTime.now()
        var at = LocalDateTime.of(now.toLocalDate(), DIGEST_TIME)
        if (!at.isAfter(now)) at = at.plusDays(1)
        val intent = Intent(context, ReminderReceiver::class.java).putExtra(EXTRA_KIND, KIND_DIGEST)
        set(context, DIGEST_CODE, at, intent)
    }

    fun cancelAll(context: Context) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        prefs.getStringSet(SCHEDULED, emptySet()).orEmpty().forEach { cancel(context, it.hashCode()) }
        prefs.edit { remove(SCHEDULED) }
        cancel(context, DIGEST_CODE)
    }

    private fun set(context: Context, code: Int, at: LocalDateTime, intent: Intent) {
        val alarms = context.getSystemService(AlarmManager::class.java)
        val pending = PendingIntent.getBroadcast(
            context,
            code,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val millis = at.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        if (alarms.canScheduleExactAlarms()) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, millis, pending)
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, millis, pending)
        }
    }

    private fun cancel(context: Context, code: Int) {
        val pending = PendingIntent.getBroadcast(
            context,
            code,
            Intent(context, ReminderReceiver::class.java),
            PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE,
        ) ?: return
        context.getSystemService(AlarmManager::class.java).cancel(pending)
        pending.cancel()
    }
}
