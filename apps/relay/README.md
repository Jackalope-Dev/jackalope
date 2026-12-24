# Jackalope Relay

A Cloudflare Worker that lets a phone, browser or second desktop reach a Jackalope
host with no network setup. The host keeps one outbound WebSocket to its own Durable
Object; clients connect to the same object; the object passes opaque frames between
them. Everything a client and host say travels in a Noise channel keyed to the host's
public key from the pairing link, so the relay sees sizes and timing only. The same
Worker holds the push gateway.

The relay needs no account. A host is identified by a key it generates, and pairing
codes and device tokens are checked by the host inside the encrypted channel exactly
as they are over direct HTTPS.

`packages/contracts/src/relay.ts` is the reference implementation of both ends and of
every byte layout below. `packages/contracts/test/relay-vectors.json` holds known
answers for a native implementation. `crates/jackalope-relay` is that implementation in
Rust, with both ends: the desktop host attaches with it and serves its remote access
routes through the channel, and the phone companion pairs and sends requests with it.
Its unit tests reproduce every vector. The relay runs at `relay.jackalope.dev` and release builds carry that address (see
Using it from the apps).

## Keys and identity

A host generates two keys once and keeps both in protected storage:

| Key | Type | Used for |
| --- | --- | --- |
| Signing key | Ed25519, 32-byte seed | Proves the host to the relay. Names the mailbox. |
| Noise key | X25519, 32-byte private key | Static key of the end-to-end channel. Clients pin its public half. |

`hostId = base64url(SHA-256("jackalope-relay-host-v1" ‖ 0x00 ‖ signingPublicKey)[0..16])`,
22 characters, no padding. All base64url in this protocol is unpadded.

A pairing link carries a `RelayOffer` in its fragment, `#p=<base64url(JSON)>`, so the
page that hosts the link never receives it:

```json
{ "v": 1, "relay": "wss://relay.jackalope.dev", "hostId": "…", "hostKey": "<X25519 public key>",
  "code": "<pairing code>", "name": "Desk", "direct": ["https://…"], "expiresAt": 1800000000000 }
```

`code`, `name`, `direct` and `expiresAt` are optional. The phone companion tries a
direct address first, for three seconds, and uses the relay when the address could not
be reached; a request that may have arrived is never sent a second time.

## Relay sockets

Both sockets are WebSockets that must offer the subprotocol `jackalope.relay.v1`.
Frames are binary; set `binaryType = "arraybuffer"` in a browser.

| Socket | URL | Who |
| --- | --- | --- |
| Attach | `GET /v1/hosts/{hostId}/attach` | The host, one at a time |
| Connect | `GET /v1/hosts/{hostId}/connect` | Each client |

The first byte of a frame is its type. Integers are big-endian.

| Type | Name | Direction | Body |
| --- | --- | --- | --- |
| `0x01` | CHALLENGE | relay → host | `nonce(32)` |
| `0x02` | AUTH | host → relay | `signingPublicKey(32) ‖ signature(64)` |
| `0x03` | READY | relay → host, relay → client | UTF-8 JSON limits |
| `0x04` | WAITING | relay → client | empty |
| `0x10` | OPEN | relay → host | `clientId(u32)` |
| `0x11` | CLOSE | relay → host, host → relay | `clientId(u32) ‖ code(u16)` |
| `0x12` | DATA | host socket | `clientId(u32) ‖ payload` |
| `0x12` | DATA | client socket | `payload` |

The only text frame is the keepalive `ping`, answered `pong` by the runtime without
waking the object. WebSocket protocol pings work too. Any other text frame closes the
socket.

### Host

1. Open the attach socket. The relay sends CHALLENGE.
2. Reply within 10 seconds with AUTH, where `signature` is Ed25519 over
   `"jackalope-relay-attach-v1" ‖ 0x00 ‖ hostId ‖ 0x00 ‖ nonce`. The relay checks the
   signature and that the public key hashes to `hostId`; otherwise it closes with 4401.
3. The relay sends READY with
   `{"maxFrame","maxClients","idleSeconds","sessionSeconds","bytesPerMinute"}`, then
   OPEN for each client that was already waiting.
4. For each OPEN, start a channel session for that `clientId`. DATA carries that
   client's payloads in both directions. CLOSE from the relay means the client is
   gone (`code` is the reason, 1000 when the client simply left). Send CLOSE to drop a
   client; codes 4000 to 4999 reach the client as its close code.
