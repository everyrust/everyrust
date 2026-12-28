package com.everyrust.webview

import android.annotation.SuppressLint
import android.graphics.Bitmap
import android.net.Uri
import android.util.Log
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

/** Android's `WebView`. Compose has none of its own. */
@SuppressLint("SetJavaScriptEnabled")
@Composable
internal fun PageView(page: Page, send: (PageEvent) -> Unit, modifier: Modifier) {
    val latest by rememberUpdatedState(page)
    val sendLatest by rememberUpdatedState(send)
    var view by remember { mutableStateOf<WebView?>(null) }
    var canGoBack by remember { mutableStateOf(false) }
    // The back button goes back in the page first, as in a browser.
    BackHandler(enabled = canGoBack) { view?.goBack() }
    AndroidView(
        factory = { context ->
            WebView(context).apply {
                // Most pages need them.
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
                // The page can't read the files of the app, which Android 10 and below allow.
                settings.allowFileAccess = false
                settings.allowContentAccess = false
                webViewClient =
                    object : WebViewClient() {
                        /** The page that could not be loaded, which Android finishes anyway. */
                        private var failed: String? = null

                        override fun shouldOverrideUrlLoading(
                            view: WebView,
                            request: WebResourceRequest,
                        ): Boolean {
                            // Frames inside the page, such as a video, may come from anywhere.
                            if (!request.isForMainFrame || latest.allows(request.url)) return false
                            sendLatest(PageEvent("blocked", request.url.toString()))
                            return true
                        }

                        override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
                            failed = null
                        }

                        override fun onPageFinished(view: WebView, url: String?) {
                            if (url == null || url == failed) return
                            sendLatest(PageEvent("loaded", url, title = view.title ?: ""))
                        }

                        override fun onReceivedError(
                            view: WebView,
                            request: WebResourceRequest,
                            error: WebResourceError,
                        ) {
                            if (!request.isForMainFrame) return
                            failed = request.url.toString()
                            sendLatest(
                                PageEvent(
                                    "failed",
                                    request.url.toString(),
                                    message = error.description.toString(),
                                )
                            )
                        }

                        override fun doUpdateVisitedHistory(
                            view: WebView,
                            url: String?,
                            isReload: Boolean,
                        ) {
                            canGoBack = view.canGoBack()
                        }
                    }
                view = this
            }
        },
        modifier.fillMaxWidth().height(page.height.dp),
        onRelease = { it.destroy() },
        update = {
            // Only a new address loads, so that the user stays where they are.
            if (it.tag != page.url) {
                it.tag = page.url
                // Not `file:` or `javascript:`, which could reach more than the website.
                if (page.allows(Uri.parse(page.url))) {
                    it.loadUrl(page.url)
                } else {
                    Log.w("Everyrust", "A web page needs an https link, and not ${page.url}")
                }
            }
        },
    )
}
