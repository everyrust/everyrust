package com.everyrust.sound

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.media.MediaMetadataRetriever
import android.media.MediaRecorder
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.util.Base64
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.core.content.ContextCompat
import androidx.core.net.toUri
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginDenied
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import com.everyrust.ui.askActivity
import java.io.File
import java.util.UUID
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_sound`:
 * `EveryrustApp(library = "...", plugins = listOf(SoundPlugin()))`.
 */
class SoundPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_sound.play") { context, sound: PlaySound -> play(context, sound) }
        registry.call("everyrust_sound.record") { context, _: RecordSound ->
            Recorder.start(context)
        }
        registry.call("everyrust_sound.stop") { _, _: StopRecording -> Recorder.stop() }
        registry.call("everyrust_sound.read") { context, recording: ReadRecording ->
            withContext(Dispatchers.IO) { Recorder.read(context, recording.url) }
        }
        // The player sends nothing.
        registry.view("everyrust_sound.player") {
            player: SoundPlayer,
            _: (String) -> Unit,
            modifier ->
            SoundPlayerView(player, modifier)
        }
    }
}

/** A short sound, such as a tap. It is quiet when the phone is, as the sounds of the system are. */
private val effect =
    AudioAttributes.Builder()
        .setUsage(C.USAGE_ASSISTANCE_SONIFICATION)
        .setContentType(C.AUDIO_CONTENT_TYPE_SONIFICATION)
        .build()

/** Plays a short sound to the end. Without the audio focus, the music of other apps goes on. */
private suspend fun play(context: Context, sound: PlaySound) {
    // Media3 reads a `data:` URL itself.
    val url =
        sound.bytes?.let { "data:;base64,$it" }
            ?: sound.url
            ?: throw IllegalArgumentException("there is no sound")
    val player =
        ExoPlayer.Builder(context.applicationContext).setAudioAttributes(effect, false).build()
    try {
        suspendCancellableCoroutine { done ->
            player.addListener(
                object : Player.Listener {
                    override fun onPlaybackStateChanged(state: Int) {
                        if (state == Player.STATE_ENDED && done.isActive) done.resume(Unit)
                    }

                    override fun onPlayerError(error: PlaybackException) {
                        if (done.isActive) done.resumeWithException(error)
                    }
                }
            )
            player.setMediaItem(MediaItem.fromUri(url))
            player.prepare()
            player.play()
        }
    } finally {
        player.release()
    }
}

/**
 * Records from the microphone into an M4A file. It is one for the whole app, also when Android
 * makes the activity again.
 */
private object Recorder {
    private var recorder: MediaRecorder? = null
    private var file: File? = null
    private var started = 0L
    private var isClean = false

    /** Where the recordings are, without those of the last time. */
    private fun folder(context: Context): File {
        val folder = File(context.cacheDir, "everyrust_sound")
        if (!isClean) folder.deleteRecursively()
        isClean = true
        folder.mkdirs()
        return folder
    }

    suspend fun start(context: Context) {
        check(recorder == null) { "it records already" }
        val packages = context.packageManager
        if (!packages.hasSystemFeature(PackageManager.FEATURE_MICROPHONE)) throw PluginUnavailable()
        val microphone = Manifest.permission.RECORD_AUDIO
        val isAllowed =
            ContextCompat.checkSelfPermission(context, microphone) ==
                PackageManager.PERMISSION_GRANTED
        // Android asks only if the user didn't say no twice before.
        if (!isAllowed && !context.askActivity(RequestPermission(), microphone)) {
            throw PluginDenied()
        }
        // Another call could have started while the user was asked.
        check(recorder == null) { "it records already" }
        val app = context.applicationContext
        val file = File(folder(app), "${UUID.randomUUID()}.m4a")
        val recorder =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) MediaRecorder(app)
            else @Suppress("DEPRECATION") MediaRecorder()
        try {
            recorder.setAudioSource(MediaRecorder.AudioSource.MIC)
            recorder.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
            recorder.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
            recorder.setAudioSamplingRate(44_100)
            recorder.setAudioEncodingBitRate(96_000)
            recorder.setAudioChannels(1)
            recorder.setOutputFile(file.path)
            recorder.prepare()
            recorder.start()
        } catch (error: Exception) {
            recorder.release()
            file.delete()
            throw error
        }
        this.recorder = recorder
        this.file = file
        started = SystemClock.elapsedRealtime()
    }

    fun stop(): Recording? {
        val recorder = recorder ?: return null
        val file = checkNotNull(file)
        this.recorder = null
        this.file = null
        val millis = SystemClock.elapsedRealtime() - started
        try {
            recorder.stop()
        } catch (_: RuntimeException) {
            // MediaRecorder has no file if it stops right after it started.
            file.delete()
            throw IllegalStateException("the recording is too short")
        } finally {
            recorder.release()
        }
        val url = Uri.fromFile(file).toString()
        return Recording(url, duration(file) ?: millis, file.length(), "audio/mp4")
    }

    /** How long the file plays, in milliseconds. */
    private fun duration(file: File): Long? {
        val retriever = MediaMetadataRetriever()
        return try {
            retriever.setDataSource(file.path)
            retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull()
        } catch (_: RuntimeException) {
            null
        } finally {
            retriever.release()
        }
    }

    /** Reads one of the recordings, and no other file. */
    fun read(context: Context, url: String): String {
        val name = File(requireNotNull(url.toUri().path)).name
        val file = File(File(context.cacheDir, "everyrust_sound"), name)
        return Base64.encodeToString(file.readBytes(), Base64.NO_WRAP)
    }
}

// The same fields as in Rust.

@Serializable internal class SoundPlayer(val url: String, val title: String)

/** One of the two. [bytes] are Base64. */
@Serializable internal class PlaySound(val url: String? = null, val bytes: String? = null)

@Serializable internal class RecordSound

@Serializable internal class StopRecording

@Serializable internal class ReadRecording(val url: String)

/** [duration] is in milliseconds, and [size] in bytes. */
@Serializable
internal class Recording(val url: String, val duration: Long, val size: Long, val type: String)
