package com.everyrust.background

import android.content.Context
import android.util.Log
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequest
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.await
import androidx.work.workDataOf
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import java.lang.ref.WeakReference
import java.time.Duration
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_background`, with WorkManager.
 *
 * Android starts the process without the activity for the work, so say in `Application.onCreate`
 * which Rust app the worker starts: `prepareEveryrust("my_app", listOf(BackgroundPlugin()))`. It
 * starts only when the work runs, or when the UI opens.
 */
class BackgroundPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_background.schedule") { context, task: ScheduleTask ->
            schedule(WorkManager.getInstance(context.applicationContext), task)
        }
        registry.call("everyrust_background.cancel") { context, task: CancelTask ->
            val work = WorkManager.getInstance(context.applicationContext)
            work.cancelUniqueWork(every(task.name))
            work.cancelUniqueWork(once(task.name)).await()
            Unit
        }
        registry.call("everyrust_background.finish") { _, task: FinishTask ->
            Tasks.finish(task.name, task.success)
        }
        Tasks.registry = WeakReference(registry)
    }
}

private suspend fun schedule(work: WorkManager, task: ScheduleTask) {
    val network = if (task.network) NetworkType.CONNECTED else NetworkType.NOT_REQUIRED
    val constraints =
        Constraints.Builder()
            .setRequiredNetworkType(network)
            .setRequiresCharging(task.charging)
            .build()
    val input = workDataOf(NAME to task.name, REPEATS to task.repeats)
    val delay = Duration.ofSeconds(task.seconds)
    if (task.repeats) {
        work.cancelUniqueWork(once(task.name))
        val shortest = Duration.ofMillis(PeriodicWorkRequest.MIN_PERIODIC_INTERVAL_MILLIS)
        val request =
            PeriodicWorkRequestBuilder<BackgroundWorker>(maxOf(delay, shortest))
                .setInitialDelay(delay)
                .setConstraints(constraints)
                .setInputData(input)
                .build()
        // Keeps the time of the last run, so it is fine to ask at each start of the app.
        work.enqueueUniquePeriodicWork(every(task.name), ExistingPeriodicWorkPolicy.UPDATE, request)
            .await()
    } else {
        work.cancelUniqueWork(every(task.name))
        val request =
            OneTimeWorkRequestBuilder<BackgroundWorker>()
                .setInitialDelay(delay)
                .setConstraints(constraints)
                .setInputData(input)
                .build()
        work.enqueueUniqueWork(once(task.name), ExistingWorkPolicy.REPLACE, request).await()
    }
}

/** WorkManager can't change the kind of a work, so each kind has its own name. */
private fun every(name: String) = "everyrust_background.every.$name"

private fun once(name: String) = "everyrust_background.once.$name"

private const val NAME = "everyrust_background.name"
private const val REPEATS = "everyrust_background.repeats"
private const val TAG = "Everyrust"

/** WorkManager starts it, also when the app is closed. */
internal class BackgroundWorker(context: Context, parameters: WorkerParameters) :
    CoroutineWorker(context, parameters) {
    override suspend fun doWork(): Result {
        val name = inputData.getString(NAME) ?: return Result.failure()
        val repeats = inputData.getBoolean(REPEATS, false)
        return when (withContext(Dispatchers.Main) { Tasks.run(applicationContext, name) }) {
            Outcome.Done -> Result.success()
            // Work that repeats runs again in its next interval anyway.
            Outcome.Failed -> if (repeats) Result.failure() else Result.retry()
            Outcome.NotTaken -> Result.failure()
        }
    }
}

private enum class Outcome {
    Done,
    /** The app said `FinishTask::failed`. */
    Failed,
    /** There is no app for the work, so trying again would not help. */
    NotTaken,
}

/** The work that runs now. Only for the main thread. */
private object Tasks {
    /** The engine keeps it as long as the process lives. */
    var registry = WeakReference<PluginRegistry>(null)
    private val running = HashMap<String, CompletableDeferred<Boolean>>()

    /**
     * Starts the Rust app if it is not running yet, and waits until it says that it is done.
     * WorkManager cancels it when the time is over, after 10 minutes, or when the conditions are
     * gone, and the app then hears that the time is over.
     */
    suspend fun run(context: Context, name: String): Outcome {
        val registry = registry.get() ?: PluginRegistry.start(context)
        if (registry == null) {
            Log.e(TAG, "No app for the work $name. Call prepareEveryrust in Application.onCreate")
            return Outcome.NotTaken
        }
        val done = CompletableDeferred<Boolean>()
        running.put(name, done)?.complete(false)
        try {
            if (!registry.background(name)) {
                Log.e(TAG, "The app did not take the work $name. Its export_app! needs a background")
                return Outcome.NotTaken
            }
            return if (done.await()) Outcome.Done else Outcome.Failed
        } catch (e: CancellationException) {
            if (running[name] === done) registry.backgroundEnded(name)
            throw e
        } finally {
            if (running[name] === done) running.remove(name)
        }
    }

    fun finish(name: String, success: Boolean) {
        running.remove(name)?.complete(success)
    }
}

// The same names as in Rust.

@Serializable
private class ScheduleTask(
    val name: String,
    val seconds: Long,
    val repeats: Boolean,
    val network: Boolean,
    val charging: Boolean,
)

@Serializable private class CancelTask(val name: String)

@Serializable private class FinishTask(val name: String, val success: Boolean)