5. Send `ping` or a protocol ping every 30 to 60 seconds so a dead connection is noticed.

A successful attach replaces any earlier host socket (closed with 4409) and closes
every client the earlier socket was serving (4502), so a host starts each attachment
with no sessions. When the socket drops, reconnect with jittered exponential backoff
from 1 to 60 seconds. A host should drop a client that has not completed the
handshake within 10 seconds, or has not presented a valid pairing code or device
token within 30 seconds, because connections count against `maxClients`.

### Client

1. Open the connect socket. The relay answers READY (the host is attached) or WAITING
   (it is not; READY follows when it attaches). Send nothing before READY.
2. After READY, run the channel handshake and then exchange DATA.
3. On any close, reconnect with jittered backoff from 0.5 to 30 seconds and handshake
   again. Sessions are never resumed: a new socket is a new session with new keys.
   Requests that were in flight fail; the caller decides what is safe to repeat, and
   a request that changes something is never resent automatically.

### Close codes

| Code | Meaning |
| --- | --- |
| 4400 | Protocol error: unknown frame, text frame, data before READY |
| 4401 | Host authentication failed or timed out |
| 4403 | The host refused the client |
| 4408 | No frame and no ping for `idleSeconds` |
| 4409 | Another socket attached as this host |
| 4410 | The connection reached `sessionSeconds`; connect again |
| 4413 | Frame larger than `maxFrame` |
| 4429 | The connection overdrew `bytesPerMinute` |
| 4502 | The host disconnected or was replaced |

HTTP failures before the upgrade are `{ "error": code }`: `invalid_host` 400,
`protocol_required` 400, `upgrade_required` 426, `host_busy` 429 (the host already
has `maxClients` clients), `rate_limited` 429 with `retry-after`.

### Limits

| Limit | Default | Setting |
| --- | --- | --- |
| Frame size | 65,540 bytes | fixed |
| Clients per host, connected or waiting | 8 | `MAX_CLIENTS` |
| Idle time before a client is closed | 300 s | `IDLE_SECONDS` |
| Client connection lifetime | 86,400 s | `SESSION_SECONDS` |
| Bytes per minute, per direction, per client connection | 8 MiB | `BYTES_PER_MINUTE` |
| Socket and push requests per address | 30 per minute | `ADDRESS_LIMITER` |
| Client connections per host id | 60 per minute | `HOST_LIMITER` |
| Push requests per host id | 30 per minute | `PUSH_LIMITER` |
| Push devices per host | 16 | `MAX_PUSH_DEVICES` |

The byte allowance is a token bucket that starts full, holds one minute of bytes and
refills continuously. Each frame costs its payload size or 4,096 bytes, whichever is
larger, so a flood of tiny frames is bounded too. The relay does not buffer or drop:
a connection that overdraws is closed. That makes the sender responsible for
backpressure. `relayPacer(bytesPerMinute)` returns how long to wait before each frame
and keeps a quarter of the allowance in reserve; a sender also waits while its own
socket has more than about 1 MiB buffered.

## End-to-end channel

The protocol is **`Noise_NK_25519_AESGCM_SHA256`** from the Noise Protocol Framework,
revision 34, unmodified: X25519, AES-256-GCM with the Noise nonce (four zero bytes,
then the 64-bit counter big-endian), SHA-256 and HMAC-based HKDF. These primitives
exist in WebCrypto on Workers, browsers and Node, and `snow` builds the same protocol
from that name. The client is the initiator and knows the responder's static key
(`hostKey`) in advance.

Prologue: `"jackalope-relay-v1" ‖ 0x00 ‖ hostId`. A handshake for another host id or
protocol version fails.

| Step | Direction | Noise message | Payload |
| --- | --- | --- | --- |
| 1 | client → host | `e, es` | `{"v":1}` |
| 2 | host → client | `e, ee` | `{"v":1}` |

Each message is one DATA payload. Message 1's payload is not forward secret and can
be replayed, so it carries the version only. The host uses a fresh ephemeral key for
every handshake, so a replayed message 1 yields a session nobody can use. After
message 2 both sides split into transport keys; the client sends with the first key
and the host with the second.

