package com.everyrust.share

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_share`:
 * `EveryrustApp(library = "...", plugins = listOf(SharePlugin()))`.
 */
class SharePlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_share.share") { context, share: Share ->
            val content =
                Intent(Intent.ACTION_SEND)
                    .setType("text/plain")
                    .putExtra(Intent.EXTRA_TEXT, listOfNotNull(share.text, share.link).joinToString("\n"))
            context.open(Intent.createChooser(content, null))
        }
        registry.call("everyrust_share.copy") { context, copy: CopyText ->
            context.clipboard.setPrimaryClip(ClipData.newPlainText(null, copy.text))
        }
        registry.call("everyrust_share.open") { context, link: OpenLink ->
            val url = Uri.parse(link.url).normalizeScheme()
            requireNotNull(url.scheme) { "this is not a link" }
            context.open(Intent(Intent.ACTION_VIEW, url))
        }
        registry.call("everyrust_share.settings") { context, _: OpenSettings ->
            val app = Uri.fromParts("package", context.packageName, null)
            context.open(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app))
        }
        registry.view("everyrust_share.paste") { _: PasteButton, send: (String) -> Unit, modifier ->
            Paste(send, modifier)
        }
    }
}

/** Android has no button of its own for this. The word is the system's, in the user's language. */
@Composable
private fun Paste(send: (String) -> Unit, modifier: Modifier) {
    val context = LocalContext.current
    TextButton(
        onClick = {
            val item = context.clipboard.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)
            item?.coerceToText(context)?.toString()?.takeIf { it.isNotEmpty() }?.let(send)
        },
        modifier,
    ) {
        Text(stringResource(android.R.string.paste))
    }
}

private val Context.clipboard
    get() = getSystemService(ClipboardManager::class.java)

private fun Context.open(intent: Intent) {
    if (this !is Activity) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        startActivity(intent)
    } catch (_: ActivityNotFoundException) {
        throw PluginUnavailable()
    }
}

// The same fields as in Rust.

@Serializable private class Share(val text: String?, val link: String?)

@Serializable private class CopyText(val text: String)

@Serializable private class OpenLink(val url: String)

@Serializable private class OpenSettings

/** The label is for browsers. */
@Serializable private class PasteButton(val label: String)
