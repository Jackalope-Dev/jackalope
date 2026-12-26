//! The end-to-end channel: `Noise_NK_25519_AESGCM_SHA256` through `snow`, with the
//! client as initiator and the host's static key known from the pairing link.

use crate::proto::{
    prologue, short_code, RelayError, NOISE_MAX_MESSAGE, NOISE_MAX_MESSAGES, NOISE_PROTOCOL, TAG,
};

const HELLO: &[u8] = br#"{"v":1}"#;
const FAILED: RelayError = RelayError("handshake_failed");

fn params() -> Result<snow::params::NoiseParams, RelayError> {
    NOISE_PROTOCOL.parse().map_err(|_| FAILED)
}
fn checked_hello(payload: &[u8]) -> Result<(), RelayError> {
    let hello: serde_json::Value = serde_json::from_slice(payload).map_err(|_| FAILED)?;
    if hello["v"] == 1 {
        Ok(())
    } else {
        Err(RelayError("unsupported_version"))
    }
}

/// Transport keys after the handshake. Each direction has an implicit counter, so a
/// dropped, repeated or reordered message fails to decrypt and ends the session.
pub struct Transport {
    state: snow::TransportState,
    hash: [u8; 32],
    sent: u64,
    received: u64,
}
impl Transport {
    fn new(handshake: snow::HandshakeState) -> Result<Self, RelayError> {
        let hash = handshake
            .get_handshake_hash()
            .try_into()
            .map_err(|_| FAILED)?;
        Ok(Self {
            state: handshake.into_transport_mode().map_err(|_| FAILED)?,
            hash,
            sent: 0,
            received: 0,
        })
    }
    pub fn encrypt(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, RelayError> {
        if self.sent >= NOISE_MAX_MESSAGES {
            return Err(RelayError("session_exhausted"));
        }
        if plaintext.len() > NOISE_MAX_MESSAGE - TAG {
            return Err(RelayError("frame_too_large"));
        }
        let mut out = vec![0; plaintext.len() + TAG];
        let written = self
            .state
            .write_message(plaintext, &mut out)
            .map_err(|_| RelayError("encrypt_failed"))?;
        out.truncate(written);
        self.sent += 1;
        Ok(out)
    }
    pub fn decrypt(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>, RelayError> {
        let failed = RelayError("decrypt_failed");
        if self.received >= NOISE_MAX_MESSAGES {
            return Err(RelayError("session_exhausted"));
        }
        if ciphertext.len() > NOISE_MAX_MESSAGE {
            return Err(RelayError("frame_too_large"));
        }
        if ciphertext.len() < TAG {
            return Err(failed);
        }
        let mut out = vec![0; ciphertext.len()];
        let read = self
            .state
            .read_message(ciphertext, &mut out)
            .map_err(|_| failed)?;
        out.truncate(read);
        self.received += 1;
        Ok(out)
    }
    /// Noise `h` after the handshake: a public value unique to this session.
    pub fn handshake_hash(&self) -> &[u8; 32] {
        &self.hash
    }
    pub fn short_code(&self) -> String {
        short_code(&self.hash)
    }
}

/// The client's half-finished handshake, waiting for the host's reply.
pub struct Initiator {
    state: snow::HandshakeState,
}
impl Initiator {
    /// Starts a handshake and returns it with message 1 (`-> e, es`).
    pub fn start(host_id: &str, host_key: &[u8; 32]) -> Result<(Self, Vec<u8>), RelayError> {
        Self::start_with(host_id, host_key, None)
    }
    pub(crate) fn start_with(
        host_id: &str,
        host_key: &[u8; 32],
        ephemeral: Option<&[u8]>,
    ) -> Result<(Self, Vec<u8>), RelayError> {
        let prologue = prologue(host_id);
        let mut builder = snow::Builder::new(params()?)
            .remote_public_key(host_key)
            .and_then(|builder| builder.prologue(&prologue))
            .map_err(|_| FAILED)?;
        if let Some(ephemeral) = ephemeral {
            builder = builder.fixed_ephemeral_key_for_testing_only(ephemeral);
        }
        let mut state = builder.build_initiator().map_err(|_| FAILED)?;
        let mut message = vec![0; 32 + HELLO.len() + TAG];
        let written = state
            .write_message(HELLO, &mut message)
            .map_err(|_| FAILED)?;
        message.truncate(written);
        Ok((Self { state }, message))
    }
    /// Reads message 2 (`<- e, ee`) and splits into transport keys.
    pub fn finish(mut self, message: &[u8]) -> Result<Transport, RelayError> {
        if message.len() < 32 + TAG || message.len() > 1024 {
            return Err(FAILED);
        }
        let mut payload = vec![0; message.len()];
        let read = self
            .state
            .read_message(message, &mut payload)
            .map_err(|_| FAILED)?;
        checked_hello(&payload[..read])?;
        Transport::new(self.state)
    }
}

/// The host's whole handshake for one client: reads message 1 and returns message 2
/// with the transport keys. A fresh ephemeral key is drawn for every call.
pub fn respond(
    host_id: &str,
    noise_private_key: &[u8; 32],
    message: &[u8],
) -> Result<(Vec<u8>, Transport), RelayError> {
    respond_with(host_id, noise_private_key, message, None)
}
pub(crate) fn respond_with(
    host_id: &str,
    noise_private_key: &[u8; 32],
    message: &[u8],
    ephemeral: Option<&[u8]>,
) -> Result<(Vec<u8>, Transport), RelayError> {
    if message.len() < 32 + TAG || message.len() > 1024 {
        return Err(FAILED);
    }
    let prologue = prologue(host_id);
    let mut builder = snow::Builder::new(params()?)
        .local_private_key(noise_private_key)
        .and_then(|builder| builder.prologue(&prologue))
        .map_err(|_| FAILED)?;
    if let Some(ephemeral) = ephemeral {
        builder = builder.fixed_ephemeral_key_for_testing_only(ephemeral);
    }
    let mut state = builder.build_responder().map_err(|_| FAILED)?;
    let mut payload = vec![0; message.len()];
    let read = state
        .read_message(message, &mut payload)
        .map_err(|_| FAILED)?;
    checked_hello(&payload[..read])?;
    let mut reply = vec![0; 32 + HELLO.len() + TAG];
    let written = state.write_message(HELLO, &mut reply).map_err(|_| FAILED)?;
    reply.truncate(written);
    Ok((reply, Transport::new(state)?))
}