Each later DATA payload is exactly one Noise transport message (ciphertext and
16-byte tag, at most 65,535 bytes) with empty associated data and an implicit
per-direction counter starting at 0. The length is the WebSocket message length; a
byte-stream transport would prefix each message with a `u16` length. Because counters
are implicit, a dropped, repeated, reordered or altered message fails to decrypt, and
the receiver must then end the session. There is no rekeying: a session ends with its
socket, the relay closes client connections after `sessionSeconds`, and an
implementation must stop before 2^32 messages on one key.

`relayShortCode(handshakeHash)` gives six digits both ends can show during pairing:
the first four bytes of `SHA-256("jackalope-relay-code-v1" ‖ 0x00 ‖ h)` as a
big-endian integer modulo 1,000,000, zero-padded.

With `snow`:

```rust
let params: snow::params::NoiseParams = "Noise_NK_25519_AESGCM_SHA256".parse()?;
// Host, once per OPEN:
let mut noise = snow::Builder::new(params.clone())
    .local_private_key(&noise_private_key)?
    .prologue(&prologue)?
    .build_responder()?;
// Client:
let mut noise = snow::Builder::new(params)
    .remote_public_key(&host_key)?
    .prologue(&prologue)?
    .build_initiator()?;
// write_message / read_message for the two handshake messages, then
// into_transport_mode() and write_message / read_message per DATA payload.
```

### Channel frames

The plaintext of every transport message is one channel frame:

```
type(u8) ‖ flags(u8) ‖ stream(u32) ‖ body
```

`flags` bit 0 is FIN, the last frame of a message; other bits must be zero. A body is
at most 65,513 bytes. A message is UTF-8 JSON split across consecutive frames of one
stream, at most 4,000,000 bytes in total.

| Type | Name | Direction | Stream | Body |
| --- | --- | --- | --- | --- |
| `0x01` | REQUEST | client → host | odd, new for each request | `{"path","token"?,"body"}` |
| `0x02` | RESPONSE | host → client | the request's | `{"status","body"}` |
| `0x03` | RESET | either | the stream abandoned | `{"error": code}` |
| `0x04` | PING | either | 0 | empty |
| `0x05` | PONG | either | 0 | empty |
| `0x06` | EVENT | host → client | 0 | any JSON value |

A request is what the companion would send over direct HTTPS: `path` is `/api/pair`
or `/api/request`, `body` is that route's JSON body (a `RemoteAction` for
`/api/request`, unchanged), and `token` is the device token it would send as a bearer
credential. The response carries the HTTP status and JSON body the route would have
returned. A host therefore runs one authorization and one handler for both
transports. Stream ids correlate responses with requests; a client has at most eight
requests open, and frames of different streams may interleave. EVENT lets a host tell
clients that something changed so they do not poll.

## Push gateway

A phone gives its host a provider token and a random 32-byte push key inside the
channel. The host registers the token with the gateway and asks it to notify. The
gateway sends one of two fixed texts and never accepts free text; anything specific
travels as `sealPush` ciphertext that only the phone can open.

Every push request is signed by the host:

```
Authorization: Jackalope-Host <signingPublicKey>.<timestamp>.<signature>
```

`timestamp` is milliseconds since the epoch, 13 digits. `signature` is Ed25519 over
the UTF-8 lines `jackalope-relay-request-v1`, the method in upper case, the URL host,
the URL path, the timestamp and the lower-case hex SHA-256 of the body, joined by
`\n`. The public key must hash to the `hostId` in the path, the timestamp must be
within five minutes of the relay's clock, and it must be greater than the timestamp of
the host's previous accepted request, so a host sends these requests one at a time.

| Request | Body | Result |
| --- | --- | --- |
| `PUT /v1/hosts/{hostId}/push/devices/{deviceId}` | `{"platform":"apns"\|"fcm","token","environment"?}` | `{"ok":true}` |
| `DELETE /v1/hosts/{hostId}/push/devices/{deviceId}` | none | `{"ok":true}`; call on unpair |
| `DELETE /v1/hosts/{hostId}/push/devices` | none | `{"ok":true}`; removes every device |
| `GET /v1/hosts/{hostId}/push/devices` | none | `{"devices":[{"deviceId","platform","updatedAt"}]}` |
| `POST /v1/hosts/{hostId}/push/send` | `{"category","devices"?,"sealed"?,"collapseId"?}` | `{"results":[{"deviceId","status"}]}` |

