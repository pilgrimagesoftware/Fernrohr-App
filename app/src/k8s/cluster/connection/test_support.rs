//! A minimal fake HTTP/1.1 responder and the `kube::Config` fixtures the probe
//! and connect-path tests share.

// Named imports rather than `use super::*`: `gpui_kit::*` next to `#[gpui_kit::test]`
// would shadow the built-in `#[test]` for these plain async helpers.
use kube::Config;
use rustls::ServerConfig;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A minimal HTTP/1.1 responder: reads one request off `stream` and
/// writes back a fixed response, no framework required.
pub(super) async fn respond_once(mut stream: tokio::net::TcpStream, body: &str, status: &str) {
    let mut buf = [0u8; 1024];
    let _ = stream.read(&mut buf).await;
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

pub(super) async fn version_info_json() -> &'static str {
    r#"{"major":"1","minor":"31","gitVersion":"v1.31.0","gitCommit":"","gitTreeState":"","buildDate":"","goVersion":"","compiler":"","platform":""}"#
}

/// A TLS server config presenting `cert`, for the stub HTTPS API servers. It names its
/// crypto provider, so it doesn't depend on which one the process installed.
pub(super) fn tls_server_config(
    cert: CertificateDer<'static>,
    key: PrivateKeyDer<'static>,
) -> ServerConfig {
    ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .unwrap()
}

pub(super) fn config_for(addr: std::net::SocketAddr) -> Config {
    let mut config = Config::new(format!("http://{addr}").parse().unwrap());
    config.connect_timeout = Some(Duration::from_millis(500));
    config
}
