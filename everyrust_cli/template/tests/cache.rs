use everyrust_core::Command;
use everyrust_ui::{
    Now, UiEffect,
    storage::{KeyValueOperation, KeyValueResponse, KeyValueResult, Value},
};
use {{crate}}::core::cache;

fn at(date: &str, time: &str) -> Now {
    Now {
        date: date.parse().unwrap(),
        time: time.parse().unwrap(),
    }
}

/// What is in the storage after the numbers were saved at 23:55.
fn saved() -> Vec<u8> {
    let mut command: Command<UiEffect, _> = cache::save("numbers", &[1, 2], |result| result);
    let mut clock = command.effects().find_map(UiEffect::into_clock).unwrap();
    clock.resolve(at("2026-12-31", "23:55")).unwrap();
    let request = command.effects().find_map(UiEffect::into_storage).unwrap();
    let KeyValueOperation::Set { key, value } = request.operation else {
        panic!("the numbers are saved");
    };
    assert_eq!(key, "cache/numbers");
    value
}

/// What a feature receives if it asks for numbers of the last 10 minutes.
fn load(bytes: Vec<u8>, now: Now) -> Option<Vec<u32>> {
    let mut command = cache::load("numbers", 10, |numbers| numbers);
    let mut storage = command.effects().find_map(UiEffect::into_storage).unwrap();
    let value = Value::Bytes(bytes);
    let response = KeyValueResponse::Get { value };
    storage.resolve(KeyValueResult::Ok { response }).unwrap();
    let mut clock = command.effects().find_map(UiEffect::into_clock).unwrap();
    clock.resolve(now).unwrap();
    command.events().next().unwrap()
}

#[test]
fn gives_only_what_is_new_enough() {
    let numbers = Some(vec![1, 2]);
    assert_eq!(load(saved(), at("2026-12-31", "23:55")), numbers);
    assert_eq!(load(saved(), at("2027-01-01", "00:05")), numbers);
    assert_eq!(load(saved(), at("2027-01-01", "00:06")), None);
    // The clock was set back.
    assert_eq!(load(saved(), at("2026-12-31", "23:00")), None);
}

#[test]
fn ignores_what_it_can_not_read() {
    let now = at("2026-12-31", "23:55");
    assert_eq!(load(b"something else".to_vec(), now), None);
}
