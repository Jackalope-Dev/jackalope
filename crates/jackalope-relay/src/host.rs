//! The host end: one outbound socket attached to the relay, kept up with backoff, serving
//! each relay client's requests through the handler the caller supplies. The handler is
//! where authorization lives; this module only enforces the session rules around it.

use crate::{
    noise::{self, Transport},
    proto::{
        self, channel, close, frame, Assembler, HostKeys, Pacer, RelayLimits, RequestEnvelope,
        ResponseEnvelope, CHANNEL_MAX_STREAMS,
    },
    socket::{self, ConnectError, Incoming, Socket},
};
use futures_util::SinkExt as _;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    future::Future,
    pin::Pin,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, watch, Notify, Semaphore};
use tokio_tungstenite::tungstenite::Message;

/// One decrypted request from a relay client. Holds a credential: no `Debug`.
pub struct HostRequest {
    pub client_id: u32,
    /// The six digits this client's session shows, for pairing confirmation.
    pub short_code: String,
    pub path: String,
    pub token: Option<String>,
    pub body: Value,
}
/// What a request proved about the client, for the session deadlines and limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A valid device token or pairing code was presented.
    Authenticated,
    /// A token or pairing code was presented and refused.
    Rejected,
    Neutral,
}
pub struct HostReply {
    pub status: u16,
    pub body: Value,
    pub outcome: Outcome,
}
pub type Handler =
    Arc<dyn Fn(HostRequest) -> Pin<Box<dyn Future<Output = HostReply> + Send>> + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostState {
    Connecting,
    Connected,
    /// The socket dropped and another attempt is scheduled; `reason` is safe to show.
    Reconnecting {
        reason: String,
    },
    Stopped,
}

#[derive(Clone)]
pub struct HostOptions {
    pub relay: String,
    pub keys: Arc<HostKeys>,
    /// A client that has not completed the handshake by then is dropped.
    pub handshake_timeout: Duration,
    /// A client that has not presented a valid pairing code or token by then is dropped.
    pub auth_timeout: Duration,
    pub max_clients: usize,
    /// Requests being handled at once, across every client.
    pub max_requests: usize,
    /// Refused tokens or pairing codes before a client is dropped.
    pub max_rejections: u32,
}
impl HostOptions {
    pub fn new(relay: impl Into<String>, keys: Arc<HostKeys>) -> Self {
        Self {
            relay: relay.into(),
            keys,
            handshake_timeout: Duration::from_secs(10),
            auth_timeout: Duration::from_secs(30),
            max_clients: 8,
            max_requests: 16,
            max_rejections: 5,
        }
    }
}

/// Stops the attachment when dropped.
pub struct HostControl {
    state: watch::Receiver<HostState>,
    stop: watch::Sender<bool>,
    kick: Arc<Notify>,
}
impl HostControl {
    pub fn state(&self) -> HostState {
        self.state.borrow().clone()
    }
    pub fn subscribe(&self) -> watch::Receiver<HostState> {
        self.state.clone()
    }
    /// Drops the current socket and attaches again at once, for example after the
    /// computer wakes.
    pub fn reconnect(&self) {
        self.kick.notify_one();
    }
    pub fn stop(&self) {
        let _ = self.stop.send(true);
    }
}
impl Drop for HostControl {
    fn drop(&mut self) {
        self.stop();
    }
}

/// An attachment and the future that runs it; spawn the future on a Tokio runtime.
/// Nothing is sent to the relay until it is polled, or after it is stopped.
pub fn host(
    options: HostOptions,
    handler: Handler,
) -> (HostControl, impl Future<Output = ()> + Send + 'static) {
    let (state_tx, state) = watch::channel(HostState::Connecting);
    let (stop, stopped) = watch::channel(false);
    let kick = Arc::new(Notify::new());
    let control = HostControl {
        state,
        stop,
        kick: kick.clone(),
    };
    (control, run(options, handler, state_tx, stopped, kick))
}

const BACKOFF_MIN: Duration = Duration::from_secs(1);
const BACKOFF_MAX: Duration = Duration::from_secs(60);

/// Between half and all of `ceiling`, so hosts that dropped together spread out.
fn jittered(ceiling: Duration) -> Duration {
    let mut byte = [128u8];
    let _ = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut byte);
    ceiling.mul_f64(0.5 + f64::from(byte[0]) / 510.0)
}

