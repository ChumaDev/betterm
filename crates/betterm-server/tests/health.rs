#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use betterm_server::router;
use tower::ServiceExt;

async fn get(path: &str) -> Response {
    let request = Request::builder()
        .uri(path)
        .body(Body::empty())
        .expect("valid request");
    router()
        .oneshot(request)
        .await
        .expect("router is infallible")
}

#[tokio::test]
async fn v1_health_returns_status_ok_and_nothing_else() {
    let response = get("/v1/health").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE),
        Some(&"application/json".parse().expect("valid header value"))
    );
    let body = axum::body::to_bytes(response.into_body(), 1024)
        .await
        .expect("body is readable");
    assert_eq!(&body[..], br#"{"status":"ok"}"#);
}

#[tokio::test]
async fn unserved_paths_are_not_found() {
    let response = get("/v1/not-a-route").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
