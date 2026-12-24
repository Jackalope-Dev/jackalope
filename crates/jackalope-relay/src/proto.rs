//! Byte layouts, identities and limits of the relay protocol. `apps/relay/README.md` is
//! the specification and `packages/contracts/src/relay.ts` the reference these match.

use base64::Engine as _;
use ring::{
    aead, digest,
    rand::{SecureRandom, SystemRandom},
    signature::{Ed25519KeyPair, KeyPair},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    fmt,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

pub const NOISE_PROTOCOL: &str = "Noise_NK_25519_AESGCM_SHA256";
/// Required `Sec-WebSocket-Protocol` on both relay sockets.
pub const SUBPROTOCOL: &str = "jackalope.relay.v1";
/// The text keepalive; the relay answers `pong` without waking the host's object.
pub const PING: &str = "ping";
pub const NOISE_MAX_MESSAGE: usize = 65_535;
pub(crate) const TAG: usize = 16;
/// Largest relay frame: type, client id, one Noise message.
pub const RELAY_MAX_FRAME: usize = 5 + NOISE_MAX_MESSAGE;
/// Every frame counts as at least this many bytes against `bytesPerMinute`.
pub const RELAY_FRAME_FLOOR: usize = 4096;
pub const CHANNEL_HEADER: usize = 6;
pub const CHANNEL_MAX_CHUNK: usize = NOISE_MAX_MESSAGE - TAG - CHANNEL_HEADER;
/// Largest reassembled request or response.
pub const CHANNEL_MAX_MESSAGE: usize = 4_000_000;
/// Requests one client may have open at once.
pub const CHANNEL_MAX_STREAMS: usize = 8;
/// A transport key is retired before this many messages.
pub const NOISE_MAX_MESSAGES: u64 = 1 << 32;

/// First byte of every binary relay frame.
pub mod frame {
    pub const CHALLENGE: u8 = 0x01;
    pub const AUTH: u8 = 0x02;
    pub const READY: u8 = 0x03;
    pub const WAITING: u8 = 0x04;
    pub const OPEN: u8 = 0x10;
    pub const CLOSE: u8 = 0x11;
    pub const DATA: u8 = 0x12;
}

/// WebSocket close codes the relay and the two ends use.
pub mod close {
    pub const PROTOCOL_ERROR: u16 = 4400;
    pub const AUTH_FAILED: u16 = 4401;
    pub const REFUSED: u16 = 4403;
    pub const IDLE: u16 = 4408;
    pub const REPLACED: u16 = 4409;
    pub const EXPIRED: u16 = 4410;
    pub const FRAME_TOO_LARGE: u16 = 4413;
    pub const BUDGET: u16 = 4429;
    pub const HOST_DISCONNECTED: u16 = 4502;
}

/// First byte of every channel frame (the plaintext of a Noise transport message).
pub mod channel {
    pub const REQUEST: u8 = 0x01;
    pub const RESPONSE: u8 = 0x02;
    pub const RESET: u8 = 0x03;
    pub const PING: u8 = 0x04;
    pub const PONG: u8 = 0x05;
    pub const EVENT: u8 = 0x06;
    /// Flags bit: the last chunk of the message on this stream.
    pub const FIN: u8 = 0x01;
}

/// A protocol failure, named by the code the reference implementation uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayError(pub &'static str);
impl fmt::Display for RelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for RelayError {}

const BASE64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// Unpadded base64url, the only text encoding of bytes in this protocol.
pub fn to_base64url(bytes: &[u8]) -> String {
    BASE64.encode(bytes)
}
pub fn from_base64url(text: &str) -> Result<Vec<u8>, RelayError> {
    BASE64
        .decode(text)
        .map_err(|_| RelayError("invalid_encoding"))
}

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut context = digest::Context::new(&digest::SHA256);
    for part in parts {
        context.update(part);
    }
    let mut out = [0; 32];
    out.copy_from_slice(context.finish().as_ref());
    out
}

fn key32(bytes: &[u8]) -> Result<[u8; 32], RelayError> {
    bytes.try_into().map_err(|_| RelayError("invalid_key"))
}

/// The X25519 public key for a 32-byte private key.
pub fn x25519_public_key(private_key: &[u8]) -> Result<[u8; 32], RelayError> {
    use snow::resolvers::CryptoResolver as _;
    let mut dh = snow::resolvers::DefaultResolver
        .resolve_dh(&snow::params::DHChoice::Curve25519)
        .ok_or(RelayError("invalid_key"))?;
    dh.set(&key32(private_key)?);
    key32(dh.pubkey())
}

