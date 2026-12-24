use everyrust_ui::{SecureStorageError, SecureStorageOperation, UiEffect};
use {{crate}}::core::security::{self, SecurityError};

type Answer = Result<Option<Vec<u8>>, SecureStorageError>;

fn load(answer: Answer) -> Result<Option<String>, SecurityError> {
    let mut command = security::load("token", |token| token);
    let mut request = command
        .effects()
        .find_map(UiEffect::into_secure_storage)
        .unwrap();
    request.resolve(answer).unwrap();
    command.events().next().unwrap()
}

#[test]
fn a_saved_secret_can_be_loaded() {
    let mut command = security::save("token", &"abc", |result| result);
    let request = command.effects().find_map(UiEffect::into_secure_storage);
    let SecureStorageOperation::Set { key, value } = request.unwrap().operation else {
        panic!("the token is saved");
    };
    assert_eq!(key, "token");
    assert_eq!(load(Ok(Some(value))), Ok(Some("abc".to_owned())));
}

#[test]
fn says_why_there_is_no_secret() {
    assert_eq!(load(Ok(None)), Ok(None));
    let damaged = load(Ok(Some(b"abc".to_vec())));
    assert_eq!(damaged, Err(SecurityError::Unreadable));
    let browser = load(Err(SecureStorageError::Unavailable));
    assert_eq!(browser, Err(SecurityError::Unavailable));
}
