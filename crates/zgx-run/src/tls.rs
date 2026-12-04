//! The TLS of `fetch` and `socket`: rustls on aws-lc-rs with the
//! post-quantum hybrid X25519MLKEM768 first, then X25519, P-384 and P-256
//! for servers without it, in the same handshake. A recording of today's
//! traffic stays private even against a future quantum computer.
use std::sync::Arc;

use rustls::crypto::CryptoProvider;

/// aws-lc-rs with the group order spelled out: rustls's own order depends
/// on its version and features, and only the first group gets a key share.
pub(crate) fn provider() -> Arc<CryptoProvider> {
    use rustls::crypto::aws_lc_rs::{self, kx_group};
    Arc::new(CryptoProvider {
        kx_groups: vec![
            kx_group::X25519MLKEM768,
            kx_group::X25519,
            kx_group::SECP384R1,
            kx_group::SECP256R1,
        ],
        ..aws_lc_rs::default_provider()
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

    use rustls::NamedGroup;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

    /// A one-connection rustls server for `localhost`: its port, its
    /// certificate, and the thread that answers `ok` (or `reply`, after the
    /// handshake) and returns the key exchange group the client chose.
    pub(crate) fn server(
        reply: fn(&mut dyn ReadWrite),
    ) -> (
        u16,
        CertificateDer<'static>,
        std::thread::JoinHandle<Option<NamedGroup>>,
    ) {
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = rcgen::CertificateParams::new(vec!["localhost".into()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let cert_der = cert.der().clone();
        let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der.clone()], key_der)
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().unwrap();
            let conn = rustls::ServerConnection::new(Arc::new(config)).unwrap();
            let mut tls = rustls::StreamOwned::new(conn, tcp);
            // The handshake completes on the first read.
            reply(&mut tls);
            let group = tls.conn.negotiated_key_exchange_group().map(|g| g.name());
            tls.conn.send_close_notify();
            let _ = tls.flush();
            group
        });
        (port, cert_der, served)
    }

    pub(crate) trait ReadWrite: Read + Write {}
    impl<T: Read + Write> ReadWrite for T {}

    /// Reads one HTTP request and answers `200 ok`.
    pub(crate) fn http_ok(stream: &mut dyn ReadWrite) {
        let mut got = Vec::new();
        let mut buf = [0u8; 4096];
        while !got.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0, "client closed early");
            got.extend_from_slice(&buf[..n]);
        }
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok")
            .unwrap();
    }

    #[test]
    fn hybrid_post_quantum_group_comes_first() {
        let groups: Vec<NamedGroup> = super::provider()
            .kx_groups
            .iter()
            .map(|g| g.name())
            .collect();
        assert_eq!(
            groups.first(),
            Some(&NamedGroup::X25519MLKEM768),
            "{groups:?}"
        );
        assert!(groups.contains(&NamedGroup::X25519), "{groups:?}");
    }
}