`deviceId` is the host's own name for the phone, 1 to 64 characters of
`A-Z a-z 0-9 _ -`. `category` is `needs-you` ("Work needs you") or `finished`
("Work finished"). `environment` is `production` (default) or `sandbox` for APNs.
`status` is `sent`, `unregistered`, `not_configured` or `failed`. When a provider
reports a token as no longer registered, the gateway deletes it and returns
`unregistered`; the host should ask the phone for a new token at its next connection.

Errors: `host_signature_invalid`, `host_signature_expired` and
`host_signature_replayed` are 401; `invalid_request` 400; `device_limit` 409;
`rate_limited` 429; `push_not_configured` 503 when the provider for a registration, or
every provider for a send, has no credentials. `GET /health` reports which providers
are configured.

Sealed payloads are `0x01 ‖ nonce(12) ‖ AES-256-GCM(key, nonce, JSON)` with
`"jackalope-push-v1"` as associated data, at most 2,048 bytes, sent base64url in
`sealed`. APNs receives an alert with the fixed text, `mutable-content` and the
fields `host` and `sealed`, so a notification service extension can replace the text.
FCM receives a data-only high-priority message with `host`, `category`, `title`,
`body` and `sealed`; without `sealed` it also carries a notification with the fixed
text.

Registrations live in the host object's SQLite storage and nowhere else. Logs record
provider status codes, never tokens or host ids.

## What the relay can and cannot do

It learns each host id, client addresses, when connections happen and how many bytes
move. It can refuse or delay service and close connections. It cannot read or alter
requests, attach as a host without that host's signing key, or complete a handshake
without the host's Noise key. Anyone who knows a host id can open client connections
to it, up to the caps above; those connections are useless without the pairing link's
`hostKey`, and the host drops clients that do not authenticate.

## Development

From the repository root:

```powershell
pnpm install --frozen-lockfile
pnpm --filter @jackalope/relay typecheck
pnpm --filter @jackalope/relay test
pnpm --filter @jackalope/contracts test
pnpm --filter @jackalope/relay dev
```

Tests run in the Workers runtime through the Vitest plugin and cover the handshake
through the relay, forwarding, host authentication, limits, hibernation and the push
gateway with provider calls replaced. They do not contact Apple or Google. After a
deliberate protocol change, regenerate the vectors with
`RELAY_VECTORS=write node --test test/relay.test.mjs` in `packages/contracts` and
update native implementations with them.

## Using it from the apps

The desktop reads the relay address from `plugins.jackalope.relayUrl` in its Tauri
configuration. Release builds use `wss://relay.jackalope.dev` unless
`JACKALOPE_RELAY_URL` names another relay. It must be a `wss://` origin. Debug builds also read `JACKALOPE_RELAY_URL` at startup and accept
`ws://127.0.0.1` or `ws://localhost`. With no address the Devices page has no relay
switch and pairing works as it did. With one, Devices → Reach it from a phone shows
Pair without network setup; it starts on for a computer that had remote access off and
stays off for one already set up until its owner turns it on. The host keeps its relay
keys in the protected record `remote-relay.bin` and connects only while remote access
and the switch are on.

A relay request reaches the same handlers as `/api/pair`, `/api/request` and
`/api/attach`, with the same token checks, pairing attempt limit and body limits, and
no other route. One channel message carries 4,000,000 bytes, so a photo through the
relay is capped below the 6 MB the HTTP route takes. The pairing QR code holds
`jackalope://pair#p=<offer>`, which the companion reads when scanned or pasted; the
scheme is not registered as a link the phone opens.

To check both ends against a local relay, start it on any free port and run the crate's
ignored test alone:

```powershell
pnpm --filter @jackalope/relay exec wrangler dev --port 8799
cd crates/jackalope-relay
$env:RELAY_TEST_URL = 'ws://127.0.0.1:8799'
cargo test --test local_relay -- --ignored --nocapture
```

It attaches a host, pairs a client, compares verification codes, sends small and
multi-megabyte requests, and checks the bad-token, deadline, wrong-key, reconnect and
offline paths. `cargo test --lib` in the same directory runs the vector tests without a
relay.

## Deployment

`wrangler.jsonc` is a local configuration with no route. Deployment uses a private
`wrangler.deploy.jsonc` (ignored by Git) copied from it, with the production name, the
custom domain route and rate limit namespace ids that are unused in the account. The
relay creates no D1, KV or R2 resources; its one Durable Object class is created by
the migration in the configuration. Push needs two secrets, set with
`wrangler secret put --config wrangler.deploy.jsonc`:

