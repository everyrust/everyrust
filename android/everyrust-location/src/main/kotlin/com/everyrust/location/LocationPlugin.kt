package com.everyrust.location

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.LocationManager
import android.os.Build
import android.os.CancellationSignal
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.activity.result.contract.ActivityResultContracts.StartIntentSenderForResult
import androidx.core.content.ContextCompat
import androidx.core.location.LocationManagerCompat
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginDenied
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import com.everyrust.ui.askActivity
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.common.api.ApiException
import com.google.android.gms.common.api.ResolvableApiException
import com.google.android.gms.location.CurrentLocationRequest
import com.google.android.gms.location.LocationRequest
import com.google.android.gms.location.LocationServices
import com.google.android.gms.location.LocationSettingsRequest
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
 * its manifest. It uses Fused Location of Google Play services, and the `LocationManager` of
 * Android on phones without them.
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
    // Android 12 and later let the user choose an approximate location instead of a precise one,
    // so a precise one asks for both.
    val canBePrecise = wanted && asksFor(FINE)
    val asked = if (canBePrecise) arrayOf(FINE, COARSE) else arrayOf(COARSE)
    if (!isAllowed(COARSE) && !isAllowed(FINE)) {
        val answers = askActivity(RequestMultiplePermissions(), asked)
        if (answers.values.none { it }) throw PluginDenied()
    } else if (canBePrecise && !isAllowed(FINE)) {
        // The user allowed only an approximate location. Android 12 and later ask whether to make
        // it precise. A no is still the approximate location.
        askActivity(RequestMultiplePermissions(), asked)
    }
    val precise = wanted && isAllowed(FINE)
    // Fused Location is a part of Google Play services, which some phones don't have.
    val services = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(this)
    val found =
        if (services == ConnectionResult.SUCCESS) {
            turnOn(priority(precise))
            fused(precise)
        } else {
            platform(precise)
        }
    return found?.let {
        Location(
            latitude = it.latitude,
            longitude = it.longitude,
            accuracy = it.accuracy.toDouble(),
            time = it.time,
            precise = precise,
        )
    } ?: throw NotFound()
}

private fun priority(precise: Boolean) =
    if (precise) Priority.PRIORITY_HIGH_ACCURACY else Priority.PRIORITY_BALANCED_POWER_ACCURACY

private fun Context.isOn(): Boolean {
    val system = getSystemService(LocationManager::class.java) ?: return false
    return LocationManagerCompat.isLocationEnabled(system)
}

/**
 * If location is off for all apps, Google Play services asks the user to turn it on. A no is
 * [PluginUnavailable].
 */
private suspend fun Context.turnOn(priority: Int) {
    if (isOn()) return
    val settings =
        LocationSettingsRequest.Builder()
            .addLocationRequest(LocationRequest.Builder(priority, 10_000).build())
            .build()
    try {
        LocationServices.getSettingsClient(this).checkLocationSettings(settings).answer()
    } catch (problem: ResolvableApiException) {
        val question = IntentSenderRequest.Builder(problem.resolution).build()
        askActivity(StartIntentSenderForResult(), question)
    } catch (_: ApiException) {
        throw PluginUnavailable()
    }
    if (!isOn()) throw PluginUnavailable()
}

/** Only an approximate one if the user allowed only that. */
@SuppressLint("MissingPermission") // It is allowed, from above.
private suspend fun Context.fused(precise: Boolean): android.location.Location? {
    val request =
        CurrentLocationRequest.Builder()
            .setPriority(priority(precise))
            // One from a moment ago is as good, and faster.
            .setMaxUpdateAgeMillis(10_000)
            .setDurationMillis(30_000)
            .build()
    val client = LocationServices.getFusedLocationProviderClient(this)
    val cancel = CancellationTokenSource()
    return try {
        client.getCurrentLocation(request, cancel.token).answer()
    } finally {
        // Google Play services stops looking, also if Rust no longer waits.
        cancel.cancel()
    }
}

/**
 * Without Google Play services, with the location services of Android itself. It stops after 30
 * seconds.
 */
@SuppressLint("MissingPermission") // It is allowed, from above.
private suspend fun Context.platform(precise: Boolean): android.location.Location? {
    val system = getSystemService(LocationManager::class.java) ?: throw PluginUnavailable()
    if (!LocationManagerCompat.isLocationEnabled(system)) throw PluginUnavailable()
    val provider = provider(system, precise) ?: throw PluginUnavailable()
    return suspendCancellableCoroutine { done ->
        val cancel = CancellationSignal()
        // It stops looking, also if Rust no longer waits.
        done.invokeOnCancellation { cancel.cancel() }
        LocationManagerCompat.getCurrentLocation(
            system,
            provider,
            cancel,
            ContextCompat.getMainExecutor(this),
        ) {
            done.resume(it)
        }
    }
}

/** The best one that is on. Before Android 12, GPS needs the permission for a precise location. */
private fun provider(system: LocationManager, precise: Boolean): String? {
    val providers = buildList {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) add(LocationManager.FUSED_PROVIDER)
        if (precise) add(LocationManager.GPS_PROVIDER)
        add(LocationManager.NETWORK_PROVIDER)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) add(LocationManager.GPS_PROVIDER)
    }
    return providers.firstOrNull { system.isProviderEnabled(it) }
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
