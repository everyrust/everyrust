import EveryrustUI
import MapKit
import SwiftUI

/// The iOS part of the crate `everyrust_maps`: `EveryrustApp(plugins: [MapsPlugin()])`.
public struct MapsPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        registry.view("everyrust_maps.map") {
            (map: PlaceMap, send: @escaping @MainActor (String) -> Void) in
            PlaceMapView(map: map, send: send)
        }
    }
}

/// MapKit's own map, with its own markers. VoiceOver reads each marker, and the user can select
/// it.
private struct PlaceMapView: View {
    let map: PlaceMap
    let send: @MainActor (String) -> Void
    @State private var position: MapCameraPosition
    @State private var selected: String?

    init(map: PlaceMap, send: @escaping @MainActor (String) -> Void) {
        self.map = map
        self.send = send
        _position = State(initialValue: map.camera)
    }

    var body: some View {
        Map(position: $position, selection: $selected) {
            ForEach(map.markers, id: \.id) { marker in
                Marker(marker.title, coordinate: marker.coordinate.location)
                    .tag(marker.id)
            }
        }
        // The user moved the map, and the app wants another place.
        .onChange(of: map.place) { position = map.camera }
        // Only a change of the selection sends, as MapKit tells it. A tap on the marker that is
        // already selected sends nothing.
        .onChange(of: selected) { _, id in
            if map.taps, let id { send(id) }
        }
        .aspectRatio(CGFloat(map.width) / CGFloat(map.height), contentMode: .fit)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(map.label)
    }
}

private struct PlaceMap: Decodable {
    let label: String
    let center: Coordinate
    let metres: Double
    let markers: [PlaceMarker]
    let taps: Bool
    let width: Int
    let height: Int

    /// When this changes, the map goes there.
    var place: [Double] { [center.latitude, center.longitude, metres] }

    var camera: MapCameraPosition {
        .region(
            MKCoordinateRegion(
                center: center.location, latitudinalMeters: metres, longitudinalMeters: metres))
    }
}

private struct PlaceMarker: Decodable {
    let id: String
    let title: String
    let coordinate: Coordinate
}

private struct Coordinate: Decodable {
    let latitude: Double
    let longitude: Double

    var location: CLLocationCoordinate2D {
        CLLocationCoordinate2D(latitude: latitude, longitude: longitude)
    }
}
