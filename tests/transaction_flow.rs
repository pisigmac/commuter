#![allow(clippy::expect_used)]

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use commuter::daemon::Daemon;
use commuter::model::{Request, Response};
use serde_json::Value;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UnixStream};
use uuid::Uuid;

async fn rpc(home: &Path, request: Request) -> Response {
    let socket = home.join("commuterd.sock");
    let mut attempts = 0;
    let mut stream = loop {
        match UnixStream::connect(&socket).await {
            Ok(stream) => break stream,
            Err(_) if attempts < 50 => {
                attempts += 1;
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            Err(error) => panic!("connect daemon: {error}"),
        }
    };
    let mut bytes = serde_json::to_vec(&request).expect("encode request");
    bytes.push(b'\n');
    stream.write_all(&bytes).await.expect("write request");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.expect("read response");
    serde_json::from_slice(&response).expect("decode response")
}
fn data(response: Response) -> Value {
    assert!(response.ok, "{}", response.error.unwrap_or_default());
    response.data.expect("response data")
}

#[tokio::test]
async fn transaction_publishes_only_after_verification() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    let home = temporary.path().join("home");
    let project = temporary.path().join("project");
    std::fs::create_dir(&project).expect("project directory");
    std::fs::write(project.join("result.txt"), "original").expect("seed file");
    let daemon = Daemon::start(home.clone()).await.expect("start daemon");
    let server = tokio::spawn(daemon.serve());
    let upstream = TcpListener::bind("127.0.0.1:0").await.expect("upstream listener");
    let upstream_address = upstream.local_addr().expect("upstream address");
    let captured = tokio::spawn(async move {
        let (mut stream, _) = upstream.accept().await.expect("accepted dispatch");
        let mut bytes = [0_u8; 8192];
        let count = stream.read(&mut bytes).await.expect("read dispatched request");
        let request = String::from_utf8_lossy(&bytes[..count]).to_string();
        stream
            .write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await
            .expect("upstream response");
        request
    });
    let transaction = data(
        rpc(
            &home,
            Request::Begin {
                name: "flow".into(),
                workspace: project.clone(),
                allow_hosts: vec!["127.0.0.1".into()],
                allow_private: true,
            },
        )
        .await,
    );
    let id: Uuid = serde_json::from_value(transaction["id"].clone()).expect("transaction id");
    assert_eq!(transaction["proxy_token"], "");
    data(
        rpc(
            &home,
            Request::Run {
                id,
                args: vec!["sh".into(), "-c".into(), "printf changed > result.txt".into()],
            },
        )
        .await,
    );
    assert_eq!(
        std::fs::read_to_string(project.join("result.txt")).expect("source remains unchanged"),
        "original"
    );
    let early_commit = rpc(&home, Request::Commit { id }).await;
    assert!(!early_commit.ok);
    assert!(early_commit.error.unwrap_or_default().contains("verification"));
    data(
        rpc(
            &home,
            Request::Verify {
                id,
                args: vec!["sh".into(), "-c".into(), "grep -qx changed result.txt".into()],
            },
        )
        .await,
    );
    let state: Value = serde_json::from_slice(&std::fs::read(home.join("state.json")).expect("state file")).expect("state JSON");
    let token = state["transactions"][id.to_string()]["proxy_token"]
        .as_str()
        .expect("proxy token")
        .to_string();
    let broker: String = std::fs::read_to_string(home.join("broker.addr")).expect("broker address");
    let mut proxy = TcpStream::connect(broker).await.expect("broker connection");
    let auth = BASE64.encode(format!("{token}:"));
    let request = format!(
        "POST http://{upstream_address}/hooks/agent HTTP/1.1\r\nHost: {upstream_address}\r\nProxy-Authorization: Basic {auth}\r\nContent-Length: 4\r\nConnection: close\r\n\r\ntest"
    );
    proxy.write_all(request.as_bytes()).await.expect("stage request");
    let mut staged = Vec::new();
    proxy.read_to_end(&mut staged).await.expect("staged response");
    let staged = String::from_utf8_lossy(&staged);
    assert!(staged.starts_with("HTTP/1.1 202"), "{staged}");
    data(rpc(&home, Request::Commit { id }).await);
    assert_eq!(
        std::fs::read_to_string(project.join("result.txt")).expect("published file"),
        "changed"
    );
    let dispatched = captured.await.expect("captured request");
    assert!(dispatched.starts_with("POST /hooks/agent HTTP/1.1"), "{dispatched}");
    assert!(dispatched.to_ascii_lowercase().contains("idempotency-key:"), "{dispatched}");
    assert!(dispatched.ends_with("test"), "{dispatched}");
    let status = data(rpc(&home, Request::Status { id }).await);
    assert_eq!(status["state"], "committed");
    assert_eq!(status["staged_effects"][0]["status"], "committed");
    assert_eq!(status["staged_effects"][0]["response_status"], 204);
    assert_eq!(status["proxy_token"], "");
    commuter::audit::AuditLog::open(home.join("audit.jsonl")).expect("valid audit chain");
    server.abort();
}

#[tokio::test]
async fn abort_discards_private_changes() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    let home = temporary.path().join("home");
    let project = temporary.path().join("project");
    std::fs::create_dir(&project).expect("project directory");
    std::fs::write(project.join("result.txt"), "original").expect("seed file");
    let daemon = Daemon::start(home.clone()).await.expect("start daemon");
    let server = tokio::spawn(daemon.serve());
    let transaction = data(
        rpc(
            &home,
            Request::Begin {
                name: "abort".into(),
                workspace: project.clone(),
                allow_hosts: vec![],
                allow_private: false,
            },
        )
        .await,
    );
    let id: Uuid = serde_json::from_value(transaction["id"].clone()).expect("transaction id");
    data(
        rpc(
            &home,
            Request::Run {
                id,
                args: vec!["sh".into(), "-c".into(), "printf discarded > result.txt".into()],
            },
        )
        .await,
    );
    data(
        rpc(
            &home,
            Request::Verify {
                id,
                args: vec!["sh".into(), "-c".into(), "grep -q discarded result.txt".into()],
            },
        )
        .await,
    );
    let state: Value = serde_json::from_slice(&std::fs::read(home.join("state.json")).expect("state file")).expect("state JSON");
    let workspace = state["transactions"][id.to_string()]["workspace"].as_str().expect("workspace path");
    std::fs::write(std::path::Path::new(workspace).join("result.txt"), "changed-after-verification").expect("modify after verification");
    let stale_commit = rpc(&home, Request::Commit { id }).await;
    assert!(!stale_commit.ok);
    assert!(stale_commit.error.unwrap_or_default().contains("changed after verification"));
    data(rpc(&home, Request::Abort { id }).await);
    assert_eq!(
        std::fs::read_to_string(project.join("result.txt")).expect("original file"),
        "original"
    );
    let status = data(rpc(&home, Request::Status { id }).await);
    assert_eq!(status["state"], "aborted");
    server.abort();
}
