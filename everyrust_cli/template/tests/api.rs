use everyrust_core::{Command, Request};
use everyrust_ui::{
    UiEffect,
    http::protocol::{HttpRequest, HttpResponse, HttpResult},
};
use {{crate}}::core::{
    api::{ApiClient, ApiError},
    constants::API_URL,
};

type Numbers = Result<Vec<u32>, ApiError>;

fn request<Event>(command: &mut Command<UiEffect, Event>) -> Request<HttpRequest>
where
    Event: Send + 'static,
{
    command.effects().find_map(UiEffect::into_http).unwrap()
}

/// What a feature receives when the server answers with `response`.
fn answer(response: HttpResponse) -> Numbers {
    let mut command = ApiClient::default().get("/numbers", |result| result);
    let mut request = request(&mut command);
    assert_eq!(request.operation.url, format!("{API_URL}/numbers"));
    request.resolve(HttpResult::Ok(response)).unwrap();
    command.events().next().unwrap()
}

#[test]
fn gives_the_body() {
    let response = HttpResponse::ok().body("[1,2]").build();
    assert_eq!(answer(response), Ok(vec![1, 2]));
}

#[test]
fn says_what_went_wrong() {
    let text = HttpResponse::ok().body("no").build();
    assert_eq!(answer(text), Err(ApiError::Unexpected));

    let status = |status| answer(HttpResponse::status(status).build());
    assert_eq!(status(401), Err(ApiError::SignedOut));
    assert_eq!(status(500), Err(ApiError::Refused(500)));
}

#[test]
fn sends_json_and_the_token() {
    let client = ApiClient::with_token("secret");
    let mut post = client.post("/numbers", &[3], |result: Numbers| result);
    let mut put = client.put("/numbers", &[3], |result: Numbers| result);

    for (command, method) in [(&mut post, "POST"), (&mut put, "PUT")] {
        let sent = request(command).operation;
        assert_eq!((sent.method.as_str(), sent.body), (method, b"[3]".to_vec()));
        let token = sent.headers.iter().find(|h| h.name == "authorization");
        assert_eq!(token.unwrap().value, "Bearer secret");
    }
}

#[test]
fn delete_needs_no_answer() {
    let mut command = ApiClient::default().delete("/numbers/1", |result| result);
    let mut request = request(&mut command);
    assert_eq!(request.operation.method, "DELETE");
    let empty = HttpResponse::status(204).build();
    request.resolve(HttpResult::Ok(empty)).unwrap();
    assert_eq!(command.events().next(), Some(Ok(())));
}
