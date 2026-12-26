//! The client end: one socket to a host's mailbox, a Noise session pinned to the host key
//! from the pairing link, and requests correlated by stream id. A session lives as long
//! as its socket; after any close, connect again. Requests in flight when a session ends
//! fail and are never resent here.

use crate::{
    noise::{Initiator, Transport},
    proto::{
        self, channel, close, frame, Assembler, Pacer, RelayLimits, RequestEnvelope,
        ResponseEnvelope, CHANNEL_MAX_STREAMS,
    },
    socket::{self, ConnectError, Incoming, Socket},
};
use futures_util::SinkExt as _;
use serde_json::Value;
use std::{
    collections::HashMap,
    fmt,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot, watch};
use tokio_tungstenite::tungstenite::Message;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientError {
    /// The host is not attached to the relay, or dropped while the session was open.
    Offline,
    /// The relay refused for load: too many clients for this host, or a rate limit.
    Busy,
    /// The host dropped this client, for example after repeated refused tokens.
    Refused,
    /// The relay could not be reached.
    Unreachable,
    /// The host did not prove it holds the key from the pairing link.
    Untrusted,
    /// The session ended with this close code.
    Closed(u16),
    /// The host abandoned the request with this reason.
    Reset(String),
    Timeout,
    TooLarge,
    /// The session had already ended, so the request was never sent and is safe to repeat.
    NotSent,
}
impl ClientError {
    fn from_close(code: u16) -> Self {
        match code {
            close::HOST_DISCONNECTED => Self::Offline,
            close::BUDGET => Self::Busy,
            close::REFUSED => Self::Refused,
            other => Self::Closed(other),
        }
    }
    /// What to tell the person.
    pub fn message(&self) -> &'static str {
        match self {
            Self::Offline => "This computer is offline. Open Jackalope on it and try again.",
            Self::Busy => "The relay is busy; try again.",
            Self::Refused => "This computer declined the connection. Pair this phone again.",
            Self::Unreachable => "The relay could not be reached. Check this phone's connection.",
            Self::Untrusted => {
                "This computer could not be verified. Pair this phone again with a new code."
            }
            Self::Reset(code) if code == "host_busy" => "This computer is busy; try again.",
            Self::TooLarge => "That is too large to send through the relay.",
            Self::Timeout | Self::Closed(_) | Self::Reset(_) | Self::NotSent => {
                "The connection to this computer dropped. Work continues there; reconnect to check whether your last action completed."
            }
        }
    }
}
impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}
impl std::error::Error for ClientError {}

#[derive(Clone)]
pub struct ClientOptions {
    pub relay: String,
    pub host_id: String,
    /// The host's static X25519 public key from the pairing link.
    pub host_key: [u8; 32],
    pub connect_timeout: Duration,
    /// How long to wait for a host that is not attached before calling it offline.
    pub host_wait: Duration,
}
impl ClientOptions {
    pub fn new(relay: impl Into<String>, host_id: impl Into<String>, host_key: [u8; 32]) -> Self {
        Self {
            relay: relay.into(),
            host_id: host_id.into(),
            host_key,
            connect_timeout: Duration::from_secs(15),
            host_wait: Duration::from_secs(4),
        }
    }
}

struct Command {
    request: RequestEnvelope,
    reply: oneshot::Sender<Result<ResponseEnvelope, ClientError>>,
}

/// An established session. Dropping every clone closes the socket.
pub struct RelayClient {
    commands: mpsc::Sender<Command>,
    short_code: String,
    ended: watch::Receiver<Option<ClientError>>,
}