async fn run(
    options: HostOptions,
    handler: Handler,
    state: watch::Sender<HostState>,
    mut stopped: watch::Receiver<bool>,
    kick: Arc<Notify>,
) {
    let mut backoff = BACKOFF_MIN;
    loop {
        if *stopped.borrow() {
            break;
        }
        let mut attached = false;
        let ended = tokio::select! {
            ended = attach(&options, &handler, &state, &mut attached) => ended,
            _ = kick.notified() => Ended { reason: "Reconnecting.", replaced: false, kicked: true },
            _ = stopped.changed() => break,
        };
        if attached {
            backoff = BACKOFF_MIN;
        }
        // Two copies with one identity would otherwise replace each other in a loop.
        let wait = if ended.kicked {
            Duration::ZERO
        } else if ended.replaced {
            BACKOFF_MAX
        } else {
            jittered(backoff)
        };
        backoff = (backoff * 2).min(BACKOFF_MAX);
        state.send_replace(HostState::Reconnecting {
            reason: ended.reason.into(),
        });
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = kick.notified() => {}
            _ = stopped.changed() => break,
        }
    }
    state.send_replace(HostState::Stopped);
}

struct Ended {
    reason: &'static str,
    replaced: bool,
    kicked: bool,
}
fn ended(reason: &'static str) -> Ended {
    Ended {
        reason,
        replaced: false,
        kicked: false,
    }
}
fn closed(code: u16) -> Ended {
    match code {
        close::REPLACED => Ended {
            reason: "Another copy of Jackalope connected as this computer.",
            replaced: true,
            kicked: false,
        },
        close::AUTH_FAILED => ended("The relay refused this computer's identity."),
        _ => ended("The relay connection dropped."),
    }
}

struct Session {
    serial: u64,
    opened: Instant,
    transport: Option<Transport>,
    assembler: Assembler,
    active: HashSet<u32>,
    authenticated: bool,
    rejections: u32,
    queue: VecDeque<Vec<u8>>,
    pacer: Pacer,
    ready_at: Instant,
}

struct Done {
    client_id: u32,
    serial: u64,
    stream: u32,
    reply: HostReply,
}

struct Attachment<'a> {
    socket: Socket,
    options: &'a HostOptions,
    handler: &'a Handler,
    limits: RelayLimits,
    clients: HashMap<u32, Session>,
    serial: u64,
    permits: Arc<Semaphore>,
    done: mpsc::Sender<Done>,
}

async fn attach(
    options: &HostOptions,
    handler: &Handler,
    state: &watch::Sender<HostState>,
    attached: &mut bool,
) -> Ended {
    let Ok(url) = proto::attach_url(&options.relay, options.keys.host_id()) else {
        return ended("The relay address is not valid.");
    };
    let step = Duration::from_secs(15);
    let mut socket = match tokio::time::timeout(step, socket::connect(&url)).await {
        Ok(Ok(socket)) => socket,
        Ok(Err(ConnectError::Http(429))) => return ended("The relay is busy."),
        _ => return ended("The relay could not be reached."),
    };
    let limits = match tokio::time::timeout(step, authenticate(&mut socket, &options.keys)).await {
        Ok(Ok(limits)) => limits,
        Ok(Err(failure)) => return failure,
        Err(_) => return ended("The relay did not answer."),
    };
    *attached = true;
    state.send_replace(HostState::Connected);
    let (done, mut finished) = mpsc::channel(64);
    let mut attachment = Attachment {
        socket,
        options,
        handler,
        limits,
        clients: HashMap::new(),
        serial: 0,
        permits: Arc::new(Semaphore::new(options.max_requests)),
        done,
    };
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    let mut ping = tokio::time::interval(Duration::from_secs(30));
    let mut heard = Instant::now();
    loop {
        let step = tokio::select! {
            incoming = socket::next(&mut attachment.socket) => {
                heard = Instant::now();
                match incoming {
                    Incoming::Frame(bytes) => attachment.frame(&bytes).await,
                    Incoming::Closed(code) => return closed(code),
                }
            }
            Some(done) = finished.recv() => attachment.finish(done).await,
            _ = tick.tick() => attachment.sweep().await,
            _ = ping.tick() => {
                // Pongs arrive every 30 seconds on a live socket.
                if heard.elapsed() > Duration::from_secs(100) {
                    return ended("The relay stopped answering.");
                }
                attachment.send(Message::Text(proto::PING.into())).await
            }
        };
        if step.is_err() {
            return ended("The relay connection dropped.");
        }
    }
}

