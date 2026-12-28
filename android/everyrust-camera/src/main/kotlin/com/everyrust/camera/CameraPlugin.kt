package com.everyrust.camera

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Matrix
import android.net.Uri
import android.util.Base64
import android.view.OrientationEventListener
import android.view.Surface
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.camera.compose.CameraXViewfinder
import androidx.camera.core.CameraInfoUnavailableException
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.SurfaceRequest
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.lifecycle.awaitInstance
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginDenied
import com.everyrust.ui.PluginRegistry
import java.io.File
import java.util.UUID
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlin.math.max
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_camera`:
 * `EveryrustApp(library = "...", plugins = listOf(CameraPlugin()))`. Its manifest asks for the
 * camera permission.
 */
class CameraPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.view("everyrust_camera.camera") {
            camera: CameraInput,
            send: (CameraEvent) -> Unit,
            modifier ->
            CameraView(camera, send, modifier)
        }
        registry.call("everyrust_camera.capture") { context, wanted: Capture ->
            if (!context.isAllowed()) throw PluginDenied()
            val photos = Running.photos ?: error("no camera is on the screen")
            val image = photos.shoot()
            withContext(Dispatchers.IO) { save(context, image, wanted.side) }
        }
        registry.call("everyrust_camera.read") { context, photo: ReadPhoto ->
            withContext(Dispatchers.IO) { read(context, photo.url) }
        }
    }
}

/** The camera that is on, which a photo comes from. The one that started last. */
private object Running {
    var photos: ImageCapture? = null
}

private fun Context.isAllowed() =
    checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

/**
 * The live picture of CameraX, in the layout of the app. CameraX turns the camera off while the
 * app is in the background, and the view turns it off when it leaves the screen.
 */
@Composable
private fun CameraView(camera: CameraInput, send: (CameraEvent) -> Unit, modifier: Modifier) {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current
    val sent by rememberUpdatedState(send)
    var isAllowed by remember { mutableStateOf(context.isAllowed()) }
    var wasAsked by rememberSaveable { mutableStateOf(false) }
    val ask =
        rememberLauncherForActivityResult(RequestPermission()) { granted ->
            isAllowed = granted
            if (!granted) sent(CameraEvent.Denied)
        }
    // The user opened this screen for the camera, so this is the time to ask. Android answers no
    // right away if the user said "Don't ask again".
    LaunchedEffect(Unit) {
        if (!isAllowed && !wasAsked) {
            wasAsked = true
            ask.launch(Manifest.permission.CAMERA)
        }
    }
    // The user can allow it in the settings, and come back.
    LifecycleResumeEffect(Unit) {
        if (!isAllowed && context.isAllowed()) isAllowed = true
        onPauseOrDispose {}
    }

    var surface by remember { mutableStateOf<SurfaceRequest?>(null) }
    val preview = remember { Preview.Builder().build().apply { setSurfaceProvider { surface = it } } }
    val photos = remember { ImageCapture.Builder().build() }
    // Upright, as the user holds the phone, also if the app shows only one orientation.
    DisposableEffect(photos) {
        val turned =
            object : OrientationEventListener(context) {
                override fun onOrientationChanged(degrees: Int) {
                    if (degrees == ORIENTATION_UNKNOWN) return
                    photos.targetRotation =
                        when (degrees) {
                            in 45 until 135 -> Surface.ROTATION_270
                            in 135 until 225 -> Surface.ROTATION_180
                            in 225 until 315 -> Surface.ROTATION_90
                            else -> Surface.ROTATION_0
                        }
                }
            }
        turned.enable()
        onDispose { turned.disable() }
    }
    LaunchedEffect(isAllowed, camera.facing, lifecycle) {
        if (!isAllowed) return@LaunchedEffect
        val provider = ProcessCameraProvider.awaitInstance(context)
        val selector =
            when (camera.facing) {
                Facing.Back -> CameraSelector.DEFAULT_BACK_CAMERA
                Facing.Front -> CameraSelector.DEFAULT_FRONT_CAMERA
            }
        val isThere =
            try {
                provider.hasCamera(selector)
            } catch (_: CameraInfoUnavailableException) {
                false
            }
        if (!isThere) {
            sent(CameraEvent.Unavailable)
            return@LaunchedEffect
        }
        try {
            provider.unbind(preview, photos)
            provider.bindToLifecycle(lifecycle, selector, preview, photos)
        } catch (_: IllegalArgumentException) {
            sent(CameraEvent.Unavailable)
            return@LaunchedEffect
        } catch (_: IllegalStateException) {
            sent(CameraEvent.Unavailable)
            return@LaunchedEffect
        }
        Running.photos = photos
        try {
            // Again each time that the app comes back from the background.
            lifecycle.lifecycle.currentStateFlow
                .map { it.isAtLeast(Lifecycle.State.STARTED) }
                .distinctUntilChanged()
                .collect { if (it) sent(CameraEvent.Started) }
        } finally {
            provider.unbind(preview, photos)
            if (Running.photos === photos) Running.photos = null
        }
    }

    Box(
        modifier
            .fillMaxWidth()
            .aspectRatio(camera.width.toFloat() / camera.height)
            .clipToBounds()
            .semantics {
                contentDescription = camera.label
                role = Role.Image
            }
    ) {
        // It fills the view, as the Camera app does.
        surface?.let { CameraXViewfinder(surfaceRequest = it, modifier = Modifier.fillMaxSize()) }
    }
}

/** Takes the photo, in the memory. */
private suspend fun ImageCapture.shoot(): ImageProxy = suspendCancellableCoroutine { done ->
    takePicture(
        Runnable::run,
        object : ImageCapture.OnImageCapturedCallback() {
            override fun onCaptureSuccess(image: ImageProxy) {
                if (done.isActive) done.resume(image) else image.close()
            }

            override fun onError(exception: ImageCaptureException) {
                done.resumeWithException(exception)
            }
        },
    )
}

private var isClean = false

/** Where the photos are, without those of the last time. */
@Synchronized
private fun folder(context: Context): File {
    val folder = File(context.cacheDir, "everyrust_camera")
    if (!isClean) folder.deleteRecursively()
    isClean = true
    folder.mkdirs()
    return folder
}

/** An upright and smaller copy as a JPEG file, without what the camera wrote in it. */
private fun save(context: Context, image: ImageProxy, side: Int): Photo {
    val turn = image.imageInfo.rotationDegrees
    val large = image.use { it.toBitmap() }
    val scale = (side.toFloat() / max(large.width, large.height)).coerceAtMost(1f)
    val matrix =
        Matrix().apply {
            postScale(scale, scale)
            postRotate(turn.toFloat())
        }
    val upright = Bitmap.createBitmap(large, 0, 0, large.width, large.height, matrix, true)
    if (upright !== large) large.recycle()
    val file = File(folder(context), "${UUID.randomUUID()}.jpg")
    file.outputStream().use { upright.compress(Bitmap.CompressFormat.JPEG, 85, it) }
    val photo = Photo(Uri.fromFile(file).toString(), upright.width, upright.height)
    upright.recycle()
    return photo
}

/** Reads one of the photos, and no other file. */
private fun read(context: Context, url: String): String {
    val name = File(requireNotNull(Uri.parse(url).path)).name
    return Base64.encodeToString(File(folder(context), name).readBytes(), Base64.NO_WRAP)
}

// The same fields as in Rust.

@Serializable
private enum class Facing {
    @SerialName("back") Back,
    @SerialName("front") Front,
}

@Serializable
private class CameraInput(val label: String, val facing: Facing, val width: Int, val height: Int)

@Serializable
private enum class CameraEvent {
    @SerialName("started") Started,
    @SerialName("denied") Denied,
    @SerialName("unavailable") Unavailable,
}

@Serializable private class Capture(val side: Int)

@Serializable private class ReadPhoto(val url: String)

@Serializable private class Photo(val url: String, val width: Int, val height: Int)