impl RelayClient {
    /// Opens the connect socket, waits for the host and completes the handshake. Must run
    /// on a Tokio runtime: the session's socket is driven by a spawned task.
    pub async fn connect(options: ClientOptions) -> Result<Self, ClientError> {
        let url = proto::connect_url(&options.relay, &options.host_id)
            .map_err(|_| ClientError::Unreachable)?;
        let mut socket =
            match tokio::time::timeout(options.connect_timeout, socket::connect(&url)).await {
                Ok(Ok(socket)) => socket,
                Ok(Err(ConnectError::Http(429))) => return Err(ClientError::Busy),
                _ => return Err(ClientError::Unreachable),
            };
        let limits = match tokio::time::timeout(options.host_wait, ready(&mut socket)).await {
            Ok(limits) => limits?,
            Err(_) => return Err(ClientError::Offline),
        };
        let (initiator, hello) = Initiator::start(&options.host_id, &options.host_key)
            .map_err(|_| ClientError::Untrusted)?;
        socket
            .send(Message::Binary(proto::client_data(&hello).into()))
            .await
            .map_err(|_| ClientError::Unreachable)?;
        let reply = tokio::time::timeout(Duration::from_secs(10), socket::next(&mut socket)).await;
        let transport = match reply {
            Ok(Incoming::Frame(bytes)) if bytes.first() == Some(&frame::DATA) => initiator
                .finish(&bytes[1..])
                .map_err(|_| ClientError::Untrusted)?,
            Ok(Incoming::Closed(code)) => return Err(ClientError::from_close(code)),
            Ok(Incoming::Frame(_)) => return Err(ClientError::Untrusted),
            Err(_) => return Err(ClientError::Offline),
        };
        let short_code = transport.short_code();
        let (commands, receiver) = mpsc::channel(CHANNEL_MAX_STREAMS * 2);
        let (ended_tx, ended) = watch::channel(None);
        let now = Instant::now();
        let session = Session {
            socket,
            transport,
            assembler: Assembler::default(),
            pending: HashMap::new(),
            next_stream: 1,
            pacer: Pacer::new(limits.bytes_per_minute, now),
        };
        tokio::spawn(async move {
            let error = session.run(receiver).await;
            ended_tx.send_replace(Some(error));
        });
        Ok(Self {
            commands,
            short_code,
            ended,
        })
    }
    /// Six digits the host's session shows too.
    pub fn short_code(&self) -> &str {
        &self.short_code
    }
    pub fn is_open(&self) -> bool {
        self.ended.borrow().is_none() && !self.commands.is_closed()
    }
    /// Sends one request and waits for its response. [`ClientError::NotSent`] is the only
    /// failure after which repeating the request cannot run it twice.
    pub async fn request(
        &self,
        path: &str,
        token: Option<&str>,
        body: Value,
        timeout: Duration,
    ) -> Result<ResponseEnvelope, ClientError> {
        let (reply, answer) = oneshot::channel();
        let request = RequestEnvelope {
            path: path.into(),
            token: token.map(Into::into),
            body,
        };
        self.commands
            .send(Command { request, reply })
            .await
            .map_err(|_| ClientError::NotSent)?;
        match tokio::time::timeout(timeout, answer).await {
            Ok(Ok(result)) => result,
            // The session ended with the command still queued.
            Ok(Err(_)) => Err(ClientError::NotSent),
            Err(_) => Err(ClientError::Timeout),
        }
    }
}

/// Waits for READY, through WAITING while the host is away.
async fn ready(socket: &mut Socket) -> Result<RelayLimits, ClientError> {
    loop {
        match socket::next(socket).await {
            Incoming::Frame(bytes) if bytes.first() == Some(&frame::READY) => {
                return RelayLimits::parse(&bytes[1..]).map_err(|_| ClientError::Unreachable)
            }
            Incoming::Frame(bytes) if bytes == [frame::WAITING] => {}
            Incoming::Frame(_) => return Err(ClientError::Unreachable),
            Incoming::Closed(code) => return Err(ClientError::from_close(code)),
        }
    }
}

type Reply = oneshot::Sender<Result<ResponseEnvelope, ClientError>>;

struct Session {
    socket: Socket,
    transport: Transport,
    assembler: Assembler,
    pending: HashMap<u32, Reply>,
    next_stream: u32,
    pacer: Pacer,
}

