use crate::error::{CommuterError, Result};
use crate::model::{EffectStatus, StagedEffect, Transaction};
use crate::store::Store;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use time::OffsetDateTime;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use uuid::Uuid;

const MAX_HEADERS: usize = 32 * 1024;
const MAX_BODY: usize = 8 * 1024 * 1024;
const MAX_RESPONSE: usize = 16 * 1024 * 1024;
const IO_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

#[derive(Debug)]
pub struct Broker {
    pub address: SocketAddr,
}

impl Broker {
    pub async fn start(store: Arc<Mutex<Store>>) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let store = store.clone();
                        tokio::spawn(async move {
                            match tokio::time::timeout(IO_TIMEOUT, handle_connection(stream, store)).await {
                                Ok(Ok(())) => {}
                                Ok(Err(error)) => tracing::warn!(%error, "broker connection rejected"),
                                Err(_) => tracing::warn!("broker connection timed out"),
                            }
                        });
                    }
                    Err(error) => tracing::error!(%error, "broker accept failed"),
                }
            }
        });
        Ok(Self { address })
    }
}

#[derive(Debug)]
struct HttpRequest {
    method: String,
    target: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

async fn handle_connection(mut stream: TcpStream, store: Arc<Mutex<Store>>) -> Result<()> {
    let request = match read_request(&mut stream).await {
        Ok(request) => request,
        Err(error) => {
            write_json(&mut stream, 400, &format!("{{\"error\":\"{}\"}}", json_escape(&error.to_string()))).await?;
            return Ok(());
        }
    };
    if request.method.eq_ignore_ascii_case("CONNECT") {
        write_json(
            &mut stream,
            405,
            "{\"error\":\"HTTPS CONNECT is disabled; TLS interception is not implemented\"}",
        )
        .await?;
        return Ok(());
    }
    let token = match proxy_token(&request.headers) {
        Some(token) => token,
        None => {
            write_json(&mut stream, 407, "{\"error\":\"transaction proxy credentials required\"}").await?;
            return Ok(());
        }
    };
    let transaction = {
        let store = store.lock().await;
        store.list().into_iter().find(|tx| tx.proxy_token == token)
    };
    let Some(transaction) = transaction else {
        write_json(&mut stream, 403, "{\"error\":\"unknown transaction token\"}").await?;
        return Ok(());
    };
    if matches!(
        transaction.state,
        crate::model::TransactionState::Committed | crate::model::TransactionState::Aborted
    ) {
        write_json(&mut stream, 409, "{\"error\":\"transaction is closed\"}").await?;
        return Ok(());
    }
    let uri = match parse_http_uri(&request.target) {
        Ok(uri) => uri,
        Err(error) => {
            write_json(&mut stream, 400, &format!("{{\"error\":\"{}\"}}", json_escape(&error.to_string()))).await?;
            return Ok(());
        }
    };
    let addresses = match authorize_target(&transaction, &uri).await {
        Ok(addresses) => addresses,
        Err(error) => {
            write_json(&mut stream, 403, &format!("{{\"error\":\"{}\"}}", json_escape(&error.to_string()))).await?;
            return Ok(());
        }
    };
    if is_mutation(&request.method) {
        let id = Uuid::new_v4();
        let mut headers = request.headers.clone();
        strip_hop_headers(&mut headers);
        headers.insert("idempotency-key".into(), format!("commuter-{}-{id}", transaction.id));
        let effect = StagedEffect {
            id,
            method: request.method,
            uri: request.target,
            headers,
            body_base64: BASE64.encode(&request.body),
            created_at: OffsetDateTime::now_utc(),
            status: EffectStatus::Staged,
            response_status: None,
            error: None,
        };
        {
            let mut store = store.lock().await;
            {
                let tx = store.get_mut(transaction.id)?;
                tx.staged_effects.push(effect.clone());
                tx.updated_at = OffsetDateTime::now_utc();
            }
            store.save()?;
            store.event(
                Some(transaction.id),
                "effect_staged",
                serde_json::json!({"effect_id": id, "method": effect.method}),
            )?;
        }
        write_json(&mut stream, 202, &format!("{{\"staged_effect_id\":\"{id}\",\"committed\":false}}")).await?;
    } else if matches!(request.method.as_str(), "GET" | "HEAD" | "OPTIONS") {
        match forward_read(&request, &uri, &addresses).await {
            Ok(response) => stream.write_all(&response).await?,
            Err(error) => write_json(&mut stream, 502, &format!("{{\"error\":\"{}\"}}", json_escape(&error.to_string()))).await?,
        }
    } else {
        write_json(
            &mut stream,
            405,
            "{\"error\":\"method is neither an approved read nor a stageable mutation\"}",
        )
        .await?;
    }
    Ok(())
}

pub async fn dispatch_effect(transaction: &Transaction, effect: &StagedEffect) -> Result<u16> {
    let uri = parse_http_uri(&effect.uri)?;
    let addresses = authorize_target(transaction, &uri).await?;
    let request = HttpRequest {
        method: effect.method.clone(),
        target: effect.uri.clone(),
        headers: effect.headers.clone(),
        body: BASE64
            .decode(&effect.body_base64)
            .map_err(|e| CommuterError::InvalidRequest(e.to_string()))?,
    };
    let status = forward_read(&request, &uri, &addresses)
        .await
        .and_then(|response| parse_response_status(&response))?;
    if (200..300).contains(&status) {
        Ok(status)
    } else {
        Err(CommuterError::InvalidState(format!(
            "upstream returned non-success status {status}"
        )))
    }
}

async fn forward_read(request: &HttpRequest, uri: &http::Uri, addresses: &[SocketAddr]) -> Result<Vec<u8>> {
    let host = uri.host().ok_or_else(|| CommuterError::InvalidRequest("missing host".into()))?;
    let mut upstream = TcpStream::connect(addresses).await?;
    let path = uri.path_and_query().map(|v| v.as_str()).unwrap_or("/");
    let mut wire = format!("{} {} HTTP/1.1\r\n", request.method, path);
    for (name, value) in &request.headers {
        if matches!(
            name.as_str(),
            "host" | "content-length" | "connection" | "proxy-authorization" | "proxy-connection"
        ) {
            continue;
        }
        wire.push_str(&format!("{name}: {value}\r\n"));
    }
    wire.push_str(&format!(
        "Host: {host}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        request.body.len()
    ));
    upstream.write_all(wire.as_bytes()).await?;
    upstream.write_all(&request.body).await?;
    let mut response = Vec::new();
    upstream.take((MAX_RESPONSE + 1) as u64).read_to_end(&mut response).await?;
    if response.len() > MAX_RESPONSE {
        return Err(CommuterError::InvalidRequest("upstream response too large".into()));
    }
    Ok(response)
}

async fn read_request(stream: &mut TcpStream) -> Result<HttpRequest> {
    let mut buffer = vec![0_u8; MAX_HEADERS];
    let mut used = 0;
    let header_end;
    loop {
        if used == buffer.len() {
            return Err(CommuterError::InvalidRequest("headers too large".into()));
        }
        let count = stream.read(&mut buffer[used..]).await?;
        if count == 0 {
            return Err(CommuterError::InvalidRequest("incomplete request".into()));
        }
        used += count;
        if let Some(position) = find_bytes(&buffer[..used], b"\r\n\r\n") {
            header_end = position + 4;
            break;
        }
    }
    let head = std::str::from_utf8(&buffer[..header_end]).map_err(|_| CommuterError::InvalidRequest("headers are not UTF-8".into()))?;
    let mut lines = head.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| CommuterError::InvalidRequest("missing request line".into()))?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_ascii_uppercase();
    let target = parts.next().unwrap_or_default().to_string();
    let version = parts.next().unwrap_or_default();
    if parts.next().is_some() || version != "HTTP/1.1" || method.is_empty() || target.is_empty() {
        return Err(CommuterError::InvalidRequest(
            "only well-formed HTTP/1.1 proxy requests are supported".into(),
        ));
    }
    let mut headers = BTreeMap::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| CommuterError::InvalidRequest("malformed header".into()))?;
        let name = name.trim().to_ascii_lowercase();
        if name.is_empty() || value.contains(['\r', '\n']) {
            return Err(CommuterError::InvalidRequest("invalid header".into()));
        }
        headers.insert(name, value.trim().to_string());
    }
    if headers.contains_key("transfer-encoding") {
        return Err(CommuterError::InvalidRequest("chunked request bodies are not supported".into()));
    }
    let length = headers
        .get("content-length")
        .map(|v| v.parse::<usize>())
        .transpose()
        .map_err(|_| CommuterError::InvalidRequest("invalid content length".into()))?
        .unwrap_or(0);
    if length > MAX_BODY {
        return Err(CommuterError::InvalidRequest("request body too large".into()));
    }
    let mut body = vec![0_u8; length];
    let buffered = used - header_end;
    let copied = buffered.min(length);
    body[..copied].copy_from_slice(&buffer[header_end..header_end + copied]);
    stream.read_exact(&mut body[copied..]).await?;
    Ok(HttpRequest {
        method,
        target,
        headers,
        body,
    })
}

