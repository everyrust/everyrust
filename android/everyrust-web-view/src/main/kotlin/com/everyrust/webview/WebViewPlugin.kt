package com.everyrust.webview

import android.net.Uri
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_web_view`:
 * `EveryrustApp(library = "...", plugins = listOf(WebViewPlugin()))`.
 */
class WebViewPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.view("everyrust_web_view.page") { page: Page, send: (PageEvent) -> Unit, modifier ->
            PageView(page, send, modifier)
        }
        registry.call("everyrust_web_view.sign_in") { context, signIn: SignIn ->
            context.signInWithBrowser(signIn)
        }
    }
}

// The same names as in Rust.

@Serializable
internal class Page(val url: String, val label: String, val hosts: List<String>, val height: Int) {
    /** The same as `WebPage::allows` in Rust. */
    fun allows(url: Uri): Boolean {
        val host = url.host?.lowercase() ?: return false
        val isWeb = url.scheme?.lowercase().let { it == "https" || it == "http" }
        return isWeb && hosts.any { host == it || host.endsWith(".$it") }
    }
}

@Serializable
internal class PageEvent(
    val kind: String,
    val url: String,
    val title: String? = null,
    val message: String? = null,
)

@Serializable
internal class SignIn(
    val url: String,
    @SerialName("callback_scheme") val callbackScheme: String,
    val ephemeral: Boolean,
)
