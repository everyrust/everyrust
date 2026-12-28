import CoreLocation
import EveryrustUI

/// The iOS part of the crate `everyrust_location`: `EveryrustApp(plugins: [LocationPlugin()])`.
///
/// It needs `NSLocationWhenInUseUsageDescription` in `Info.plist`. To ask again for a precise
/// location after the user allowed only an approximate one, it also needs
/// `NSLocationTemporaryUsageDescriptionDictionary` with the key `PreciseLocation`.
public struct LocationPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        registry.call("everyrust_location.current") { (wanted: CurrentLocation) in
            try await Locating(precise: wanted.precise).run()
        }
    }
}

/// Asks the user the first time, and then Core Location for one location.
@MainActor
private final class Locating: NSObject {
    private let manager = CLLocationManager()
    private let precise: Bool
    private var decided: CheckedContinuation<Void, Never>?
    private var found: CheckedContinuation<Location, any Error>?

    init(precise: Bool) {
        self.precise = precise
        super.init()
    }

    func run() async throws -> Location {
        // Without this text, iOS does not ask the user, and the app gets nothing.
        guard Bundle.main.object(forInfoDictionaryKey: "NSLocationWhenInUseUsageDescription") != nil
        else { throw NoReason() }
        // Off for all apps. It can be slow, so not on the main thread.
        let isOn = await Task.detached { CLLocationManager.locationServicesEnabled() }.value
        guard isOn else { throw PluginUnavailable() }
        manager.delegate = self
        // Reduced is approximate, also if the user allowed a precise location.
        manager.desiredAccuracy = precise ? kCLLocationAccuracyBest : kCLLocationAccuracyReduced
        if manager.authorizationStatus == .notDetermined {
            await withCheckedContinuation { decided in
                self.decided = decided
                manager.requestWhenInUseAuthorization()
            }
        }
        let status = manager.authorizationStatus
        guard status == .authorizedWhenInUse || status == .authorizedAlways else {
            throw PluginDenied()
        }
        if precise, manager.accuracyAuthorization == .reducedAccuracy, hasPurpose() {
            // iOS asks whether to allow a precise location once. A no is still the approximate one.
            await withCheckedContinuation { (asked: CheckedContinuation<Void, Never>) in
                manager.requestTemporaryFullAccuracyAuthorization(withPurposeKey: purposeKey) {
                    @Sendable _ in asked.resume()
                }
            }
        }
        return try await withCheckedThrowingContinuation { found in
            self.found = found
            manager.requestLocation()
        }
    }

    fileprivate func decide(_ status: CLAuthorizationStatus) {
        // iOS also says it once at the start, before the user answers.
        guard status != .notDetermined, let decided else { return }
        self.decided = nil
        decided.resume()
    }

    fileprivate func finish(_ result: Result<Location, any Error>) {
        guard let found else { return }
        self.found = nil
        found.resume(with: result.map { location in
            var location = location
            location.precise = location.precise && precise
            return location
        })
    }
}

// Core Location calls these on the thread that made the manager, which is the main thread.
extension Locating: CLLocationManagerDelegate {
    nonisolated func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        let status = manager.authorizationStatus
        MainActor.assumeIsolated { decide(status) }
    }

    nonisolated func locationManager(
        _ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]
    ) {
        // A negative accuracy means that the location is not valid.
        guard let last = locations.last(where: { $0.horizontalAccuracy >= 0 }) else { return }
        let location = Location(
            latitude: last.coordinate.latitude,
            longitude: last.coordinate.longitude,
            accuracy: last.horizontalAccuracy,
            time: UInt64(max(0, last.timestamp.timeIntervalSince1970 * 1000)),
            precise: manager.accuracyAuthorization == .fullAccuracy)
        MainActor.assumeIsolated { finish(.success(location)) }
    }

    nonisolated func locationManager(
        _ manager: CLLocationManager, didFailWithError error: any Error
    ) {
        let failure = problem(error)
        MainActor.assumeIsolated { finish(.failure(failure)) }
    }
}

/// The key in `NSLocationTemporaryUsageDescriptionDictionary` of `Info.plist`, for the text that the
/// question for a precise location shows.
private let purposeKey = "PreciseLocation"

/// Without the text, iOS does not ask.
private func hasPurpose() -> Bool {
    let texts = Bundle.main.object(
        forInfoDictionaryKey: "NSLocationTemporaryUsageDescriptionDictionary") as? [String: Any]
    return texts?[purposeKey] != nil
}

private func problem(_ error: any Error) -> any Error {
    switch (error as? CLError)?.code {
    case .denied?: PluginDenied()
    case .locationUnknown?: NotFound()
    default: error
    }
}

private struct NotFound: LocalizedError {
    var errorDescription: String? { "the location was not found" }
}

private struct NoReason: LocalizedError {
    var errorDescription: String? {
        "Info.plist needs NSLocationWhenInUseUsageDescription, which says what the location is for"
    }
}

// The same fields as in Rust.

private struct CurrentLocation: Decodable { let precise: Bool }

private struct Location: Encodable, Sendable {
    let latitude: Double
    let longitude: Double
    let accuracy: Double
    /// In milliseconds since 1970.
    let time: UInt64
    var precise: Bool
}
