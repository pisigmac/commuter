#![allow(clippy::expect_used)]

use commuter::audit::AuditLog;
use commuter::daemon::Daemon;
use commuter::store::Store;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[test]
fn audit_tampering_is_detected() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    let path = temporary.path().join("audit.jsonl");
    let mut audit = AuditLog::open(&path).expect("open audit");
    audit
        .append(None, "test", serde_json::json!({"approved":true}))
        .expect("append event");
    let original = std::fs::read_to_string(&path).expect("read audit");
    std::fs::write(&path, original.replace("true", "false")).expect("tamper audit");
    assert!(AuditLog::open(&path).is_err());
}
#[test]
fn second_daemon_cannot_open_same_state() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    let first = Store::open(temporary.path()).expect("first store");
    assert!(Store::open(temporary.path()).is_err());
    drop(first);
    Store::open(temporary.path()).expect("reopened store");
}
#[test]
fn relative_workspaces_are_rejected() {
    assert!(commuter::workspace::create_transaction_workspace(std::path::Path::new("relative"), uuid::Uuid::new_v4()).is_err());
}
#[tokio::test]
async fn broker_rejects_missing_and_invalid_credentials_and_connect() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    let home = temporary.path().join("home");
    let daemon = Daemon::start(home.clone()).await.expect("daemon");
    let server = tokio::spawn(daemon.serve());
    let address = std::fs::read_to_string(home.join("broker.addr")).expect("broker address");
    for (request, expected) in [
        ("GET http://example.com/ HTTP/1.1\r\nHost: example.com\r\n\r\n", "HTTP/1.1 407"),
        (
            "GET http://example.com/ HTTP/1.1\r\nHost: example.com\r\nProxy-Authorization: Basic d3Jvbmc6\r\n\r\n",
            "HTTP/1.1 403",
        ),
        ("CONNECT example.com:443 HTTP/1.1\r\nHost: example.com\r\n\r\n", "HTTP/1.1 405"),
    ] {
        let mut stream = TcpStream::connect(&address).await.expect("connect broker");
        stream.write_all(request.as_bytes()).await.expect("send request");
        let mut response = Vec::new();
        stream.read_to_end(&mut response).await.expect("read response");
        assert!(String::from_utf8_lossy(&response).starts_with(expected));
    }
    server.abort();
}