/// `base64url(SHA-256("jackalope-relay-host-v1" ‖ 0x00 ‖ signingPublicKey)[0..16])`.
pub fn host_id(signing_public_key: &[u8]) -> Result<String, RelayError> {
    let key = key32(signing_public_key)?;
    Ok(to_base64url(
        &sha256(&[b"jackalope-relay-host-v1\0", &key])[..16],
    ))
}
pub fn is_host_id(value: &str) -> bool {
    value.len() == 22
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

#[derive(Serialize, Deserialize)]
struct StoredKeys {
    signing: Zeroizing<String>,
    noise: Zeroizing<String>,
}

/// A host's two long-lived keys: the Ed25519 seed that proves it to the relay and names
/// its mailbox, and the X25519 private key clients pin from the pairing link. Both are
/// wiped when dropped and never printed.
pub struct HostKeys {
    signing: Zeroizing<[u8; 32]>,
    noise: Zeroizing<[u8; 32]>,
    signing_public: [u8; 32],
    noise_public: [u8; 32],
    host_id: String,
}
impl fmt::Debug for HostKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostKeys")
            .field("host_id", &self.host_id)
            .finish_non_exhaustive()
    }
}
impl HostKeys {
    pub fn generate() -> Result<Self, RelayError> {
        let random = SystemRandom::new();
        let mut signing = Zeroizing::new([0u8; 32]);
        let mut noise = Zeroizing::new([0u8; 32]);
        random
            .fill(signing.as_mut())
            .and_then(|()| random.fill(noise.as_mut()))
            .map_err(|_| RelayError("random_unavailable"))?;
        Self::from_private(signing.as_ref(), noise.as_ref())
    }
    pub fn from_private(signing: &[u8], noise: &[u8]) -> Result<Self, RelayError> {
        let signing = Zeroizing::new(key32(signing)?);
        let noise = Zeroizing::new(key32(noise)?);
        let pair = Ed25519KeyPair::from_seed_unchecked(signing.as_ref())
            .map_err(|_| RelayError("invalid_key"))?;
        let signing_public = key32(pair.public_key().as_ref())?;
        Ok(Self {
            noise_public: x25519_public_key(noise.as_ref())?,
            host_id: host_id(&signing_public)?,
            signing_public,
            signing,
            noise,
        })
    }
    /// Reads what [`HostKeys::to_stored`] wrote.
    pub fn from_stored(record: &[u8]) -> Result<Self, RelayError> {
        let invalid = RelayError("invalid_key");
        let stored: StoredKeys = serde_json::from_slice(record).map_err(|_| invalid)?;
        let signing = Zeroizing::new(from_base64url(&stored.signing).map_err(|_| invalid)?);
        let noise = Zeroizing::new(from_base64url(&stored.noise).map_err(|_| invalid)?);
        Self::from_private(&signing, &noise)
    }
    /// Both private keys as one record, for protected storage only.
    pub fn to_stored(&self) -> Zeroizing<Vec<u8>> {
        let stored = StoredKeys {
            signing: Zeroizing::new(to_base64url(self.signing.as_ref())),
            noise: Zeroizing::new(to_base64url(self.noise.as_ref())),
        };
        Zeroizing::new(serde_json::to_vec(&stored).unwrap_or_default())
    }
    pub fn host_id(&self) -> &str {
        &self.host_id
    }
    pub fn signing_public_key(&self) -> &[u8; 32] {
        &self.signing_public
    }
    pub fn noise_public_key(&self) -> &[u8; 32] {
        &self.noise_public
    }
    pub(crate) fn noise_private_key(&self) -> &[u8; 32] {
        &self.noise
    }
    fn sign(&self, message: &[u8]) -> Result<[u8; 64], RelayError> {
        let pair = Ed25519KeyPair::from_seed_unchecked(self.signing.as_ref())
            .map_err(|_| RelayError("invalid_key"))?;
        pair.sign(message)
            .as_ref()
            .try_into()
            .map_err(|_| RelayError("invalid_key"))
    }
    /// The AUTH frame answering a CHALLENGE.
    pub fn auth_frame(&self, nonce: &[u8]) -> Result<Vec<u8>, RelayError> {
        let mut message = b"jackalope-relay-attach-v1\0".to_vec();
        message.extend_from_slice(self.host_id.as_bytes());
        message.push(0);
        message.extend_from_slice(nonce);
        let mut out = vec![frame::AUTH];
        out.extend_from_slice(&self.signing_public);
        out.extend_from_slice(&self.sign(&message)?);
        Ok(out)
    }
    /// The `Authorization` header for a host's HTTP request to the relay's push gateway.
    /// Timestamps (milliseconds) must increase with every request a host sends.
    pub fn sign_request(
        &self,
        method: &str,
        url: &str,
        body: &[u8],
        timestamp: u64,
    ) -> Result<String, RelayError> {
        let url = url::Url::parse(url).map_err(|_| RelayError("invalid_request"))?;
        let host = match (url.host_str(), url.port()) {
            (Some(host), Some(port)) => format!("{host}:{port}"),
            (Some(host), None) => host.to_owned(),
            _ => return Err(RelayError("invalid_request")),
        };
        let hash: String = sha256(&[body])
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let message = [
            "jackalope-relay-request-v1",
            &method.to_ascii_uppercase(),
            &host,
            url.path(),
            &timestamp.to_string(),
            &hash,
        ]
        .join("\n");
        Ok(format!(
            "Jackalope-Host {}.{timestamp}.{}",
            to_base64url(&self.signing_public),
            to_base64url(&self.sign(message.as_bytes())?)
        ))
    }
}

