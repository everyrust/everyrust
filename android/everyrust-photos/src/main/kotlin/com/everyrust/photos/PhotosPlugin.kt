package com.everyrust.photos

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_photos`:
 * `EveryrustApp(library = "...", plugins = listOf(PhotosPlugin()))`.
 */
class PhotosPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_photos.pick") { context, wanted: PickPhotos ->
            val activity = context as? ComponentActivity ?: throw PluginUnavailable()
            val picked = activity.pick(wanted.max).take(wanted.max)
            // One after the other, because a photo needs a lot of memory.
            withContext(Dispatchers.IO) { picked.map { copyPhoto(context, it, wanted.side) } }
        }
        registry.call("everyrust_photos.read") { context, photo: ReadPhoto ->
            withContext(Dispatchers.IO) { readPhoto(context, photo.url) }
        }
    }
}

private const val KEY = "everyrust_photos"
private var isOpen = false

/** Opens the photo picker, and waits until the user is done. It needs no permission. */
private suspend fun ComponentActivity.pick(max: Int): List<Uri> {
    check(!isOpen) { "the photo picker is open already" }
    val picked = CompletableDeferred<List<Uri>>()
    val contract = Pick(max)
    val launcher = activityResultRegistry.register(KEY, contract, picked::complete)
    // Android can create the activity again while the picker is open, for example if the user
    // turns the phone. The new one gets the result, when it asks for the same key.
    val again =
        object : OnActivityCreated {
            override fun onActivityCreated(activity: Activity, state: Bundle?) {
                (activity as? ComponentActivity)
                    ?.activityResultRegistry
                    ?.register(KEY, contract, picked::complete)
            }
        }
    application.registerActivityLifecycleCallbacks(again)
    isOpen = true
    try {
        launcher.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
        return picked.await()
    } finally {
        isOpen = false
        application.unregisterActivityLifecycleCallbacks(again)
        launcher.unregister()
    }
}

/** One or several photos. Android has a contract for each of them. */
private class Pick(max: Int) : ActivityResultContract<PickVisualMediaRequest, List<Uri>>() {
    private val one = PickVisualMedia()
    private val several = if (max > 1) PickMultipleVisualMedia(max) else null

    override fun createIntent(context: Context, input: PickVisualMediaRequest): Intent =
        (several ?: one).createIntent(context, input)

    override fun parseResult(resultCode: Int, intent: Intent?): List<Uri> =
        several?.parseResult(resultCode, intent)
            ?: listOfNotNull(one.parseResult(resultCode, intent))
}

private interface OnActivityCreated : Application.ActivityLifecycleCallbacks {
    override fun onActivityStarted(activity: Activity) {}

    override fun onActivityResumed(activity: Activity) {}

    override fun onActivityPaused(activity: Activity) {}

    override fun onActivityStopped(activity: Activity) {}

    override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) {}

    override fun onActivityDestroyed(activity: Activity) {}
}

// The same fields as in Rust.

@Serializable internal class PickPhotos(val max: Int, val side: Int)

@Serializable internal class ReadPhoto(val url: String)

@Serializable internal class Photo(val url: String, val width: Int, val height: Int)
