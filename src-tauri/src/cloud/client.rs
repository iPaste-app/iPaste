use super::protocol;
use reqwest::{
    blocking::{self, RequestBuilder, Response},
    redirect, Method, StatusCode, Url,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;
use std::{
    io::{self, Read},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

const HEALTH_LIMIT: u64 = 64 * 1024;
const SYNC_LIMIT: u64 = 16 * 1024 * 1024;
const INVALID_ADDRESS: &str = "INVALID_ADDRESS";
const INVALID_RESPONSE: &str = "INVALID_RESPONSE";

pub(super) fn normalize(address: &str) -> Result<String, String> {
    let address = address.trim();
    // URL parsing alone silently repairs missing slashes and removes empty userinfo.
    let (scheme, rest) = address.split_once("://").ok_or(INVALID_ADDRESS)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty()
        || authority.contains('@')
        || address.contains('\\')
        || address.chars().any(char::is_control)
    {
        return Err(INVALID_ADDRESS.into());
    }
    let url = Url::parse(address).map_err(|_| INVALID_ADDRESS)?;
    let host = url.host_str().ok_or(INVALID_ADDRESS)?;
    if !scheme.eq_ignore_ascii_case(url.scheme())
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(INVALID_ADDRESS.into());
    }
    match url.scheme() {
        "https" => {}
        "http" => {
            // The URL parser maps e.g. 127.1 and integer IPv4 addresses to 127.0.0.1.
            let literal = authority
                .rsplit_once(':')
                .filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit()))
                .map_or(authority, |(name, _)| name);
            if !matches!(host, "localhost" | "127.0.0.1" | "[::1]")
                || !literal.eq_ignore_ascii_case(host)
            {
                return Err("INSECURE_ADDRESS".into());
            }
        }
        _ => return Err(INVALID_ADDRESS.into()),
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

pub(super) struct Client {
    http: blocking::Client,
    address: String,
    key: String,
}

impl Client {
    pub(super) fn new(address: &str, key: &str) -> Result<Self, String> {
        let address = normalize(address)?;
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("INVALID_KEY".into());
        }
        // A plaintext loopback request must not go through a proxy or external DNS.
        let http = blocking::Client::builder()
            .no_proxy()
            .resolve_to_addrs(
                "localhost",
                &[
                    SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
                    SocketAddr::from((Ipv6Addr::LOCALHOST, 0)),
                ],
            )
            .redirect(redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(transport_error)?;
        Ok(Self {
            http,
            address,
            key: key.to_owned(),
        })
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        // Joining an absolute path with Url::join would discard the configured prefix.
        self.http
            .request(method, format!("{}{path}", self.address))
            .bearer_auth(&self.key)
    }

    pub(super) fn discover(&self) -> Result<String, String> {
        self.discover_with(RequestBuilder::send)
    }

    fn discover_with(
        &self,
        send: impl FnOnce(RequestBuilder) -> reqwest::Result<Response>,
    ) -> Result<String, String> {
        let request = self
            .request(Method::GET, "/api/v1/health")
            .timeout(Duration::from_secs(8));
        let health: Value = decode(send(request).map_err(transport_error)?, HEALTH_LIMIT)?;
        let capabilities = &health["capabilities"];
        if health["service"] != "ipaste-cloud"
            || health["protocolVersion"].as_u64() != Some(1)
            || capabilities["incrementalSync"] != true
        {
            return Err("PROTOCOL".into());
        }
        let workspace = health["workspaceId"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or("PROTOCOL")?;
        Ok(workspace.to_owned())
    }

    pub(super) fn sync(&self, body: &protocol::Request) -> Result<protocol::Response, String> {
        let response = self
            .request(Method::POST, "/api/v1/sync")
            .timeout(Duration::from_secs(30))
            .json(body)
            .send()
            .map_err(transport_error)?;
        decode(response, SYNC_LIMIT)
    }
}

fn transport_error(error: reqwest::Error) -> String {
    if error.is_timeout() {
        "TIMEOUT"
    } else if error.is_builder() {
        "REQUEST_FAILED"
    } else {
        "NETWORK"
    }
    .into()
}

fn read_limited(response: Response, limit: u64) -> Result<Vec<u8>, String> {
    if response.content_length().is_some_and(|len| len > limit) {
        return Err("RESPONSE_TOO_LARGE".into());
    }
    // Content-Length may be missing, or refer to compressed bytes.
    let mut bytes = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            let timeout = error.kind() == io::ErrorKind::TimedOut
                || error
                    .get_ref()
                    .and_then(|e| e.downcast_ref::<reqwest::Error>())
                    .is_some_and(reqwest::Error::is_timeout);
            if timeout {
                "TIMEOUT"
            } else {
                "NETWORK"
            }
        })?;
    if bytes.len() as u64 > limit {
        return Err("RESPONSE_TOO_LARGE".into());
    }
    Ok(bytes)
}