/// The relay origin, `wss://host[:port]`. Release builds accept nothing else; debug
/// builds also accept `ws://` on loopback so the local Worker can be used.
pub fn relay_base(relay: &str) -> Result<String, RelayError> {
    let invalid = RelayError("invalid_relay");
    let url = url::Url::parse(relay).map_err(|_| invalid)?;
    let host = url.host_str().ok_or(invalid)?;
    let local = cfg!(debug_assertions) && matches!(host, "localhost" | "127.0.0.1");
    if !(url.scheme() == "wss" || (local && url.scheme() == "ws"))
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(invalid);
    }
    Ok(match url.port() {
        Some(port) => format!("{}://{host}:{port}", url.scheme()),
        None => format!("{}://{host}", url.scheme()),
    })
}
/// The socket a host keeps open.
pub fn attach_url(relay: &str, host_id: &str) -> Result<String, RelayError> {
    Ok(format!("{}/v1/hosts/{host_id}/attach", relay_base(relay)?))
}
/// The socket a client opens.
pub fn connect_url(relay: &str, host_id: &str) -> Result<String, RelayError> {
    Ok(format!("{}/v1/hosts/{host_id}/connect", relay_base(relay)?))
}

/// What a pairing link's fragment carries (`#p=<encoded>`). It holds the one-time
/// pairing code, so it has no `Debug`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RelayOffer {
    pub v: u8,
    /// Relay origin, `wss://…`.
    pub relay: String,
    pub host_id: String,
    /// The host's static X25519 public key, base64url.
    pub host_key: String,
    /// Single-use pairing code, redeemed inside the encrypted channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Host name to show before the first connection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Direct `https://` addresses for the same host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<Vec<String>>,
    /// Milliseconds since the epoch after which the code is no longer valid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
}
impl RelayOffer {
    fn checked(self) -> Result<Self, RelayError> {
        let invalid = RelayError("invalid_offer");
        let within = |field: &Option<String>, max: usize| {
            field.as_ref().is_none_or(|text| text.len() <= max)
        };
        let valid = self.v == 1
            && relay_base(&self.relay).is_ok()
            && is_host_id(&self.host_id)
            && from_base64url(&self.host_key).is_ok_and(|key| key.len() == 32)
            && within(&self.code, 128)
            && within(&self.name, 120)
            && self.direct.as_ref().is_none_or(|direct| {
                direct.len() <= 8 && direct.iter().all(|entry| entry.len() <= 300)
            });
        valid.then_some(self).ok_or(invalid)
    }
    pub fn encode(&self) -> Result<String, RelayError> {
        let offer = self.clone().checked()?;
        serde_json::to_vec(&offer)
            .map(|json| to_base64url(&json))
            .map_err(|_| RelayError("invalid_offer"))
    }
    /// Accepts the bare value, `p=<value>` or a whole fragment or link containing it.
    pub fn decode(text: &str) -> Result<Self, RelayError> {
        let text = text.trim();
        let encoded = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
        let value = text
            .match_indices("p=")
            .find(|(index, _)| {
                *index == 0 || matches!(text.as_bytes()[index - 1], b'#' | b'&' | b'?')
            })
            .map(|(index, _)| {
                let rest = &text[index + 2..];
                &rest[..rest.find(|c| !encoded(c)).unwrap_or(rest.len())]
            })
            .filter(|value| !value.is_empty())
            .unwrap_or(text);
        let json = from_base64url(value).map_err(|_| RelayError("invalid_offer"))?;
        serde_json::from_slice::<Self>(&json)
            .map_err(|_| RelayError("invalid_offer"))?
            .checked()
    }
    pub fn host_key_bytes(&self) -> Result<[u8; 32], RelayError> {
        key32(&from_base64url(&self.host_key)?)
    }
}

