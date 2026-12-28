//! Says where the device is, with the platform's own location services, as a plugin of Everyrust.
//!
//! The platform asks the user the first time that the app asks for the location, so ask when the
//! user presses a button for it. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_location) says how to add it
//! to an app. In tests of your app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_location::{CurrentLocation, Location};
//!
//! enum Event {
//!     Located(Result<Location, PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> =
//!     CurrentLocation::new().request().then_send(Event::Located);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(CurrentLocation::new()));
//! ```
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

#[cfg(target_arch = "wasm32")]
mod web;

use std::{
    future::Future,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

/// Where the device is now: `CurrentLocation::new().request().then_send(Event::Located)`.
///
/// It has one answer. To know where the device is later, ask again.
///
/// The answer is
///
/// - [`PluginError::Denied`] if the user did not allow it, now or before, and
/// - [`PluginError::Unavailable`] if the device has no location services, or the user turned them
///   off for all apps. On Android, the plugin first asks the user to turn them on.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CurrentLocation {
    precise: bool,
}

impl CurrentLocation {
    /// As precise as the device can. If the user allowed only an approximate location, iOS and
    /// Android ask once more for a precise one. After a no, the answer is approximate, which
    /// [`Location::is_precise`] says.
    #[must_use]
    #[allow(clippy::new_without_default)] // One way to write it is enough.
    pub const fn new() -> Self {
        Self { precise: true }
    }

    /// Only roughly, within a few kilometres, such as for the weather. It is faster and needs less
    /// battery. On Android, the user is asked only for an approximate location.
    #[must_use]
    pub const fn approximate(mut self) -> Self {
        self.precise = false;
        self
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Location, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for CurrentLocation {
    const NAME: &'static str = "everyrust_location.current";
    type Output = Location;

    #[cfg(target_arch = "wasm32")]
    #[allow(clippy::future_not_send)] // A browser has one thread.
    fn run(self) -> impl Future<Output = Result<Location, PluginError>> {
        web::current(self)
    }
}

/// Where the device was, and when.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Location {
    latitude: f64,
    longitude: f64,
    accuracy: f64,
    /// In milliseconds since 1970.
    time: u64,
    precise: bool,
}

impl Location {
    /// For the tests of an app. In the app, a location comes from [`CurrentLocation`].
    #[must_use]
    pub fn new(latitude: f64, longitude: f64, accuracy: f64, time: SystemTime) -> Self {
        let time = time.duration_since(UNIX_EPOCH).unwrap_or_default();
        Self {
            latitude,
            longitude,
            accuracy,
            time: u64::try_from(time.as_millis()).unwrap_or(u64::MAX),
            precise: true,
        }
    }

    /// The same, for a test of what the app does with an approximate location.
    #[must_use]
    pub const fn approximate(mut self) -> Self {
        self.precise = false;
        self
    }

    /// In degrees, north of the equator, from -90 to 90.
    #[must_use]
    pub const fn latitude(&self) -> f64 {
        self.latitude
    }

    /// In degrees, east of Greenwich, from -180 to 180.
    #[must_use]
    pub const fn longitude(&self) -> f64 {
        self.longitude
    }

    /// How far off it can be, in metres. The device is within this distance, most of the time.
    #[must_use]
    pub const fn accuracy(&self) -> f64 {
        self.accuracy
    }

    /// When the device was there. It can be a little before the app asked.
    #[must_use]
    pub fn time(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(self.time)
    }

    /// `false` if it is only approximate, off by up to a few kilometres on purpose: because the
    /// app asked with [`CurrentLocation::approximate`], or because the user allowed only that. On
    /// iOS that is "Precise Location" turned off, and on Android "Approximate". The user can change
    /// it in the settings of the app. A browser does not let the user choose, so there it is what
    /// the app asked for, and the browser promises nothing: check [`Location::accuracy`].
    #[must_use]
    pub const fn is_precise(&self) -> bool {
        self.precise
    }

    /// The distance to another location, in metres, on the surface of the earth.
    #[must_use]
    pub fn meters_to(&self, other: &Self) -> f64 {
        // The mean radius of the earth.
        const RADIUS: f64 = 6_371_008.8;
        let (a, b) = (self.latitude.to_radians(), other.latitude.to_radians());
        let north = b - a;
        let east = (other.longitude - self.longitude).to_radians();
        let h =
            (a.cos() * b.cos()).mul_add((east / 2.0).sin().powi(2), (north / 2.0).sin().powi(2));
        2.0 * RADIUS * h.sqrt().min(1.0).asin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(latitude: f64, longitude: f64) -> Location {
        Location::new(
            latitude,
            longitude,
            5.0,
            UNIX_EPOCH + Duration::from_secs(1),
        )
    }

    #[test]
    fn swift_and_kotlin_read_and_write_these() {
        let current = serde_json::to_string(&CurrentLocation::new().approximate()).unwrap();
        assert_eq!(current, r#"{"precise":false}"#);
        let location: Location = serde_json::from_str(
            r#"{"latitude":27.4728,"longitude":89.639,"accuracy":12.5,"time":1798761600000,"precise":false}"#,
        )
        .unwrap();
        let time = UNIX_EPOCH + Duration::from_secs(1_798_761_600);
        assert_eq!(
            location,
            Location::new(27.4728, 89.639, 12.5, time).approximate()
        );
        assert_eq!(location.time(), time);
        assert!(!location.is_precise());
    }

    #[test]
    fn the_distance_is_on_the_surface_of_the_earth() {
        let thimphu = at(27.4728, 89.639);
        let paro = at(27.4305, 89.4133);
        let meters = thimphu.meters_to(&paro);
        assert!((22_500.0..23_500.0).contains(&meters), "{meters}");
        assert!(thimphu.meters_to(&thimphu).abs() < f64::EPSILON);
        // A quarter of the way around.
        let quarter = at(0.0, 0.0).meters_to(&at(0.0, 90.0));
        assert!((quarter - 10_007_557.0).abs() < 10.0, "{quarter}");
        // Across the line where the longitude goes from 180 to -180.
        let across = at(0.0, 179.9999).meters_to(&at(0.0, -179.9999));
        assert!(across < 30.0, "{across}");
    }
}