fn http_error(response: Response) -> String {
    match response.status() {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => "AUTH_FAILED",
        StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT => "TIMEOUT",
        StatusCode::PAYLOAD_TOO_LARGE => "PAYLOAD_TOO_LARGE",
        StatusCode::TOO_MANY_REQUESTS => "RATE_LIMITED",
        StatusCode::CONFLICT => {
            let bytes = match read_limited(response, HEALTH_LIMIT) {
                Ok(bytes) => bytes,
                Err(code) => return code,
            };
            let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
                return "REQUEST_FAILED".into();
            };
            match (body["ok"].as_bool(), body["error"]["code"].as_str()) {
                (Some(false), Some("CURSOR_EXPIRED")) => "CURSOR_EXPIRED",
                (Some(false), Some("WORKSPACE_MISMATCH")) => "WORKSPACE_MISMATCH",
                _ => "REQUEST_FAILED",
            }
        }
        status if status.is_redirection() => "REDIRECT_BLOCKED",
        status if status.is_server_error() => "SERVER_ERROR",
        _ => "REQUEST_FAILED",
    }
    .into()
}

#[derive(Deserialize)]
struct Envelope<T> {
    ok: bool,
    error: Option<serde::de::IgnoredAny>,
    #[serde(flatten)]
    data: T,
}