/// Limits the relay announces in READY.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayLimits {
    #[serde(default = "default_bytes_per_minute")]
    pub bytes_per_minute: u64,
}
fn default_bytes_per_minute() -> u64 {
    8 * 1024 * 1024
}
impl RelayLimits {
    pub(crate) fn parse(body: &[u8]) -> Result<Self, RelayError> {
        serde_json::from_slice(body).map_err(|_| RelayError("invalid_frame"))
    }
}

/// Host side: a payload for one client.
pub fn host_data(client_id: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(frame::DATA);
    out.extend_from_slice(&client_id.to_be_bytes());
    out.extend_from_slice(payload);
    out
}
/// Host side: ask the relay to drop a client.
pub fn host_close(client_id: u32, code: u16) -> Vec<u8> {
    let mut out = vec![frame::CLOSE];
    out.extend_from_slice(&client_id.to_be_bytes());
    out.extend_from_slice(&code.to_be_bytes());
    out
}
/// Client side: a payload for the host. Only after READY.
pub fn client_data(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + payload.len());
    out.push(frame::DATA);
    out.extend_from_slice(payload);
    out
}

/// Sender-side pacing against `bytesPerMinute`. The relay closes a connection that
/// overdraws its bucket; this one holds three quarters of it.
pub struct Pacer {
    capacity: f64,
    rate: f64,
    tokens: f64,
    last: Instant,
}
impl Pacer {
    pub fn new(bytes_per_minute: u64, now: Instant) -> Self {
        let capacity = bytes_per_minute as f64 * 0.75;
        Self {
            capacity,
            rate: bytes_per_minute as f64 / 60_000.0,
            tokens: capacity,
            last: now,
        }
    }
    /// Reserves one frame and returns how long to wait before sending it.
    pub fn reserve(&mut self, bytes: usize, now: Instant) -> Duration {
        let elapsed = now.saturating_duration_since(self.last).as_secs_f64() * 1000.0;
        self.tokens = self.capacity.min(self.tokens + elapsed * self.rate);
        self.last = self.last.max(now);
        self.tokens -= bytes.max(RELAY_FRAME_FLOOR) as f64;
        if self.tokens >= 0.0 || self.rate <= 0.0 {
            Duration::ZERO
        } else {
            Duration::from_millis((-self.tokens / self.rate).ceil() as u64)
        }
    }
}

/// Noise prologue: binds a handshake to this protocol version and to one host id.
pub fn prologue(host_id: &str) -> Vec<u8> {
    let mut out = b"jackalope-relay-v1\0".to_vec();
    out.extend_from_slice(host_id.as_bytes());
    out
}
/// Six digits both ends show while pairing, derived from the handshake hash.
pub fn short_code(handshake_hash: &[u8]) -> String {
    let digest = sha256(&[b"jackalope-relay-code-v1\0", handshake_hash]);
    let number = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
    format!("{:06}", number % 1_000_000)
}

pub struct ChannelFrame {
    pub kind: u8,
    /// Requests use odd ids chosen by the client; 0 carries pings and events.
    pub stream: u32,
    pub fin: bool,
    pub body: Vec<u8>,
}
pub fn encode_channel_frame(
    kind: u8,
    stream: u32,
    fin: bool,
    body: &[u8],
) -> Result<Vec<u8>, RelayError> {
    if body.len() > CHANNEL_MAX_CHUNK {
        return Err(RelayError("frame_too_large"));
    }
    let mut out = Vec::with_capacity(CHANNEL_HEADER + body.len());
    out.push(kind);
    out.push(if fin { channel::FIN } else { 0 });
    out.extend_from_slice(&stream.to_be_bytes());
    out.extend_from_slice(body);
    Ok(out)
}
pub fn decode_channel_frame(bytes: &[u8]) -> Result<ChannelFrame, RelayError> {
    if bytes.len() < CHANNEL_HEADER || bytes[1] & !channel::FIN != 0 {
        return Err(RelayError("invalid_frame"));
    }
    Ok(ChannelFrame {
        kind: bytes[0],
        fin: bytes[1] & channel::FIN != 0,
        stream: u32::from_be_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]),
        body: bytes[CHANNEL_HEADER..].to_vec(),
    })
}
/// A JSON message as the channel frames that carry it, in order.
pub fn message_frames<T: Serialize>(
    kind: u8,
    stream: u32,
    value: &T,
) -> Result<Vec<Vec<u8>>, RelayError> {
    let body = serde_json::to_vec(value).map_err(|_| RelayError("invalid_message"))?;
    if body.len() > CHANNEL_MAX_MESSAGE {
        return Err(RelayError("message_too_large"));
    }
    if body.is_empty() {
        return Ok(vec![encode_channel_frame(kind, stream, true, &[])?]);
    }
    let last = body.len().div_ceil(CHANNEL_MAX_CHUNK) - 1;
    body.chunks(CHANNEL_MAX_CHUNK)
        .enumerate()
        .map(|(index, chunk)| encode_channel_frame(kind, stream, index == last, chunk))
        .collect()
}
pub(crate) fn control_frame(kind: u8) -> Vec<u8> {
    vec![kind, channel::FIN, 0, 0, 0, 0]
}
pub(crate) fn reset_frame(stream: u32, code: &str) -> Vec<u8> {
    let body = serde_json::json!({ "error": code }).to_string();
    let mut out = vec![channel::RESET, channel::FIN];
    out.extend_from_slice(&stream.to_be_bytes());
    out.extend_from_slice(body.as_bytes());
    out
}
/// The reason in a RESET frame's body.
pub(crate) fn reset_code(body: &[u8]) -> String {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|value| value["error"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "stream_reset".into())
}

