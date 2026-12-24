package com.everyrust.ui

import android.os.Handler
import android.os.Looper
import android.util.Log
import java.io.DataInputStream
import java.io.IOException
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.Callable
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors
import kotlin.concurrent.thread

/**
 * Asks the Rust code that `everyrust dev` runs on the computer. It is there again after each
 * change of the code, in the same place, and then the open app shows it. Only for debug builds.
 */
internal class DevTransport
private constructor(
    private val calls: Connection,
    private val changes: Connection,
    own: () -> Transport,
) : Transport {
    /** The Rust code in the app, for when the server is stopped. */
    private val own by lazy(own)
    private var isConnected = true

    override fun start() = ask('s')

    override fun dispatch(event: ByteArray) =
        if (isConnected) ask('d', event) else own.dispatch(event)

    override fun resolve(response: ByteArray) =
        if (isConnected) ask('r', response) else own.resolve(response)

    override fun onReload(show: (ByteArray) -> Unit) {
        val main = Handler(Looper.getMainLooper())
        thread(isDaemon = true, name = "everyrust-dev") {
            try {
                while (true) {
                    changes.read()
                    main.post { show(ask('l')) }
                }
            } catch (_: IOException) {
                main.post {
                    Log.w(TAG, "`everyrust dev` was stopped, so the app starts with its own code")
                    isConnected = false
                    show(own.start())
                }
            }
        }
    }

    private fun ask(kind: Char, content: ByteArray = ByteArray(0)): ByteArray =
        try {
            onNetwork {
                calls.write(byteArrayOf(kind.code.toByte()) + content)
                calls.read()
            }
        } catch (_: IOException) {
            // `onReload` finds out too.
            """{"patches":[],"effects":[],"error":"the development server is gone"}"""
                .encodeToByteArray()
        }

    companion object {
        private const val TAG = "Everyrust"

        /** Android forbids the network on the main thread, so the main thread waits for this. */
        private val network = Executors.newSingleThreadExecutor { task ->
            Thread(task, "everyrust-calls").apply { isDaemon = true }
        }

        private fun <T> onNetwork(work: () -> T): T =
            try {
                network.submit(Callable(work)).get()
            } catch (e: ExecutionException) {
                throw e.cause ?: e
            }

        /** Gives null if no server is there for the app [name]. */
        fun connect(name: String, own: () -> Transport, port: Int = 7878): DevTransport? =
            try {
                onNetwork {
                    DevTransport(
                        Connection("calls", name, port),
                        Connection("changes", name, port),
                        own,
                    )
                }
            } catch (_: IOException) {
                null
            }
    }

    /** Sends and receives messages that have their length in front. */
    private class Connection(purpose: String, name: String, port: Int) {
        private val socket = Socket()
        private val input by lazy { DataInputStream(socket.getInputStream().buffered()) }

        init {
            try {
                socket.tcpNoDelay = true
                // `adb reverse` leads from here to the computer.
                socket.connect(InetSocketAddress("127.0.0.1", port), 1_000)
                socket.soTimeout = 2_000
                write("everyrust 1\n$purpose\n$name".encodeToByteArray())
                if (read().decodeToString() != "welcome") throw IOException("another app")
                socket.soTimeout = 0
            } catch (e: IOException) {
                socket.close()
                throw e
            }
        }

        fun write(message: ByteArray) {
            val length = ByteArray(4) { (message.size shr (24 - 8 * it)).toByte() }
            socket.getOutputStream().write(length + message)
        }

        fun read(): ByteArray = ByteArray(input.readInt()).also(input::readFully)
    }
}
