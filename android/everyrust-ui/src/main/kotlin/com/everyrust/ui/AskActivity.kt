package com.everyrust.ui

import android.app.Activity
import android.app.Application
import android.content.ActivityNotFoundException
import android.content.Context
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContract
import kotlinx.coroutines.CompletableDeferred

private const val KEY = "everyrust_plugin"
private var isOpen = false

/**
 * For the call of a [Plugin]: opens a screen of the platform or of another app, such as a picker,
 * and waits until the user is done with it. Only one can be open at a time.
 *
 * It throws [PluginUnavailable] if there is no app for it.
 */
suspend fun <Input, Output> Context.askActivity(
    contract: ActivityResultContract<Input, Output>,
    input: Input,
): Output {
    val activity = this as? ComponentActivity ?: throw PluginUnavailable()
    check(!isOpen) { "another screen is open already" }
    val answer = CompletableDeferred<Output>()
    val launcher = activity.activityResultRegistry.register(KEY, contract, answer::complete)
    // Android can create the activity again while the screen is open, for example if the user
    // turns the phone. The new one gets the result, when it asks for the same key.
    val again =
        object : OnActivityCreated {
            override fun onActivityCreated(activity: Activity, state: Bundle?) {
                (activity as? ComponentActivity)
                    ?.activityResultRegistry
                    ?.register(KEY, contract, answer::complete)
            }
        }
    activity.application.registerActivityLifecycleCallbacks(again)
    isOpen = true
    try {
        launcher.launch(input)
        return answer.await()
    } catch (_: ActivityNotFoundException) {
        throw PluginUnavailable()
    } finally {
        isOpen = false
        activity.application.unregisterActivityLifecycleCallbacks(again)
        launcher.unregister()
    }
}

internal interface OnActivityCreated : Application.ActivityLifecycleCallbacks {
    override fun onActivityStarted(activity: Activity) {}

    override fun onActivityResumed(activity: Activity) {}

    override fun onActivityPaused(activity: Activity) {}

    override fun onActivityStopped(activity: Activity) {}

    override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) {}

    override fun onActivityDestroyed(activity: Activity) {}
}
