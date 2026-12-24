package com.everyrust.ui

/**
 * Sends events to the Rust app, and returns its replies.
 *
 * The calls are synchronous, so a text field never shows a value that the app has not seen yet.
 */
internal interface Transport {
    fun start(): ByteArray

    fun dispatch(event: ByteArray): ByteArray

    /** Gives the app the result of an effect. */
    fun resolve(response: ByteArray): ByteArray

    /** Calls [show] with the whole UI when the app has new code. This is only for development. */
    fun onReload(show: (ByteArray) -> Unit) {}
}

/** Calls the functions that the Rust macro `everyrust_ui::export_app!` defines. */
internal class RustTransport(library: String) : Transport {
    init {
        System.loadLibrary(library)
    }

    external override fun start(): ByteArray

    external override fun dispatch(event: ByteArray): ByteArray

    external override fun resolve(response: ByteArray): ByteArray
}