/// Reassembles chunked messages per stream, within the size and stream limits.
#[derive(Default)]
pub struct Assembler {
    partial: HashMap<u32, Vec<u8>>,
}
impl Assembler {
    /// The whole message when `frame` completes one.
    pub fn push(&mut self, frame: ChannelFrame) -> Result<Option<Vec<u8>>, RelayError> {
        if !self.partial.contains_key(&frame.stream) && self.partial.len() >= CHANNEL_MAX_STREAMS {
            return Err(RelayError("too_many_streams"));
        }
        let held = self.partial.get(&frame.stream).map_or(0, Vec::len);
        if held + frame.body.len() > CHANNEL_MAX_MESSAGE {
            return Err(RelayError("message_too_large"));
        }
        if frame.fin {
            let mut whole = self.partial.remove(&frame.stream).unwrap_or_default();
            whole.extend_from_slice(&frame.body);
            return Ok(Some(whole));
        }
        self.partial
            .entry(frame.stream)
            .or_default()
            .extend_from_slice(&frame.body);
        Ok(None)
    }
    pub fn drop_stream(&mut self, stream: u32) {
        self.partial.remove(&stream);
    }
}

/// A request inside the channel: what the companion would POST to the host directly, and
/// the device token it would send as a bearer credential. Holds a credential: no `Debug`.
#[derive(Clone, Serialize, Deserialize)]
pub struct RequestEnvelope {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(default)]
    pub body: Value,
}
/// The host's reply: the HTTP status and JSON body the direct route would have returned.
#[derive(Clone, Serialize, Deserialize)]
pub struct ResponseEnvelope {
    pub status: u16,
    #[serde(default)]
    pub body: Value,
}

/// Largest sealed push payload the gateway forwards.
pub const PUSH_MAX_SEALED: usize = 2048;
const PUSH_AD: &[u8] = b"jackalope-push-v1";

fn push_key(key: &[u8]) -> Result<aead::LessSafeKey, RelayError> {
    aead::UnboundKey::new(&aead::AES_256_GCM, key)
        .map(aead::LessSafeKey::new)
        .map_err(|_| RelayError("invalid_key"))
}
/// Encrypts a notification for one paired phone: `0x01 ‖ nonce(12) ‖ AES-256-GCM(json)`.
/// A nonce must never repeat for a key; pass random bytes.
pub fn seal_push(key: &[u8], json: &[u8], nonce: [u8; 12]) -> Result<Vec<u8>, RelayError> {
    let mut sealed = json.to_vec();
    push_key(key)?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(PUSH_AD),
            &mut sealed,
        )
        .map_err(|_| RelayError("invalid_key"))?;
    let mut out = vec![1];
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    if out.len() > PUSH_MAX_SEALED {
        return Err(RelayError("message_too_large"));
    }
    Ok(out)
}
pub fn open_push(key: &[u8], sealed: &[u8]) -> Result<Vec<u8>, RelayError> {
    let failed = RelayError("decrypt_failed");
    if sealed.len() < 13 + TAG || sealed[0] != 1 {
        return Err(failed);
    }
    let nonce: [u8; 12] = sealed[1..13].try_into().map_err(|_| failed)?;
    let mut data = sealed[13..].to_vec();
    let plain = push_key(key)
        .map_err(|_| failed)?
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(PUSH_AD),
            &mut data,
        )
        .map_err(|_| failed)?;
    Ok(plain.to_vec())
}
