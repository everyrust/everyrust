package com.everyrust.scan

import android.content.Context
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.common.moduleinstall.InstallStatusListener
import com.google.android.gms.common.moduleinstall.ModuleInstall
import com.google.android.gms.common.moduleinstall.ModuleInstallRequest
import com.google.android.gms.common.moduleinstall.ModuleInstallStatusUpdate
import com.google.android.gms.common.moduleinstall.ModuleInstallStatusUpdate.InstallState
import com.google.android.gms.tasks.Task
import com.google.mlkit.common.MlKitException
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScanner
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_scan`:
 * `EveryrustApp(library = "...", plugins = listOf(ScanPlugin()))`.
 *
 * It opens Google's code scanner, a screen of Google Play services. That screen uses the camera, so
 * the app needs no permission for it.
 */
class ScanPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_scan.scan") { context, wanted: ScanCode ->
            context.scan(wanted.formats)
        }
    }
}

private suspend fun Context.scan(formats: List<String>): Code? {
    // The scanner is a part of Google Play services, which some phones don't have.
    val services = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(this)
    if (services != ConnectionResult.SUCCESS) throw PluginUnavailable()
    val wanted = formats.ifEmpty { ALL }.flatMap(::mlKit)
    val options =
        GmsBarcodeScannerOptions.Builder()
            .setBarcodeFormats(wanted.first(), *wanted.drop(1).toIntArray())
            .build()
    val scanner = GmsBarcodeScanning.getClient(this, options)
    install(scanner)
    val barcode =
        try {
            scanner.startScan().answer()
        } catch (problem: MlKitException) {
            if (problem.errorCode == MlKitException.UNAVAILABLE) throw PluginUnavailable()
            throw problem
        } ?: return null
    // A code with only bytes, and no text. The scanner has closed, and opening it again would find
    // the same code, so it is an error, as on iOS.
    val text = barcode.rawValue ?: throw NoText()
    // As on iOS, which reads it as EAN-13.
    if (barcode.format == Barcode.FORMAT_UPC_A) return Code(text = "0$text", format = "ean13")
    // The scanner looks only for these.
    val format = ALL.first { barcode.format in mlKit(it) }
    return Code(text = text, format = format)
}

/** The names in Rust, which iOS and browsers also read. */
private val ALL =
    listOf(
        "qr",
        "aztec",
        "data_matrix",
        "pdf417",
        "ean13",
        "ean8",
        "upc_e",
        "code128",
        "code39",
        "code93",
        "codabar",
        "itf",
    )

/** What ML Kit calls them. UPC-A is an EAN-13 code, as on iOS. */
private fun mlKit(format: String): List<Int> =
    when (format) {
        "qr" -> listOf(Barcode.FORMAT_QR_CODE)
        "aztec" -> listOf(Barcode.FORMAT_AZTEC)
        "data_matrix" -> listOf(Barcode.FORMAT_DATA_MATRIX)
        "pdf417" -> listOf(Barcode.FORMAT_PDF417)
        "ean13" -> listOf(Barcode.FORMAT_EAN_13, Barcode.FORMAT_UPC_A)
        "ean8" -> listOf(Barcode.FORMAT_EAN_8)
        "upc_e" -> listOf(Barcode.FORMAT_UPC_E)
        "code128" -> listOf(Barcode.FORMAT_CODE_128)
        "code39" -> listOf(Barcode.FORMAT_CODE_39)
        "code93" -> listOf(Barcode.FORMAT_CODE_93)
        "codabar" -> listOf(Barcode.FORMAT_CODABAR)
        "itf" -> listOf(Barcode.FORMAT_ITF)
        else -> emptyList()
    }

/**
 * Google Play services downloads the scanner the first time that an app needs it, once for all
 * apps. An app from Google Play has it already, from its manifest.
 */
private suspend fun Context.install(scanner: GmsBarcodeScanner) {
    val modules = ModuleInstall.getClient(this)
    if (modules.areModulesAvailable(scanner).answer()?.areModulesAvailable() == true) return
    suspendCancellableCoroutine { done ->
        val listener =
            object : InstallStatusListener {
                override fun onInstallStatusUpdated(update: ModuleInstallStatusUpdate) {
                    val result =
                        when (update.installState) {
                            InstallState.STATE_COMPLETED -> Result.success(Unit)
                            InstallState.STATE_FAILED,
                            InstallState.STATE_CANCELED -> Result.failure(PluginUnavailable())
                            else -> return
                        }
                    modules.unregisterListener(this)
                    if (done.isActive) done.resumeWith(result)
                }
            }
        done.invokeOnCancellation { modules.unregisterListener(listener) }
        val request =
            ModuleInstallRequest.newBuilder().addApi(scanner).setListener(listener).build()
        modules
            .installModules(request)
            .addOnSuccessListener {
                if (it.areModulesAlreadyInstalled()) {
                    modules.unregisterListener(listener)
                    if (done.isActive) done.resume(Unit)
                }
            }
            .addOnFailureListener {
                modules.unregisterListener(listener)
                if (done.isActive) done.resumeWithException(PluginUnavailable())
            }
    }
}

/** `null` if it was cancelled, such as when the user closes the scanner. */
private suspend fun <T> Task<T>.answer(): T? = suspendCancellableCoroutine { done ->
    addOnSuccessListener { done.resume(it) }
    addOnFailureListener { done.resumeWithException(it) }
    addOnCanceledListener { done.resume(null) }
}

private class NoText : Exception("this code has no text")

// The same fields as in Rust.

@Serializable private class ScanCode(val formats: List<String>)

@Serializable private class Code(val text: String, val format: String)
