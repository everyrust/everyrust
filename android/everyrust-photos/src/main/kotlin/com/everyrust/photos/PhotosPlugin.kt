package com.everyrust.photos

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.activity.result.contract.ActivityResultContracts.TakePicture
import androidx.core.content.FileProvider
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginDenied
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import com.everyrust.ui.askActivity
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_photos`:
 * `EveryrustApp(library = "...", plugins = listOf(PhotosPlugin()))`.
 */
class PhotosPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_photos.pick") { context, wanted: PickPhotos ->
            val request = PickVisualMediaRequest(PickVisualMedia.ImageOnly)
            val picked = context.askActivity(Pick(wanted.max), request).take(wanted.max)
            // One after the other, because a photo needs a lot of memory.
            withContext(Dispatchers.IO) { picked.map { copyPhoto(context, it, wanted.side) } }
        }
        registry.call("everyrust_photos.pick_videos") { context, wanted: PickVideos ->
            val request = PickVisualMediaRequest(PickVisualMedia.VideoOnly)
            val picked = context.askActivity(Pick(wanted.max), request).take(wanted.max)
            withContext(Dispatchers.IO) { picked.map { copyVideo(context, it) } }
        }
        registry.call("everyrust_photos.pick_media") { context, wanted: PickMedia ->
            val request = PickVisualMediaRequest(PickVisualMedia.ImageAndVideo)
            val picked = context.askActivity(Pick(wanted.max), request).take(wanted.max)
            withContext(Dispatchers.IO) {
                picked.map {
                    if (context.contentResolver.getType(it)?.startsWith("video/") == true) {
                        Media(video = copyVideo(context, it))
                    } else {
                        Media(photo = copyPhoto(context, it, wanted.side))
                    }
                }
            }
        }
        registry.call("everyrust_photos.take") { context, wanted: TakePhoto ->
            context.take(wanted.side)
        }
        registry.call("everyrust_photos.read") { context, photo: ReadPhoto ->
            withContext(Dispatchers.IO) { readPhoto(context, photo.url) }
        }
    }
}

/** The camera app takes the photo, and writes it in a file of this app. */
private suspend fun Context.take(side: Int): Photo? {
    // The camera app needs no permission. But if the app asks for one, because something else in it
    // uses the camera, then Android wants it here too.
    if (asksForCamera() && !askActivity(RequestPermission(), Manifest.permission.CAMERA)) {
        throw PluginDenied()
    }
    val file = withContext(Dispatchers.IO) { newFile(this@take) }
    try {
        val uri = FileProvider.getUriForFile(this, "$packageName.everyrust_photos", file)
        if (!askActivity(TakePicture(), uri)) return null
        return withContext(Dispatchers.IO) { copyPhoto(this@take, uri, side) }
    } catch (_: ActivityNotFoundException) {
        throw PluginUnavailable()
    } finally {
        // It is large, and can say where the user was.
        withContext(NonCancellable + Dispatchers.IO) { file.delete() }
    }
}

private fun Context.asksForCamera(): Boolean {
    val info = packageManager.getPackageInfo(packageName, PackageManager.GET_PERMISSIONS)
    return info.requestedPermissions.orEmpty().contains(Manifest.permission.CAMERA)
}

/** Gives the camera app one file at a time. The name is its own, so that no other library has it. */
class CameraFileProvider : FileProvider()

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

// The same fields as in Rust.

@Serializable internal class PickPhotos(val max: Int, val side: Int)

@Serializable internal class PickVideos(val max: Int)

@Serializable internal class PickMedia(val max: Int, val side: Int)

@Serializable internal class TakePhoto(val side: Int)

@Serializable internal class ReadPhoto(val url: String)

@Serializable internal class Photo(val url: String, val width: Int, val height: Int)

/** [duration] is in milliseconds, and [size] in bytes. */
@Serializable
internal class VideoFile(
    val url: String,
    val width: Int,
    val height: Int,
    val duration: Long,
    val size: Long,
)

/** One of the two. Rust reads `{"photo": ...}` or `{"video": ...}`, without the other one. */
@Serializable internal class Media(val photo: Photo? = null, val video: VideoFile? = null)
