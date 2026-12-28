package com.everyrust.maps

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.google.android.gms.maps.model.CameraPosition
import com.google.android.gms.maps.model.LatLng
import com.google.maps.android.compose.GoogleMap
import com.google.maps.android.compose.Marker
import com.google.maps.android.compose.rememberCameraPositionState
import com.google.maps.android.compose.rememberUpdatedMarkerState
import kotlin.math.cos
import kotlin.math.log2
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_maps`: `EveryrustApp(plugins = listOf(MapsPlugin()))`.
 * The app gives Google Maps its key in its manifest.
 */
class MapsPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.view("everyrust_maps.map") { map: PlaceMap, send: (String) -> Unit, modifier ->
            PlaceMapView(map, send, modifier)
        }
    }
}

/** Google's own map, with its own markers. TalkBack reads each marker, and the user can tap it. */
@Composable
private fun PlaceMapView(map: PlaceMap, send: (String) -> Unit, modifier: Modifier) {
    BoxWithConstraints(modifier.fillMaxWidth().aspectRatio(map.width.toFloat() / map.height)) {
        val place = map.camera(minOf(maxWidth, maxHeight).value)
        val camera = rememberCameraPositionState { position = place }
        // The user moved the map, and the app wants another place.
        LaunchedEffect(place) { camera.position = place }
        GoogleMap(
            Modifier.fillMaxSize(),
            cameraPositionState = camera,
            contentDescription = map.label,
        ) {
            for (marker in map.markers) {
                key(marker.id) {
                    Marker(
                        state = rememberUpdatedMarkerState(marker.coordinate.latLng),
                        contentDescription = marker.title,
                        title = marker.title,
                        onClick = {
                            if (map.taps) send(marker.id)
                            // So that Google Maps still shows the title.
                            false
                        },
                    )
                }
            }
        }
    }
}

@Serializable
private class PlaceMap(
    val label: String,
    val center: Coordinate,
    val metres: Double,
    val markers: List<PlaceMarker>,
    val taps: Boolean,
    val width: Int,
    val height: Int,
) {
    /** Shows at least [metres] across the shorter side, which is [side] dp long. */
    fun camera(side: Float): CameraPosition {
        // At zoom 0, the whole Earth is 256 dp wide.
        val metresPerDp = 156_543.03392 * cos(Math.toRadians(center.latitude))
        val zoom = log2(metresPerDp * side / metres).toFloat().coerceIn(2f, 21f)
        return CameraPosition.fromLatLngZoom(center.latLng, zoom)
    }
}

@Serializable private class PlaceMarker(val id: String, val title: String, val coordinate: Coordinate)

@Serializable
private class Coordinate(val latitude: Double, val longitude: Double) {
    val latLng
        get() = LatLng(latitude, longitude)
}
