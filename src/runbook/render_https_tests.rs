use super::fetch_display_url_with_builder;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const CA: &[u8] = include_bytes!("../../tests/fixtures/tls/ca.der");
const CERT: &[u8] = include_bytes!("../../tests/fixtures/tls/server.der");
// Test-only key; never use this certificate outside the local test server.
const KEY: &[u8] = include_bytes!("../../tests/fixtures/tls/server-key.der");

fn serve_https(host: &str) -> (String, thread::JoinHandle<()>) {
    crate::install_tls_provider();
    let provider = rustls::crypto::CryptoProvider::get_default()
        .expect("TLS provider was not installed")
        .clone();
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(CERT.to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(KEY.to_vec())),
        )
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let (socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let connection = rustls::ServerConnection::new(Arc::new(config)).unwrap();
        let mut stream = rustls::StreamOwned::new(connection, socket);
        let mut request = [0; 2048];
        if stream.read(&mut request).is_ok() {
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 12\r\nConnection: close\r\n\r\nhello HTTPS\n",
            );
        }
    });
    (format!("https://{host}:{port}/file.txt"), handle)
}

fn fetch(host: &str, trust_ca: bool) -> Result<String, String> {
    let (url, server) = serve_https(host);
    let mut builder = reqwest::blocking::Client::builder().no_proxy();
    if trust_ca {
        builder = builder.tls_certs_only([reqwest::Certificate::from_der(CA).unwrap()]);
    }
    let result =
        fetch_display_url_with_builder(&serde_json::json!({}), &url, builder).map_err(|error| {
            match error {
                super::RenderError::Operational(message) => message,
                _ => panic!("unexpected error type"),
            }
        });
    server.join().unwrap();
    result
}

#[test]
fn display_url_fetches_https_with_trusted_certificate() {
    assert_eq!(fetch("localhost", true).unwrap(), "hello HTTPS\n");
}

#[test]
fn display_url_rejects_untrusted_certificate() {
    assert!(
        fetch("localhost", false)
            .unwrap_err()
            .contains("Failed to fetch DisplayUrl")
    );
}

#[test]
fn display_url_rejects_certificate_for_wrong_hostname() {
    assert!(
        fetch("127.0.0.1", true)
            .unwrap_err()
            .contains("Failed to fetch DisplayUrl")
    );
}
