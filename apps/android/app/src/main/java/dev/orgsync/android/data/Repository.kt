package dev.orgsync.android.data

import android.content.Context
import dev.orgsync.android.sync.SyncScheduler
import java.io.File
import java.time.Instant
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import uniffi.orgsync_mobile.MobileException
import uniffi.orgsync_mobile.Replica
import uniffi.orgsync_mobile.SyncReport

data class SyncStatus(
    val running: Boolean = false,
    val lastSync: Instant? = null,
    val offline: String? = null,
    val error: String? = null,
    val pending: Int = 0,
    val conflicts: Int = 0,
)

class Repository(private val context: Context) {
    private val replica = Replica.open(File(context.filesDir, "orgsync").absolutePath)
    private val _changes = MutableStateFlow(0L)
    private val _status = MutableStateFlow(SyncStatus(pending = replica.pendingCount().toInt()))

    val changes: StateFlow<Long> = _changes.asStateFlow()
    val status: StateFlow<SyncStatus> = _status.asStateFlow()

    fun isConfigured(): Boolean = replica.settings() != null

    fun server(): String? = replica.settings()?.server

    suspend fun <T> read(block: (Replica) -> T): T = withContext(Dispatchers.IO) { block(replica) }

    suspend fun <T> edit(block: (Replica) -> T): Result<T> = withContext(Dispatchers.IO) {
        runCatching { block(replica) }.onSuccess {
            changed()
            SyncScheduler.requestSoon(context)
        }
    }

    suspend fun configure(server: String, token: String): Result<SyncReport> = withContext(Dispatchers.IO) {
        runCatching { replica.configure(server, token) }.mapCatching {
            val report = replica.sync()
            check(report.offline == null) { "Server unreachable: ${report.offline}" }
            record(report)
            SyncScheduler.schedulePeriodic(context)
            report
        }.onFailure { if (it is MobileException.Server) replica.signOut() }
    }

    suspend fun sync(): Result<SyncReport> = withContext(Dispatchers.IO) {
        _status.update { it.copy(running = true) }
        runCatching { replica.sync() }
            .onSuccess { record(it) }
            .onFailure { error ->
                _status.update {
                    it.copy(running = false, error = error.message ?: error.toString(), pending = replica.pendingCount().toInt())
                }
            }
    }

    suspend fun signOut() = withContext(Dispatchers.IO) {
        SyncScheduler.cancel(context)
        replica.signOut()
        _status.value = SyncStatus()
        changed()
    }

    private fun record(report: SyncReport) {
        _status.value = SyncStatus(
            running = false,
            lastSync = if (report.offline == null) Instant.now() else _status.value.lastSync,
            offline = report.offline,
            pending = report.pending.toInt(),
            conflicts = report.conflicts.toInt(),
        )
        changed()
    }

    private fun changed() {
        _changes.update { it + 1 }
        _status.update { it.copy(pending = replica.pendingCount().toInt()) }
    }
}
