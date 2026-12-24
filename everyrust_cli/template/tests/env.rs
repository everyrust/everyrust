use {{crate}}::core::env::{Env, Flavor, env};

#[test]
fn every_file_is_valid() {
    for json in [
        include_str!("../env/debug.json"),
        include_str!("../env/profile.json"),
        include_str!("../env/production.json"),
    ] {
        let env = Env::read(json).unwrap();
        assert!(env.api_url.starts_with("https://"), "{env:?}");
        assert!(!env.api_url.ends_with('/'), "{env:?}");
    }
    assert!(Env::read(r#"{ "api_url": "https://example.com" }"#).is_err());
}

#[test]
fn a_build_has_the_values_of_its_own_file() {
    let json = match Flavor::CURRENT {
        Flavor::Debug => include_str!("../env/debug.json"),
        Flavor::Profile => include_str!("../env/profile.json"),
        Flavor::Production => include_str!("../env/production.json"),
    };
    assert_eq!(env().api_url, Env::read(json).unwrap().api_url);
}
