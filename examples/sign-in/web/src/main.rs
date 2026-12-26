//! Builds the app for browsers and serves it. With the argument `build` it only builds.

fn main() -> anyhow::Result<()> {
    everyrust_web::run(env!("CARGO_MANIFEST_DIR"), "sign_in_example")
}
