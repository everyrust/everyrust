package com.everyrust.ui

import android.annotation.SuppressLint
import android.content.Context

/**
 * Where `everyrust run` or `everyrust dev` runs the Rust code. [key] is the secret from the code
 * that the user scanned. Through a cable, there is none. Only for debug builds.
 */
internal data class DevServer(val host: String, val port: Int, val key: String?) {
    companion object {
        /** `adb reverse` leads from here to the computer. */
        val Cable = DevServer("127.0.0.1", 7878, null)

        private const val FILE = "everyrust-dev"
        private val Key = Regex("[0-9a-f]{32}")

        /** Gives null if [address], such as `192.168.1.5:7878`, is not in a local network. */
        fun read(address: String?, key: String?): DevServer? {
            val parts = address?.split(':') ?: return null
            val port = parts.getOrNull(1)?.toIntOrNull()?.takeIf { it in 1..65535 }
            if (parts.size != 2 || port == null || !isLocal(parts[0])) return null
            if (key == null || !Key.matches(key)) return null
            return DevServer(parts[0], port, key)
        }

        /** Anybody can make a link, so it can't lead out of the network at home or at work. */
        private fun isLocal(host: String): Boolean {
            val texts = host.split('.')
            // `010` could be read as 8.
            val bytes = texts.mapNotNull { text ->
                text.toIntOrNull()?.takeIf { it in 0..255 && it.toString() == text }
            }
            if (texts.size != 4 || bytes.size != 4) return false
            return when (bytes[0]) {
                10 -> true
                172 -> bytes[1] in 16..31
                192 -> bytes[1] == 168
                169 -> bytes[1] == 254
                else -> false
            }
        }

        fun saved(context: Context): DevServer? {
            val file = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)
            return read(file.getString("at", null), file.getString("key", null))
        }

        /** At once, because the process of the app reads it next. */
        @SuppressLint("ApplySharedPref")
        fun save(context: Context, server: DevServer) {
            context
                .getSharedPreferences(FILE, Context.MODE_PRIVATE)
                .edit()
                .putString("at", "${server.host}:${server.port}")
                .putString("key", server.key)
                .commit()
        }

        fun forget(context: Context) {
            context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().clear().apply()
        }
    }
}
