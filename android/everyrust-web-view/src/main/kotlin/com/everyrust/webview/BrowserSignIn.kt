package com.everyrust.webview

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.browser.auth.AuthTabIntent
import com.everyrust.ui.PluginUnavailable
import com.everyrust.ui.askActivity
import java.lang.ref.WeakReference

/**
 * Opens the page in an Auth Tab of the browser, which closes when the website opens the scheme.
 * Browsers without Auth Tab open a Custom Tab instead, and send the link to [BrowserRedirect].
 *
 * The answer is `null` if the user closes it.
 */
internal suspend fun Context.signInWithBrowser(signIn: SignIn): String? {
    val activity = this as? Activity ?: throw PluginUnavailable()
    val url = Uri.parse(signIn.url)
    requireNotNull(url.scheme) { "this is not a link" }
    val tab = AuthTabIntent.Builder().setEphemeralBrowsingEnabled(signIn.ephemeral).build()
    // What `tab.launch` adds, which needs a launcher of its own.
    tab.intent.data = url
    tab.intent.putExtra(AuthTabIntent.EXTRA_REDIRECT_SCHEME, signIn.callbackScheme)
    BrowserRedirect.wait(signIn.callbackScheme, activity)
    try {
        val result = askActivity(AuthTabIntent.AuthenticateUserResultContract(), tab.intent)
        if (result.resultCode == AuthTabIntent.RESULT_OK) return result.resultUri?.toString()
        // A Custom Tab gives no result, but `BrowserRedirect` may have the link.
        return BrowserRedirect.received
    } finally {
        BrowserRedirect.stop()
    }
}

/**
 * Where a browser without Auth Tab sends the user back with the scheme. It keeps the link for
 * [signInWithBrowser], and goes back to the app, which closes the Custom Tab above it.
 *
 * The app adds it to its manifest, with an intent filter for the scheme.
 */
class BrowserRedirect : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val link = intent?.data
        if (link != null && link.scheme.equals(scheme, ignoreCase = true)) {
            received = link.toString()
        }
        val app = opener.get()
        val back =
            if (app != null) {
                Intent(this, app.javaClass)
                    .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            } else {
                packageManager.getLaunchIntentForPackage(packageName)
            }
        back?.let(::startActivity)
        finish()
    }

    internal companion object {
        /** All of this is on the main thread. */
        private var scheme: String? = null
        private var opener = WeakReference<Activity>(null)
        var received: String? = null
            private set

        fun wait(scheme: String, opener: Activity) {
            this.scheme = scheme
            this.opener = WeakReference(opener)
            received = null
        }

        fun stop() {
            scheme = null
            received = null
        }
    }
}