fn decode<T: DeserializeOwned>(response: Response, limit: u64) -> Result<T, String> {
    if !response.status().is_success() {
        return Err(http_error(response));
    }
    let bytes = read_limited(response, limit)?;
    let envelope: Envelope<T> = serde_json::from_slice(&bytes).map_err(|_| INVALID_RESPONSE)?;
    if envelope.error.is_some() || !envelope.ok {
        return Err(INVALID_RESPONSE.into());
    }
    Ok(envelope.data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::AUTHORIZATION;
    use serde_json::json;

    const BASE: &str = "https://sync.example/prefix";
    const V1: &str = include_str!("../../../docs/sync/examples/health.response.json");

    // Construct responses in memory. No socket, DNS lookup or running service is needed.
    fn response(status: u16, body: &str) -> Response {
        axum::http::Response::builder()
            .status(status)
            .body(body.to_owned())
            .unwrap()
            .into()
    }

    fn discover(client: &Client, status: u16, body: &str) -> Result<String, String> {
        client.discover_with(|builder| {
            let request = builder.build()?;
            assert_eq!(request.method(), Method::GET);
            assert_eq!(request.url().as_str(), format!("{BASE}/api/v1/health"));
            let auth = &request.headers()[AUTHORIZATION];
            assert!(auth.is_sensitive() && auth == "Bearer key-A");
            Ok(response(status, body))
        })
    }

    #[test]
    fn canonicalizes_prefix_and_permits_only_literal_local_http() {
        assert_eq!(
            normalize(" HTTPS://Sync.Example:443/prefix/// ").unwrap(),
            BASE
        );
        for host in ["localhost", "127.0.0.1", "[::1]"] {
            let local = format!("http://{host}:8080/cloud");
            assert_eq!(normalize(&local).unwrap(), local);
        }
        for host in [
            "localhost.example",
            "localhost.",
            "192.168.0.1",
            "0.0.0.0",
            "127.0.0.2",
            "127.1",
            "2130706433",
            "0x7f000001",
            "%6cocalhost",
            "[::ffff:127.0.0.1]",
            "[0:0:0:0:0:0:0:1]",
        ] {
            assert_eq!(
                normalize(&format!("http://{host}:8080")).unwrap_err(),
                "INSECURE_ADDRESS"
            );
        }
        for address in [
            "",
            "ftp://localhost",
            "https:sync.example",
            "https:///sync.example",
            "https://@host",
            "https://user:key@host",
            "https://host/?",
            "https://host#frag",
            "https://host?token=value",
            "https://ho\nst",
            "https://host\\other",
        ] {
            assert_eq!(normalize(address).unwrap_err(), INVALID_ADDRESS);
        }
    }

    #[test]
    fn rejects_invalid_keys_before_sending() {
        for key in ["", " ", "abc\r\nOther: value", "abc\0"] {
            assert!(matches!(Client::new(BASE, key), Err(code) if code == "INVALID_KEY"));
        }
    }

    #[test]
    fn health_requires_a_valid_v1_response() {
        let client = Client::new(BASE, "key-A").unwrap();
        assert_eq!(discover(&client, 200, V1).unwrap(), "ws-notes");
        for (field, invalid) in [
            ("/ok", json!(false)),
            ("/service", json!("other")),
            ("/protocolVersion", json!(2)),
            ("/workspaceId", json!("  ")),
            ("/workspaceId", json!(123)),
            ("/capabilities/incrementalSync", json!(false)),
        ] {
            let mut health: Value = serde_json::from_str(V1).unwrap();
            *health.pointer_mut(field).unwrap() = invalid;
            assert!(discover(&client, 200, &health.to_string()).is_err());
        }
        for (status, code) in [
            (200, INVALID_RESPONSE),
            (302, "REDIRECT_BLOCKED"),
            (401, "AUTH_FAILED"),
            (403, "AUTH_FAILED"),
            (404, "REQUEST_FAILED"),
            (405, "REQUEST_FAILED"),
            (429, "RATE_LIMITED"),
            (500, "SERVER_ERROR"),
        ] {
            assert_eq!(
                discover(&client, status, "private response").unwrap_err(),
                code
            );
        }
    }

    #[test]
    fn sync_requires_explicit_success() {
        #[derive(Debug, Deserialize)]
        struct Page {
            cursor: u64,
        }
        let page = |body: &str| decode::<Page>(response(200, body), SYNC_LIMIT);
        assert_eq!(page(r#"{"ok":true,"cursor":3}"#).unwrap().cursor, 3);
        for body in [
            r#"{"cursor":4}"#,
            r#"{"ok":null,"cursor":4}"#,
            r#"{"ok":false,"cursor":4}"#,
            r#"{"ok":true,"cursor":"private data"}"#,
            r#"{"cursor":0,"error":"private data"}"#,
        ] {
            assert_eq!(page(body).unwrap_err(), INVALID_RESPONSE);
        }
    }

    #[test]
    fn only_recognized_conflicts_return_server_codes() {
        for code in ["CURSOR_EXPIRED", "WORKSPACE_MISMATCH", "PRIVATE_MESSAGE"] {
            let body = json!({"ok":false,"error":{"code":code,"message":"secret"}}).to_string();
            let expected = if code == "PRIVATE_MESSAGE" {
                "REQUEST_FAILED"
            } else {
                code
            };
            assert_eq!(http_error(response(409, &body)), expected);
            assert_eq!(http_error(response(400, &body)), "REQUEST_FAILED");
        }
        assert_eq!(
            http_error(response(
                409,
                r#"{"ok":true,"error":{"code":"CURSOR_EXPIRED"}}"#
            )),
            "REQUEST_FAILED"
        );
        assert_eq!(http_error(response(409, "secret")), "REQUEST_FAILED");
    }

    #[test]
    fn response_limits_apply_to_success_and_conflict_bodies() {
        assert_eq!(read_limited(response(200, "123"), 3).unwrap(), b"123");
        assert_eq!(
            read_limited(response(200, "1234"), 3).unwrap_err(),
            "RESPONSE_TOO_LARGE"
        );
        assert_eq!(
            http_error(response(409, &"x".repeat(HEALTH_LIMIT as usize + 1))),
            "RESPONSE_TOO_LARGE"
        );
    }
}
