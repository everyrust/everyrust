package com.everyrust.location

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.LocationManager
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.core.content.ContextCompat
import androidx.core.location.LocationManagerCompat
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginDenied
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import com.everyrust.ui.askActivity
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.location.CurrentLocationRequest
import com.google.android.gms.location.LocationServices
import com.google.android.gms.location.Priority
import com.google.android.gms.tasks.CancellationTokenSource
import com.google.android.gms.tasks.Task
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_location`:
 * `EveryrustApp(library = "...", plugins = listOf(LocationPlugin()))`.
 *
 * It asks for `ACCESS_COARSE_LOCATION`, and also for `ACCESS_FINE_LOCATION` if the app has it in
 * its manifest.
 */
class LocationPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_location.current") { context, wanted: CurrentLocation ->
            context.locate(wanted.precise)
        }
    }
}

private const val FINE = Manifest.permission.ACCESS_FINE_LOCATION
private const val COARSE = Manifest.permission.ACCESS_COARSE_LOCATION

private suspend fun Context.locate(wanted: Boolean): Location {
    // Fused Location is a part of Google Play services.
    val services = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(this)
    if (services != ConnectionResult.SUCCESS) throw PluginUnavailable()
    // Off for all apps.
    val system = getSystemService(LocationManager::class.java) ?: throw PluginUnavailable()
    if (!LocationManagerCompat.isLocationEnabled(system)) throw PluginUnavailable()
    // Android 12 and later let the user choose an approximate location instead of a precise one,
    // so a precise one asks for both.
    val asked = if (wanted && asksFor(FINE)) arrayOf(FINE, COARSE) else arrayOf(COARSE)
    if (!isAllowed(COARSE) && !isAllowed(FINE)) {
        val answers = askActivity(RequestMultiplePermissions(), asked)
        if (answers.values.none { it }) throw PluginDenied()
    }
    val precise = wanted && isAllowed(FINE)
    return current(precise) ?: throw NotFound()
}

/** Only an approximate one if the user allowed only that. */
@SuppressLint("MissingPermission") // It is allowed, from above.
private suspend fun Context.current(precise: Boolean): Location? {
    val request =
        CurrentLocationRequest.Builder()
            .setPriority(
                if (precise) Priority.PRIORITY_HIGH_ACCURACY
                else Priority.PRIORITY_BALANCED_POWER_ACCURACY
            )
            // One from a moment ago is as good, and faster.
            .setMaxUpdateAgeMillis(10_000)
            .setDurationMillis(30_000)
            .build()
    val client = LocationServices.getFusedLocationProviderClient(this)
    val cancel = CancellationTokenSource()
    val found =
        try {
            client.getCurrentLocation(request, cancel.token).answer()
        } finally {
            // Google Play services stops looking, also if Rust no longer waits.
            cancel.cancel()
        }
    return found?.let {
        Location(
            latitude = it.latitude,
            longitude = it.longitude,
            accuracy = it.accuracy.toDouble(),
            time = it.time,
            precise = precise,
        )
    }
}

private fun Context.isAllowed(permission: String) =
    ContextCompat.checkSelfPermission(this, permission) == PackageManager.PERMISSION_GRANTED

private fun Context.asksFor(permission: String): Boolean {
    val info = packageManager.getPackageInfo(packageName, PackageManager.GET_PERMISSIONS)
    return info.requestedPermissions.orEmpty().contains(permission)
}

private suspend fun <T> Task<T>.answer(): T = suspendCancellableCoroutine { done ->
    addOnSuccessListener { done.resume(it) }
    addOnFailureListener { done.resumeWithException(it) }
    addOnCanceledListener { done.cancel() }
}

private class NotFound : Exception("the location was not found")

// The same fields as in Rust.

@Serializable private class CurrentLocation(val precise: Boolean)

@Serializable
private class Location(
    val latitude: Double,
    val longitude: Double,
    val accuracy: Double,
    /** In milliseconds since 1970. */
    val time: Long,
    val precise: Boolean,
)
