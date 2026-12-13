package dev.orgsync.android.sync

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import dev.orgsync.android.reminders.Reminders
import dev.orgsync.android.repository
import uniffi.orgsync_mobile.MobileException

class SyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val repository = applicationContext.repository
        if (!repository.isConfigured()) return Result.success()
        val outcome = repository.sync()
        Reminders.schedule(applicationContext)
        return outcome.fold(
            onSuccess = { report -> if (report.offline != null) Result.retry() else Result.success() },
            onFailure = { error -> if (error is MobileException.Server) Result.failure() else Result.retry() },
        )
    }
}
