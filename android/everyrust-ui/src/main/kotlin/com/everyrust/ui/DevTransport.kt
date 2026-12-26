package com.everyrust.ui

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.system.Os
import android.system.OsConstants
import android.util.Log
import android.widget.Toast
import java.io.DataInputStream
import java.io.IOException
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.Callable
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors
import kotlin.concurrent.thread

/**
 * Asks the Rust code that `everyrust run` or `everyrust dev` runs on the computer. It is there
 * again after each change of the code, in the same place, and then the open app shows it. Only for
 * debug builds.
 */
internal class DevTransport
private constructor(private val name: String, first: Session, own: () -> Transport) : Transport {
    /** The Rust code in the app, for when the server is stopped. */
    private val own by lazy(own)
    /** Null after the server was stopped. Only for the main thread. */
    private var session: Session? = first

    override fun start() = session?.ask('s') ?: own.start()

    override fun dispatch(event: ByteArray) = session?.ask('d', event) ?: own.dispatch(event)

    override fun resolve(response: ByteArray) =
        session?.ask('r', response) ?: own.resolve(response)

    override fun onReload(show: (ByteArray) -> Unit) {
        val main = Handler(Looper.getMainLooper())
        var current = session ?: return
        thread(isDaemon = true, name = "everyrust-dev") {
            while (true) {
                val now = current
                while (now.waitForChange()) main.post { show(now.ask('l')) }
                // A phone can lose its Wi-Fi for a moment, or while it is locked.
                val new = if (now.server.key == null) null else reconnect(now.server)
                if (new == null) break
                current = new
                main.post {
                    session = new
                    show(new.ask('s'))
                }
            }
            main.post {
                Log.w(TAG, "The computer is gone, so the app starts again with its own code")
                session = null
                show(own.start())
            }
        }
    }

    private fun reconnect(server: DevServer): Session? {
        repeat(5) {
            Thread.sleep(1_000)
            try {
                return Session(server, name)
            } catch (_: IOException) {
                // It is tried again.
            }
        }
        return null
    }

    companion object {
        private const val TAG = "Everyrust"
        private const val TCP_KEEPIDLE = 4
        private const val TCP_KEEPINTVL = 5
        private const val TCP_KEEPCNT = 6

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
        fun connect(context: Context, name: String, own: () -> Transport): DevTransport? {
            val scanned = DevServer.saved(context)
            for (server in listOfNotNull(scanned, DevServer.Cable)) {
                try {
                    return DevTransport(name, onNetwork { Session(server, name) }, own)
                } catch (e: IOException) {
                    if (server != scanned) continue
                    // Its secret is new each time, so an old one is of no use.
                    DevServer.forget(context)
                    Log.w(TAG, "Could not connect to ${server.host}", e)
                    val text = "Could not connect to ${server.host}. Scan the code again"
                    Toast.makeText(context, text, Toast.LENGTH_LONG).show()
                }
            }
            return null
        }
    }

    /** The two connections to a server. */
    private class Session(val server: DevServer, name: String) {
        private val calls = Connection(server, "calls", name)
        private val changes =
            try {
                Connection(server, "changes", name)
            } catch (e: IOException) {
                calls.close()
                throw e
            }

        fun ask(kind: Char, content: ByteArray = ByteArray(0)): ByteArray =
            try {
                onNetwork {
                    // Nothing says when a phone loses its Wi-Fi, and the app must not wait for
                    // ever. Starting the app again and going back to where it was takes longer.
                    if (server.key != null) calls.wait(if (kind in "sl") 60_000 else 10_000)
                    calls.write(byteArrayOf(kind.code.toByte()) + content)
                    calls.read()
                }
            } catch (_: IOException) {
                // An answer that comes later would be taken for that of the next question. The
                // thread that waits for a change then finds out.
                calls.close()
                changes.close()
                """{"patches":[],"effects":[],"error":"the computer does not answer"}"""
                    .encodeToByteArray()
            }

        /** Gives false if the server is gone. */
        fun waitForChange(): Boolean =
            try {
                changes.read()
                true
            } catch (_: IOException) {
                calls.close()
                changes.close()
                false
            }
    }

    /** Sends and receives messages that have their length in front. */
    private class Connection(server: DevServer, purpose: String, name: String) {
        private val socket = Socket()
        private val input by lazy { DataInputStream(socket.getInputStream().buffered()) }

        init {
            try {
                socket.tcpNoDelay = true
                socket.keepAlive = true
                socket.connect(InetSocketAddress(server.host, server.port), 1_500)
                findOutWhenGone()
                socket.soTimeout = 2_000
                val hello = listOfNotNull("everyrust 1", purpose, name, server.key)
                write(hello.joinToString("\n").encodeToByteArray())
                if (read().decodeToString() != "welcome") throw IOException("another app")
                socket.soTimeout = 0
            } catch (e: IOException) {
                socket.close()
                throw e
            }
        }

        /**
         * Finds out in about 25 seconds that the computer is gone, although nothing is sent.
         * Otherwise Android waits 2 hours. It has no names for these options of Linux.
         */
        private fun findOutWhenGone() {
            ParcelFileDescriptor.fromSocket(socket).use { copy ->
                val tcp = OsConstants.IPPROTO_TCP
                Os.setsockoptInt(copy.fileDescriptor, tcp, TCP_KEEPIDLE, 10)
                Os.setsockoptInt(copy.fileDescriptor, tcp, TCP_KEEPINTVL, 5)
                Os.setsockoptInt(copy.fileDescriptor, tcp, TCP_KEEPCNT, 3)
            }
        }

        /** How long to wait for an answer. */
        fun wait(milliseconds: Int) {
            socket.soTimeout = milliseconds
        }

        fun close() = socket.close()

        fun write(message: ByteArray) {
            val length = ByteArray(4) { (message.size shr (24 - 8 * it)).toByte() }
            socket.getOutputStream().write(length + message)
        }

        fun read(): ByteArray = ByteArray(input.readInt()).also(input::readFully)
    }
}
