use everyrust_ui::{
    UiEffect,
    storage::{KeyValueError, KeyValueResponse, KeyValueResult, Value},
};
use {{crate}}::core::storage::{self, StorageError};

fn load(answer: KeyValueResult) -> Result<Option<u32>, StorageError> {
    let mut command = storage::load("number", |number| number);
    let mut request = command.effects().find_map(UiEffect::into_storage).unwrap();
    request.resolve(answer).unwrap();
    command.events().next().unwrap()
}

fn found(value: Value) -> KeyValueResult {
    let response = KeyValueResponse::Get { value };
    KeyValueResult::Ok { response }
}

#[test]
fn nothing_is_different_from_something_that_can_not_be_read() {
    assert_eq!(load(found(Value::Bytes(b"41".to_vec()))), Ok(Some(41)));
    assert_eq!(load(found(Value::None)), Ok(None));
    let damaged = found(Value::Bytes(b"many".to_vec()));
    assert_eq!(load(damaged), Err(StorageError::Unreadable));
    let error = KeyValueError::Timeout;
    let failed = load(KeyValueResult::Err { error });
    assert_eq!(failed, Err(StorageError::Failed));
}
