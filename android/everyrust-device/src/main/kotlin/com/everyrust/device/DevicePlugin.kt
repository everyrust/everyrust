package com.everyrust.device

import android.app.Activity
import android.content.Context
import android.os.Build
import androidx.core.app.LocaleManagerCompat
import androidx.core.content.pm.PackageInfoCompat
import androidx.core.view.HapticFeedbackConstantsCompat
import androidx.core.view.ViewCompat
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_device`:
 * `EveryrustApp(library = "...", plugins = listOf(DevicePlugin()))`.
 */
class DevicePlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_device.read") { context, _: ReadDevice -> context.device() }
        registry.call("everyrust_device.haptic") { context, haptic: HapticCall ->
            // A view does it, so it needs no permission and follows the user's settings.
            val view = (context as? Activity)?.window?.decorView ?: throw PluginUnavailable()
            ViewCompat.performHapticFeedback(view, haptic.constant)
            Unit
        }
    }
}

private fun Context.device(): Device {
    val app = packageManager.getPackageInfo(packageName, 0)
    return Device(
        platform = "Android",
        appVersion = app.versionName,
        appBuild = PackageInfoCompat.getLongVersionCode(app).toString(),
        systemVersion = Build.VERSION.RELEASE,
        model = "${Build.MANUFACTURER} ${Build.MODEL}",
        languages = languages(),
    )
}

/**
 * What the user chose for this app, and then for the device. The languages in `resources` are in
 * another order: first the one that the app or one of its libraries has texts for.
 */
private fun Context.languages(): List<String> =
    listOf(
            LocaleManagerCompat.getApplicationLocales(this),
            LocaleManagerCompat.getSystemLocales(this),
        )
        .flatMap { list -> List(list.size()) { list[it]!!.toLanguageTag() } }
        .distinct()

// The same names as in Rust.

@Serializable private class ReadDevice

@Serializable
private class Device(
    val platform: String,
    @SerialName("app_version") val appVersion: String?,
    @SerialName("app_build") val appBuild: String,
    @SerialName("system_version") val systemVersion: String,
    val model: String,
    val languages: List<String>,
)

/** Older versions of Android use the closest one that they have. */
@Serializable
private enum class HapticCall(val constant: Int) {
    Success(HapticFeedbackConstantsCompat.CONFIRM),
    Error(HapticFeedbackConstantsCompat.REJECT),
    Selection(HapticFeedbackConstantsCompat.SEGMENT_TICK),
    Tap(HapticFeedbackConstantsCompat.CONTEXT_CLICK),
}