fn parse_http_uri(value: &str) -> Result<http::Uri> {
    let uri: http::Uri = value
        .parse()
        .map_err(|_| CommuterError::InvalidRequest("absolute HTTP URI required".into()))?;
    if uri.scheme_str() != Some("http") || uri.host().is_none() {
        return Err(CommuterError::PolicyDenied("only absolute http:// URIs are accepted".into()));
    }
    Ok(uri)
}

async fn authorize_target(transaction: &Transaction, uri: &http::Uri) -> Result<Vec<SocketAddr>> {
    let host = uri
        .host()
        .ok_or_else(|| CommuterError::InvalidRequest("missing host".into()))?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if !transaction.allow_hosts.iter().any(|allowed| allowed.eq_ignore_ascii_case(&host)) {
        return Err(CommuterError::PolicyDenied(format!("host {host} is not allowlisted")));
    }
    let port = uri.port_u16().unwrap_or(80);
    let addresses: Vec<_> = tokio::net::lookup_host((host.as_str(), port)).await?.collect();
    if addresses.is_empty() {
        return Err(CommuterError::PolicyDenied(format!("host {host} did not resolve")));
    }
    for address in &addresses {
        if !transaction.allow_private && is_non_public(address.ip()) {
            return Err(CommuterError::PolicyDenied(format!("host {host} resolves to a non-public address")));
        }
    }
    Ok(addresses)
}

