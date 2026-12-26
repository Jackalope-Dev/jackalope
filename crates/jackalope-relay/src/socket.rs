//! The WebSocket both ends open to the relay: TLS through rustls with Mozilla's roots,
//! the relay subprotocol, and frames capped at the protocol's largest.

use crate::proto::{RELAY_MAX_FRAME, SUBPROTOCOL};
use futures_util::StreamExt as _;
use std::sync::{Arc, OnceLock};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    tungstenite::{
        client::IntoClientRequest as _,
        http::{header::SEC_WEBSOCKET_PROTOCOL, HeaderValue},
        protocol::WebSocketConfig,
        Error, Message,
    },
    Connector, MaybeTlsStream, WebSocketStream,
};

pub(crate) type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub(crate) enum ConnectError {
    /// The relay answered the upgrade with an HTTP status, such as 429 when it is busy.
    Http(u16),
    Unreachable,
}

fn tls() -> Option<Arc<rustls::ClientConfig>> {
    static CONFIG: OnceLock<Option<Arc<rustls::ClientConfig>>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let roots = rustls::RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            // ring is the provider both apps already build for phones and desktops.
            #[allow(deprecated)]
            let provider = rustls::crypto::ring::default_provider();
            rustls::ClientConfig::builder_with_provider(Arc::new(provider))
                .with_safe_default_protocol_versions()
                .ok()
                .map(|builder| {
                    Arc::new(builder.with_root_certificates(roots).with_no_client_auth())
                })
        })
        .clone()
}

pub(crate) async fn connect(url: &str) -> Result<Socket, ConnectError> {
    let mut request = url
        .into_client_request()
        .map_err(|_| ConnectError::Unreachable)?;
    request.headers_mut().insert(
        SEC_WEBSOCKET_PROTOCOL,
        HeaderValue::from_static(SUBPROTOCOL),
    );
    let config = WebSocketConfig::default()
        .max_message_size(Some(RELAY_MAX_FRAME))
        .max_frame_size(Some(RELAY_MAX_FRAME));
    let connector = Connector::Rustls(tls().ok_or(ConnectError::Unreachable)?);
    match tokio_tungstenite::connect_async_tls_with_config(
        request,
        Some(config),
        true,
        Some(connector),
    )
    .await
    {
        Ok((socket, _)) => Ok(socket),
        Err(Error::Http(response)) => Err(ConnectError::Http(response.status().as_u16())),
        Err(_) => Err(ConnectError::Unreachable),
    }
}

/// What a socket produced next, with keepalive traffic already skipped.
pub(crate) enum Incoming {
    Frame(Vec<u8>),
    /// The close code, or 1006 when the connection ended without one.
    Closed(u16),
}

pub(crate) async fn next(socket: &mut Socket) -> Incoming {
    loop {
        match socket.next().await {
            Some(Ok(Message::Binary(bytes))) => return Incoming::Frame(bytes.to_vec()),
            Some(Ok(Message::Close(frame))) => {
                return Incoming::Closed(frame.map_or(1005, |frame| u16::from(frame.code)))
            }
            Some(Ok(_)) => {}
            Some(Err(_)) | None => return Incoming::Closed(1006),
        }
    }
}