async fn authenticate(socket: &mut Socket, keys: &HostKeys) -> Result<RelayLimits, Ended> {
    let failed = || ended("The relay did not complete sign-in.");
    let challenge = match socket::next(socket).await {
        Incoming::Frame(bytes) if bytes.len() == 33 && bytes[0] == frame::CHALLENGE => bytes,
        Incoming::Closed(code) => return Err(closed(code)),
        Incoming::Frame(_) => return Err(failed()),
    };
    let auth = keys.auth_frame(&challenge[1..]).map_err(|_| failed())?;
    socket
        .send(Message::Binary(auth.into()))
        .await
        .map_err(|_| failed())?;
    match socket::next(socket).await {
        Incoming::Frame(bytes) if bytes.first() == Some(&frame::READY) => {
            RelayLimits::parse(&bytes[1..]).map_err(|_| failed())
        }
        Incoming::Closed(code) => Err(closed(code)),
        Incoming::Frame(_) => Err(failed()),
    }
}

/// A socket failure; the attachment ends and reconnects.
struct Dropped;
type Step = Result<(), Dropped>;

impl Attachment<'_> {
    async fn send(&mut self, message: Message) -> Step {
        self.socket.send(message).await.map_err(|_| Dropped)
    }
    async fn refuse(&mut self, client_id: u32) -> Step {
        self.clients.remove(&client_id);
        let frame = proto::host_close(client_id, close::REFUSED);
        self.send(Message::Binary(frame.into())).await
    }
    async fn frame(&mut self, bytes: &[u8]) -> Step {
        let id = |bytes: &[u8]| u32::from_be_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
        match bytes.first().copied() {
            Some(frame::OPEN) if bytes.len() == 5 => {
                let client_id = id(bytes);
                if self.clients.len() >= self.options.max_clients {
                    return self.refuse(client_id).await;
                }
                self.serial += 1;
                let now = Instant::now();
                self.clients.insert(
                    client_id,
                    Session {
                        serial: self.serial,
                        opened: now,
                        transport: None,
                        assembler: Assembler::default(),
                        active: HashSet::new(),
                        authenticated: false,
                        rejections: 0,
                        queue: VecDeque::new(),
                        pacer: Pacer::new(self.limits.bytes_per_minute, now),
                        ready_at: now,
                    },
                );
                Ok(())
            }
            Some(frame::CLOSE) if bytes.len() == 7 => {
                self.clients.remove(&id(bytes));
                Ok(())
            }
            Some(frame::DATA) if bytes.len() > 5 => {
                let client_id = id(bytes);
                if self.data(client_id, &bytes[5..]).await?.is_none() {
                    return self.refuse(client_id).await;
                }
                self.flush(client_id).await
            }
            // An unknown frame from a newer relay is not a reason to drop every client.
            _ => Ok(()),
        }
    }
    /// One payload from a client. `None` means the session broke and the client goes.
    async fn data(&mut self, client_id: u32, payload: &[u8]) -> Result<Option<()>, Dropped> {
        let Some(session) = self.clients.get_mut(&client_id) else {
            return Ok(Some(()));
        };
        let Some(transport) = session.transport.as_mut() else {
            let keys = &self.options.keys;
            let Ok((reply, transport)) =
                noise::respond(keys.host_id(), keys.noise_private_key(), payload)
            else {
                return Ok(None);
            };
            session.transport = Some(transport);
            let frame = proto::host_data(client_id, &reply);
            self.send(Message::Binary(frame.into())).await?;
            return Ok(Some(()));
        };
        let Ok(frame) = transport
            .decrypt(payload)
            .and_then(|plain| proto::decode_channel_frame(&plain))
        else {
            return Ok(None);
        };
        let short_code = transport.short_code();
        let stream = frame.stream;
        match frame.kind {
            channel::PING => session.queue.push_back(proto::control_frame(channel::PONG)),
            channel::PONG => {}
            channel::RESET => session.assembler.drop_stream(stream),
            channel::REQUEST => {
                if stream % 2 != 1 || session.active.contains(&stream) {
                    return Ok(None);
                }
                let Ok(message) = session.assembler.push(frame) else {
                    return Ok(None);
                };
                let Some(message) = message else {
                    return Ok(Some(()));
                };
                let refusal = if session.active.len() >= CHANNEL_MAX_STREAMS {
                    Some("too_many_streams")
                } else {
                    None
                };
                let envelope = serde_json::from_slice::<RequestEnvelope>(&message);
                let permit = self.permits.clone().try_acquire_owned();
                match (refusal, envelope, permit) {
                    (Some(code), _, _) => session.queue.push_back(proto::reset_frame(stream, code)),
                    (None, Err(_), _) => session
                        .queue
                        .push_back(proto::reset_frame(stream, "invalid_request")),
                    (None, Ok(_), Err(_)) => session
                        .queue
                        .push_back(proto::reset_frame(stream, "host_busy")),
                    (None, Ok(envelope), Ok(permit)) => {
                        session.active.insert(stream);
                        let serial = session.serial;
                        let work = (self.handler)(HostRequest {
                            client_id,
                            short_code,
                            path: envelope.path,
                            token: envelope.token,
                            body: envelope.body,
                        });
                        let done = self.done.clone();
                        tokio::spawn(async move {
                            let reply = work.await;
                            drop(permit);
                            let _ = done
                                .send(Done {
                                    client_id,
                                    serial,
                                    stream,
                                    reply,
                                })
                                .await;
                        });
                    }
                }
            }
            _ => return Ok(None),
        }
        Ok(Some(()))
    }
    async fn finish(&mut self, done: Done) -> Step {
        let Some(session) = self
            .clients
            .get_mut(&done.client_id)
            .filter(|session| session.serial == done.serial)
        else {
            return Ok(());
        };
        session.active.remove(&done.stream);
        match done.reply.outcome {
            Outcome::Authenticated => session.authenticated = true,
            Outcome::Rejected => session.rejections += 1,
            Outcome::Neutral => {}
        }
        let response = ResponseEnvelope {
            status: done.reply.status,
            body: done.reply.body,
        };
        match proto::message_frames(channel::RESPONSE, done.stream, &response) {
            Ok(frames) => session.queue.extend(frames),
            Err(error) => session
                .queue
                .push_back(proto::reset_frame(done.stream, error.0)),
        }
        let locked_out = session.rejections >= self.options.max_rejections;
        self.flush(done.client_id).await?;
        if locked_out {
            return self.refuse(done.client_id).await;
        }
        Ok(())
    }
    /// Seals and sends what a client has queued, as far as its byte allowance permits.
    async fn flush(&mut self, client_id: u32) -> Step {
        loop {
            let Some(session) = self.clients.get_mut(&client_id) else {
                return Ok(());
            };
            let now = Instant::now();
            if now < session.ready_at {
                return Ok(());
            }
            let (Some(frame), Some(transport)) =
                (session.queue.pop_front(), session.transport.as_mut())
            else {
                return Ok(());
            };
            let Ok(sealed) = transport.encrypt(&frame) else {
                return self.refuse(client_id).await;
            };
            session.ready_at = now + session.pacer.reserve(sealed.len(), now);
            let frame = proto::host_data(client_id, &sealed);
            self.send(Message::Binary(frame.into())).await?;
        }
    }
    /// Drops clients past their deadlines and resumes paced sends.
    async fn sweep(&mut self) -> Step {
        let now = Instant::now();
        let options = self.options;
        let overdue: Vec<u32> = self
            .clients
            .iter()
            .filter(|(_, session)| {
                let age = now.saturating_duration_since(session.opened);
                (session.transport.is_none() && age > options.handshake_timeout)
                    || (!session.authenticated && age > options.auth_timeout)
            })
            .map(|(id, _)| *id)
            .collect();
        for client_id in overdue {
            self.refuse(client_id).await?;
        }
        let waiting: Vec<u32> = self
            .clients
            .iter()
            .filter(|(_, session)| !session.queue.is_empty())
            .map(|(id, _)| *id)
            .collect();
        for client_id in waiting {
            self.flush(client_id).await?;
        }
        Ok(())
    }
}