fn proxy_token(headers: &BTreeMap<String, String>) -> Option<String> {
    let value = headers.get("proxy-authorization")?;
    let encoded = value.strip_prefix("Basic ").or_else(|| value.strip_prefix("basic "))?;
    let decoded = BASE64.decode(encoded).ok()?;
    let decoded = String::from_utf8(decoded).ok()?;
    let (token, password) = decoded.split_once(':').unwrap_or((decoded.as_str(), ""));
    if token.is_empty() || !password.is_empty() {
        None
    } else {
        Some(token.into())
    }
}

fn strip_hop_headers(headers: &mut BTreeMap<String, String>) {
    for name in [
        "proxy-authorization",
        "proxy-connection",
        "connection",
        "keep-alive",
        "transfer-encoding",
        "upgrade",
    ] {
        headers.remove(name);
    }
}
fn is_mutation(method: &str) -> bool {
    matches!(method, "POST" | "PUT" | "PATCH" | "DELETE")
}
fn is_non_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let o = ip.octets();
            o[0] == 0
                || o[0] == 10
                || o[0] == 127
                || o[0] >= 224
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 169 && o[1] == 254)
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 192 && o[1] == 0 && o[2] == 2)
                || (o[0] == 192 && o[1] == 168)
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
                || (o[0] == 198 && o[1] == 51 && o[2] == 100)
                || (o[0] == 203 && o[1] == 0 && o[2] == 113)
        }
        IpAddr::V6(ip) => (ip.segments()[0] & 0xe000) != 0x2000,
    }
}
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}
fn parse_response_status(response: &[u8]) -> Result<u16> {
    let end = find_bytes(response, b"\r\n").unwrap_or(response.len());
    let line = std::str::from_utf8(&response[..end]).map_err(|_| CommuterError::InvalidRequest("invalid upstream status".into()))?;
    line.split_whitespace()
        .nth(1)
        .ok_or_else(|| CommuterError::InvalidRequest("missing upstream status".into()))?
        .parse()
        .map_err(|_| CommuterError::InvalidRequest("invalid upstream status code".into()))
}
async fn write_json(stream: &mut TcpStream, status: u16, body: &str) -> Result<()> {
    let reason = match status {
        202 => "Accepted",
        400 => "Bad Request",
        403 => "Forbidden",
        405 => "Method Not Allowed",
        407 => "Proxy Authentication Required",
        409 => "Conflict",
        502 => "Bad Gateway",
        _ => "Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    Ok(())
}
fn json_escape(value: &str) -> String {
    serde_json::to_string(value)
        .map(|s| s.trim_matches('"').to_string())
        .unwrap_or_else(|_| "request failed".into())
}
