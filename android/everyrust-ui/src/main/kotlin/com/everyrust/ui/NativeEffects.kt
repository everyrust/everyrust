package com.everyrust.ui

import android.content.Context
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException
import java.io.InterruptedIOException
import java.net.URLDecoder
import java.nio.file.Files
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.time.LocalDateTime
import java.time.temporal.ChronoUnit
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import okhttp3.Call
import okhttp3.Callback
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response

/** Does the work that the Rust app asks for. */
internal fun interface EffectRunner {
    /**
     * Starts [effect] without waiting for it, and calls [done] once on the main thread when it
     * ends. Storage effects have to be done in the order of the calls.
     */
    fun run(effect: Effect, done: (EffectResult) -> Unit)
}

/** Uses OkHttp, files and the clock. */
internal class NativeEffects(directory: File, private val mainThread: Executor) : EffectRunner {
    constructor(
        context: Context
    ) : this(File(context.filesDir, "everyrust-storage"), context.mainExecutorCompat())

    private val storage = Storage(directory)

    /** One thread, so that a read sees the writes before it. */
    private val storageThread = Executors.newSingleThreadExecutor()

    // The same time as on Apple platforms.
    private val client =
        OkHttpClient.Builder()
            .connectTimeout(TIMEOUT, TimeUnit.SECONDS)
            .readTimeout(TIMEOUT, TimeUnit.SECONDS)
            .writeTimeout(TIMEOUT, TimeUnit.SECONDS)
            .build()

    override fun run(effect: Effect, done: (EffectResult) -> Unit) {
        val finish = { result: EffectResult -> mainThread.execute { done(result) } }
        when (effect) {
            is Effect.Http -> send(effect, finish)
            is Effect.Now -> {
                val now = LocalDateTime.now().truncatedTo(ChronoUnit.MINUTES)
                finish(EffectResult.Now(now.toLocalDate(), now.toLocalTime()))
            }
            else -> storageThread.execute { finish(storage.run(effect)) }
        }
    }

    private fun send(http: Effect.Http, finish: (EffectResult) -> Unit) {
        val url = http.url.toHttpUrlOrNull()
        if (url == null) {
            finish(EffectResult.Failed(FailureReason.Url, http.url))
            return
        }
        val request =
            try {
                // OkHttp wants a body for these methods, even an empty one.
                val hasBody = http.body.isNotEmpty() || http.method in setOf("POST", "PUT", "PATCH")
                Request.Builder()
                    .url(url)
                    .method(http.method, if (hasBody) http.body.toRequestBody() else null)
                    .apply { http.headers.forEach { addHeader(it.name, it.value) } }
                    .build()
            } catch (e: IllegalArgumentException) {
                // For example a GET request with a body.
                finish(failed(e))
                return
            }
        client
            .newCall(request)
            .enqueue(
                object : Callback {
                    override fun onFailure(call: Call, e: IOException) = finish(failed(e))

                    override fun onResponse(call: Call, response: Response) {
                        val result =
                            try {
                                response.use {
                                    EffectResult.Response(
                                        it.code,
                                        it.headers.map { (name, value) -> HttpHeader(name, value) },
                                        it.body!!.bytes(),
                                    )
                                }
                            } catch (e: IOException) {
                                failed(e)
                            }
                        finish(result)
                    }
                }
            )
    }

    private companion object {
        const val TIMEOUT = 60L
    }
}

private fun Context.mainExecutorCompat(): Executor {
    val handler = android.os.Handler(mainLooper)
    return Executor { handler.post(it) }
}

private fun failed(e: Exception): EffectResult.Failed {
    // Includes SocketTimeoutException.
    val reason = if (e is InterruptedIOException) FailureReason.Timeout else FailureReason.Io
    return EffectResult.Failed(reason, e.message ?: e.toString())
}

/** Keeps each value in its own file. */
private class Storage(private val directory: File) {
    fun run(effect: Effect): EffectResult =
        try {
            when (effect) {
                is Effect.StorageRead -> EffectResult.Value(read(file(effect.key)))
                is Effect.StorageWrite -> {
                    val file = file(effect.key)
                    val previous = read(file)
                    write(file, effect.value)
                    EffectResult.Value(previous)
                }
                is Effect.StorageDelete -> {
                    val file = file(effect.key)
                    val previous = read(file)
                    if (previous != null) Files.delete(file.toPath())
                    EffectResult.Value(previous)
                }
                is Effect.StorageKeys -> EffectResult.Keys(keys())
                is Effect.Http,
                is Effect.Now,
                is Effect.Message -> error("not a storage effect")
            }
        } catch (e: IOException) {
            failed(e)
        }

    private fun read(file: File): ByteArray? =
        try {
            file.readBytes()
        } catch (e: FileNotFoundException) {
            // Also thrown for a file that exists but can't be opened.
            if (file.exists()) throw e
            null
        }

    /** A crash leaves the old value, and not half of the new one. */
    private fun write(file: File, value: ByteArray) {
        Files.createDirectories(directory.toPath())
        val temporary = File(directory, "new.tmp")
        FileOutputStream(temporary).use {
            it.write(value)
            it.fd.sync()
        }
        Files.move(temporary.toPath(), file.toPath(), ATOMIC_MOVE, REPLACE_EXISTING)
    }

    private fun keys(): List<String> {
        if (!directory.exists()) return emptyList()
        val names = directory.list() ?: throw IOException("can't read $directory")
        return names
            .filter { it.endsWith(SUFFIX) }
            .map { URLDecoder.decode(it.removeSuffix(SUFFIX), "UTF-8") }
    }

    /**
     * Keys can have any characters. Capitals are escaped too, because some file systems treat "a"
     * and "A" as the same name.
     */
    private fun file(key: String): File {
        val name =
            key.encodeToByteArray().joinToString("") { byte ->
                val char = byte.toInt().toChar()
                if (char in 'a'..'z' || char in '0'..'9' || char == '-' || char == '_') {
                    char.toString()
                } else {
                    "%%%02X".format(byte)
                }
            }
        return File(directory, name + SUFFIX)
    }

    private companion object {
        const val SUFFIX = ".value"
    }
}
