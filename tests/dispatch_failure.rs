#![allow(clippy::expect_used)]

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use commuter::daemon::Daemon;
use commuter::model::{Request, Response};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UnixStream};
use uuid::Uuid;

async fn rpc(home: &std::path::Path, request: Request) -> Response {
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
async fn non_success_upstream_response_marks_partial_commit_failure() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    let home = temporary.path().join("home");
    let project = temporary.path().join("project");
    std::fs::create_dir(&project).expect("project");
    std::fs::write(project.join("result.txt"), "original").expect("seed");
    let daemon = Daemon::start(home.clone()).await.expect("daemon");
    let server = tokio::spawn(daemon.serve());
    let upstream = TcpListener::bind("127.0.0.1:0").await.expect("upstream");
    let address = upstream.local_addr().expect("address");
    let responder = tokio::spawn(async move {
        let (mut stream, _) = upstream.accept().await.expect("accept");
        let mut buffer = [0_u8; 4096];
        let _ = stream.read(&mut buffer).await.expect("read request");
        stream
            .write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await
            .expect("respond");
    });
    let transaction = data(
        rpc(
            &home,
            Request::Begin {
                name: "failure".into(),
                workspace: project.clone(),
                allow_hosts: vec!["127.0.0.1".into()],
                allow_private: true,
            },
        )
        .await,
    );
    let id: Uuid = serde_json::from_value(transaction["id"].clone()).expect("id");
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
    data(
        rpc(
            &home,
            Request::Verify {
                id,
                args: vec!["sh".into(), "-c".into(), "grep -q changed result.txt".into()],
            },
        )
        .await,
    );
    let state: Value = serde_json::from_slice(&std::fs::read(home.join("state.json")).expect("state")).expect("JSON");
    let token = state["transactions"][id.to_string()]["proxy_token"].as_str().expect("token");
    let broker = std::fs::read_to_string(home.join("broker.addr")).expect("broker");
    let mut proxy = TcpStream::connect(broker).await.expect("proxy");
    let auth = BASE64.encode(format!("{token}:"));
    proxy
        .write_all(
            format!(
                "POST http://{address}/fail HTTP/1.1\r\nHost: {address}\r\nProxy-Authorization: Basic {auth}\r\nContent-Length: 0\r\n\r\n"
            )
            .as_bytes(),
        )
        .await
        .expect("stage");
    let mut staged = Vec::new();
    proxy.read_to_end(&mut staged).await.expect("staged response");
    assert!(String::from_utf8_lossy(&staged).starts_with("HTTP/1.1 202"));
    let commit = rpc(&home, Request::Commit { id }).await;
    assert!(!commit.ok);
    assert!(commit.error.unwrap_or_default().contains("500"));
    responder.await.expect("upstream task");
    let status = data(rpc(&home, Request::Status { id }).await);
    assert_eq!(status["state"], "commit_failed");
    assert_eq!(status["workspace_committed"], true);
    assert_eq!(status["staged_effects"][0]["status"], "failed");
    assert_eq!(std::fs::read_to_string(project.join("result.txt")).expect("published"), "changed");
    server.abort();
}
