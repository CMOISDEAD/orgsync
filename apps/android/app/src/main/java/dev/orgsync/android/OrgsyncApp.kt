package dev.orgsync.android

import android.app.Application
import dev.orgsync.android.data.Repository
import dev.orgsync.android.reminders.Reminders
import dev.orgsync.android.sync.SyncScheduler

class OrgsyncApp : Application() {
    lateinit var repository: Repository
        private set

    override fun onCreate() {
        super.onCreate()
        repository = Repository(this)
        Reminders.createChannels(this)
        if (repository.isConfigured()) {
            SyncScheduler.schedulePeriodic(this)
        }
    }
}

val android.content.Context.repository: Repository
    get() = (applicationContext as OrgsyncApp).repository