| Secret or variable | Value |
| --- | --- |
| `APNS_PRIVATE_KEY` (secret) | Apple's `.p8` token signing key |
| `APNS_KEY_ID`, `APNS_TEAM_ID`, `APNS_TOPIC` (variables) | Key id, team id and the app's bundle id |
| `FCM_SERVICE_ACCOUNT` (secret) | A Firebase service account key file with the messaging role |

Without them the relay works and push answers `push_not_configured`. Set
`ENVIRONMENT` to anything but `local` so requests without an edge address are
refused. Deploying, creating the domain and setting secrets need the repository
owner's approval.

## Cost

From Cloudflare's published prices for the Workers Paid plan:

| Item | Included each month | Price beyond that |
| --- | --- | --- |
| Account minimum | | $5.00 |
| Worker requests | 10 million | $0.30 per million |
| Durable Object requests | 1 million | $0.15 per million |
| Durable Object duration | 400,000 GB-s | $12.50 per million GB-s |
| SQLite rows written | 50 million | $1.00 per million |

The rules that matter here: opening a WebSocket is one Worker request and one Durable
Object request; each message arriving at the object counts as one twentieth of a
request; messages the object sends, protocol pings and automatic `pong` replies are
free; duration is billed at 128 MB for the time the object is running, and an object
that is hibernating, or idle and able to hibernate, is not billed. Workers and
Durable Objects have no data transfer charge. A frame crossing the relay is one
arriving message, whichever way it travels.

**Idle paired host, one month.** The host stays attached, sends pings and no client
connects. Assume it reconnects once a day:

| Item | Arithmetic | Cost |
| --- | --- | --- |
| Worker requests | 30 × $0.30 / 1,000,000 | $0.000009 |
| Object requests | (30 connects + 30 alarms + 30 AUTH frames / 20) × $0.15 / 1,000,000 | $0.000009 |
| Duration | 90 wake-ups × 0.01 s × 0.128 GB × $12.50 / 1,000,000 | $0.0000014 |
| Rows written | 60 alarm writes × $1.00 / 1,000,000 | $0.00006 |
| **Total** | | **about $0.0001** |

A laptop that sleeps and reconnects every hour is 24 times that, about $0.002 a month.

**Active hour, typical.** One phone, one request and response every five seconds, each
a single frame:

| Item | Arithmetic | Cost |
| --- | --- | --- |
| Object requests | 720 × 2 frames / 20 = 72; 72 × $0.15 / 1,000,000 | $0.000011 |
| Duration | 1,440 wake-ups × 0.01 s × 0.128 GB = 1.84 GB-s; × $12.50 / 1,000,000 | $0.000023 |
| **Total** | | **about $0.00004** |

**Active hour, continuous.** Frames arrive so often that the object never sleeps, at
ten a second in each direction:

| Item | Arithmetic | Cost |
| --- | --- | --- |
| Object requests | 72,000 frames / 20 = 3,600; × $0.15 / 1,000,000 | $0.00054 |
| Duration | 3,600 s × 0.128 GB = 460.8 GB-s; × $12.50 / 1,000,000 | $0.00576 |
| **Total** | | **about $0.0063** |

A person who uses the phone two hours a day at the typical rate costs about $0.003 a
month, and about $0.38 if every one of those hours were continuous. The included
400,000 GB-s cover roughly 868 continuous object-hours a month before duration costs
anything.

**Worst case for one host id.** Eight clients each sending and receiving the largest
number of frames the allowance permits (8 MiB / 4,096 = 2,048 a minute per direction):
16 × 2,048 × 1,440 = 47.2 million frames a day, which is 2.36 million requests
($0.35) plus a full day of duration (11,059 GB-s, $0.14): about $0.49 a day. The
per-address connection limit is the brake on how many such hosts one sender can
create; lower `BYTES_PER_MINUTE` and `MAX_CLIENTS` if abuse appears. These figures are
arithmetic on published prices with assumed traffic, not measurements.

**Free allowance and paid boundary.** The relay and generic or sealed push fit a free
tier at the default limits: a typical user costs well under a cent a month, so the
plan minimum is the only real cost until tens of thousands of people use it daily. A
paid tier starts where cost follows stored data or always-on compute instead of
connections: synced settings and history readable while the desktop is off, a hosted
coordinator, hosted computers, and raised relay limits (more clients per host, a
larger byte allowance for file or terminal streaming).
