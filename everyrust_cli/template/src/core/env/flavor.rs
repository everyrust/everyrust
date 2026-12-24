/// Which build of the app this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    /// While you develop.
    Debug,
    /// Like production, to test and to measure.
    Profile,
    /// For users.
    Production,
}

impl Flavor {
    /// From the variable `APP_ENV`, which Xcode, Gradle and the build for the web set. Without
    /// it, such as in `cargo test`, it is `Debug`.
    pub const CURRENT: Self = match option_env!("APP_ENV") {
        None => Self::Debug,
        Some(name) => match name.as_bytes() {
            b"debug" => Self::Debug,
            b"profile" => Self::Profile,
            b"production" => Self::Production,
            _ => panic!("APP_ENV has to be debug, profile or production"),
        },
    };
}
