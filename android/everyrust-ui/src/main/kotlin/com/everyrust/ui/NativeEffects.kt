package com.everyrust.ui

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException
import java.io.InterruptedIOException
import java.net.URLDecoder
import java.nio.file.Files
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.ProviderException
import java.time.LocalDateTime
import java.time.temporal.ChronoUnit
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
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

/** Uses OkHttp, files, the Keystore, SQLite and the clock. */
internal class NativeEffects(
    directory: File,
    secureDirectory: File,
    secretKey: () -> SecretKey,
    private val mainThread: Executor,
) : EffectRunner {
    constructor(
        context: Context
    ) : this(
        File(context.filesDir, "everyrust-storage"),
        // The key can't be in a backup, so the secrets would be of no use there.
        File(context.noBackupFilesDir, "everyrust-secure"),
        ::keystoreKey,
        context.mainExecutorCompat(),
    )

    private val storage = Storage(directory)
    private val databases = Databases(File(directory, "databases"))
    private val secureStorage = SecureStorage(Storage(secureDirectory), secretKey)

    /** One thread, so that a read sees the writes before it. */
    private val storageThread = Executors.newSingleThreadExecutor()

    /** Another one, so that a long query doesn't hold up the rest. */
    private val databaseThread = Executors.newSingleThreadExecutor()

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
            is Effect.Database -> databaseThread.execute { finish(databases.run(effect)) }
            is Effect.SecureRead,
            is Effect.SecureWrite,
            is Effect.SecureDelete ->
                storageThread.execute { finish(secureStorage.run(effect)) }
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

/**
 * Encrypts each value before [files] gets it, with AES-GCM. That also notices if someone changed
 * a value, or gave it the name of another one.
 */
private class SecureStorage(private val files: Storage, private val secretKey: () -> SecretKey) {
    fun run(effect: Effect): EffectResult =
        try {
            EffectResult.Value(
                when (effect) {
                    is Effect.SecureRead -> files.read(effect.key)?.let { decrypt(effect.key, it) }
                    is Effect.SecureWrite -> {
                        files.write(effect.key, encrypt(effect.key, effect.value))
                        null
                    }
                    is Effect.SecureDelete -> {
                        files.delete(effect.key)
                        null
                    }
                    else -> error("not a secure storage effect")
                }
            )
        } catch (e: IOException) {
            failed(e)
        } catch (e: GeneralSecurityException) {
            failed(e)
        } catch (e: ProviderException) {
            // The Keystore throws this if the hardware fails.
            failed(e)
        }

    private fun encrypt(name: String, value: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(CIPHER)
        // The cipher chooses a new IV each time, which GCM needs to be safe.
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        cipher.updateAAD(name.encodeToByteArray())
        return cipher.iv + cipher.doFinal(value)
    }

    private fun decrypt(name: String, bytes: ByteArray): ByteArray {
        if (bytes.size < IV_BYTES) throw GeneralSecurityException("the value is damaged")
        val cipher = Cipher.getInstance(CIPHER)
        val iv = GCMParameterSpec(TAG_BITS, bytes, 0, IV_BYTES)
        cipher.init(Cipher.DECRYPT_MODE, secretKey(), iv)
        cipher.updateAAD(name.encodeToByteArray())
        return cipher.doFinal(bytes, IV_BYTES, bytes.size - IV_BYTES)
    }

    private companion object {
        const val CIPHER = "AES/GCM/NoPadding"
        const val IV_BYTES = 12
        const val TAG_BITS = 128
    }
}

/** The key of the app. It never leaves the Keystore, and Android removes it with the app. */
private fun keystoreKey(): SecretKey {
    val alias = "everyrust-secure"
    val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    (store.getKey(alias, null) as SecretKey?)?.let {
        return it
    }
    val use = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
    val key =
        KeyGenParameterSpec.Builder(alias, use)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        .apply { init(key) }
        .generateKey()
}

/** Keeps each value in its own file. */
private class Storage(private val directory: File) {
    fun run(effect: Effect): EffectResult =
        try {
            when (effect) {
                is Effect.StorageRead -> EffectResult.Value(read(effect.key))
                is Effect.StorageWrite -> {
                    val previous = read(effect.key)
                    write(effect.key, effect.value)
                    EffectResult.Value(previous)
                }
                is Effect.StorageDelete -> {
                    val previous = read(effect.key)
                    delete(effect.key)
                    EffectResult.Value(previous)
                }
                is Effect.StorageKeys -> EffectResult.Keys(keys())
                else -> error("not a storage effect")
            }
        } catch (e: IOException) {
            failed(e)
        }

    fun read(key: String): ByteArray? {
        val file = file(key)
        return try {
            file.readBytes()
        } catch (e: FileNotFoundException) {
            // Also thrown for a file that exists but can't be opened.
            if (file.exists()) throw e
            null
        }
    }

    fun delete(key: String) {
        Files.deleteIfExists(file(key).toPath())
    }

    /** A crash leaves the old value, and not half of the new one. */
    fun write(key: String, value: ByteArray) {
        Files.createDirectories(directory.toPath())
        val temporary = File(directory, "new.tmp")
        FileOutputStream(temporary).use {
            it.write(value)
            it.fd.sync()
        }
        Files.move(temporary.toPath(), file(key).toPath(), ATOMIC_MOVE, REPLACE_EXISTING)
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