impl Session {
    /// Runs until the socket closes or every handle is dropped; returns why it ended.
    async fn run(mut self, mut commands: mpsc::Receiver<Command>) -> ClientError {
        let mut ping = tokio::time::interval(Duration::from_secs(30));
        let mut sweep = tokio::time::interval(Duration::from_secs(1));
        let error = loop {
            let step = tokio::select! {
                incoming = socket::next(&mut self.socket) => match incoming {
                    Incoming::Frame(bytes) => self.frame(&bytes).await,
                    Incoming::Closed(code) => Err(ClientError::from_close(code)),
                },
                command = commands.recv() => match command {
                    Some(command) => self.start(command).await,
                    None => {
                        let _ = self.socket.close(None).await;
                        Err(ClientError::Closed(1000))
                    }
                },
                _ = ping.tick() => self
                    .socket
                    .send(Message::Text(proto::PING.into()))
                    .await
                    .map_err(|_| ClientError::Closed(1006)),
                _ = sweep.tick() => self.abandon().await,
            };
            if let Err(error) = step {
                break error;
            }
        };
        // Requests still queued were never sent; dropping them says so.
        commands.close();
        for (_, reply) in self.pending.drain() {
            let _ = reply.send(Err(error.clone()));
        }
        error
    }
    async fn seal(&mut self, plain: &[u8]) -> Result<(), ClientError> {
        let sealed = self
            .transport
            .encrypt(plain)
            .map_err(|_| ClientError::Closed(1006))?;
        let wait = self.pacer.reserve(sealed.len(), Instant::now());
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
        self.socket
            .send(Message::Binary(proto::client_data(&sealed).into()))
            .await
            .map_err(|_| ClientError::Closed(1006))
    }
    async fn start(&mut self, command: Command) -> Result<(), ClientError> {
        if self.pending.len() >= CHANNEL_MAX_STREAMS {
            let _ = command.reply.send(Err(ClientError::Busy));
            return Ok(());
        }
        let stream = self.next_stream;
        let Ok(frames) = proto::message_frames(channel::REQUEST, stream, &command.request) else {
            let _ = command.reply.send(Err(ClientError::TooLarge));
            return Ok(());
        };
        self.next_stream = self.next_stream.wrapping_add(2);
        self.pending.insert(stream, command.reply);
        for frame in frames {
            self.seal(&frame).await?;
        }
        Ok(())
    }
    /// Tells the host to stop work on requests whose caller gave up.
    async fn abandon(&mut self) -> Result<(), ClientError> {
        let gone: Vec<u32> = self
            .pending
            .iter()
            .filter(|(_, reply)| reply.is_closed())
            .map(|(stream, _)| *stream)
            .collect();
        for stream in gone {
            self.pending.remove(&stream);
            self.assembler.drop_stream(stream);
            self.seal(&proto::reset_frame(stream, "canceled")).await?;
        }
        Ok(())
    }
    async fn frame(&mut self, bytes: &[u8]) -> Result<(), ClientError> {
        let broken = ClientError::Closed(1006);
        if bytes.first() != Some(&frame::DATA) {
            // READY again or a frame from a newer relay: nothing to do.
            return Ok(());
        }
        let frame = self
            .transport
            .decrypt(&bytes[1..])
            .and_then(|plain| proto::decode_channel_frame(&plain))
            .map_err(|_| broken.clone())?;
        let stream = frame.stream;
        match frame.kind {
            channel::PING => self.seal(&proto::control_frame(channel::PONG)).await?,
            channel::PONG => {}
            channel::EVENT => {
                self.assembler.push(frame).map_err(|_| broken)?;
            }
            channel::RESET => {
                self.assembler.drop_stream(stream);
                if let Some(reply) = self.pending.remove(&stream) {
                    let _ = reply.send(Err(ClientError::Reset(proto::reset_code(&frame.body))));
                }
            }
            channel::RESPONSE => {
                if !self.pending.contains_key(&stream) {
                    return Ok(());
                }
                let whole = self.assembler.push(frame).map_err(|error| {
                    if error.0 == "message_too_large" {
                        ClientError::TooLarge
                    } else {
                        broken.clone()
                    }
                })?;
                if let Some(whole) = whole {
                    let parsed = serde_json::from_slice::<ResponseEnvelope>(&whole)
                        .map_err(|_| ClientError::Reset("invalid_message".into()));
                    if let Some(reply) = self.pending.remove(&stream) {
                        let _ = reply.send(parsed);
                    }
                }
            }
            _ => return Err(broken),
        }
        Ok(())
    }
}
