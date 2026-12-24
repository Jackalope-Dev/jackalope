/**
 * The Jackalope relay contract: how a companion reaches a desktop host through
 * the blind relay (`apps/relay`), and the end-to-end channel both ends run above
 * it. Everything here uses WebCrypto only, so it runs in Workers, browsers and
 * Node, and it is the reference a native implementation is checked against
 * (`test/relay-vectors.json`). `apps/relay/README.md` is the prose specification.
 *
 * Layers, outermost first:
 * 1. Relay frames (`RELAY_FRAME`): what the relay reads. A type byte, a client
 *    id on the host's socket, then an opaque payload.
 * 2. Noise `Noise_NK_25519_AESGCM_SHA256`: the client knows the host's static
 *    X25519 key from the pairing link. Two handshake messages, then one Noise
 *    transport message per relay DATA payload.
 * 3. Channel frames (`CHANNEL_FRAME`): the plaintext of each transport message.
 *    Requests and responses are JSON envelopes correlated by stream id.
 */

export type Bytes = Uint8Array<ArrayBuffer>;

/** `snow` builds this pattern as-is: `Builder::new("Noise_NK_25519_AESGCM_SHA256".parse()?)`. */
export const RELAY_NOISE_PROTOCOL = 'Noise_NK_25519_AESGCM_SHA256';
/** Required `Sec-WebSocket-Protocol` on both relay sockets. */
export const RELAY_SUBPROTOCOL = 'jackalope.relay.v1';
/** Text keepalive either side may send to the relay; it answers `pong` without waking the host's object. */
export const RELAY_PING = 'ping';
export const RELAY_PONG = 'pong';

/** Largest Noise message, a limit of the Noise framework. */
export const NOISE_MAX_MESSAGE = 65535;
const TAG = 16;
/** Largest relay frame: type, client id, one Noise message. */
export const RELAY_MAX_FRAME = 5 + NOISE_MAX_MESSAGE;
/** Every frame counts as at least this many bytes against `bytesPerMinute`, so small frames are bounded too. */
export const RELAY_FRAME_FLOOR = 4096;
/** Channel frame header: type, flags, stream id. */
export const CHANNEL_HEADER = 6;
/** Largest channel frame body. */
export const CHANNEL_MAX_CHUNK = NOISE_MAX_MESSAGE - TAG - CHANNEL_HEADER;
/** Largest reassembled request or response, matching the direct HTTPS response limit. */
export const CHANNEL_MAX_MESSAGE = 4_000_000;
/** Requests one client may have open at once. */
export const CHANNEL_MAX_STREAMS = 8;
/** A transport key is retired before this many messages; the session lifetime ends it far earlier. */
export const NOISE_MAX_MESSAGES = 2 ** 32;

/** First byte of every binary relay frame. */
export const RELAY_FRAME = {
  /** relay → host: `nonce(32)`. */
  challenge: 0x01,
  /** host → relay: `signingPublicKey(32) ‖ signature(64)`. */
  auth: 0x02,
  /** relay → host or client: UTF-8 JSON `RelayLimits`. The socket may now carry data. */
  ready: 0x03,
  /** relay → client: the host is not attached; READY follows when it attaches. */
  waiting: 0x04,
  /** relay → host: `clientId(u32)`. A client connected and expects a handshake. */
  open: 0x10,
  /** relay → host: the client left. host → relay: drop the client. `clientId(u32) ‖ code(u16)`. */
  close: 0x11,
  /** On the host's socket `clientId(u32) ‖ payload`; on a client's socket `payload`. */
  data: 0x12,
} as const;

/** WebSocket close codes the relay and the two ends use. */
export const RELAY_CLOSE = {
  protocolError: 4400,
  authFailed: 4401,
  /** The host refused the client, for example after a failed handshake. */
  refused: 4403,
  idle: 4408,
  /** A newer socket attached for the same host. */
  replaced: 4409,
  /** The session lifetime ended; connect and handshake again. */
  expired: 4410,
  frameTooLarge: 4413,
  /** The byte allowance for the connection ran out. */
  budget: 4429,
  hostDisconnected: 4502,
} as const;

/** Limits the relay announces in READY. Senders pace themselves against `bytesPerMinute`. */
export interface RelayLimits {
  maxFrame: number;
  /** Bytes per minute, per direction, for one client connection. */
  bytesPerMinute: number;
  idleSeconds: number;
  sessionSeconds: number;
  /** Present on the host's socket. */
  maxClients?: number;
}

/** First byte of every channel frame (the plaintext of a Noise transport message). */
export const CHANNEL_FRAME = {
  /** client → host: a chunk of a `RelayRequestEnvelope`. */
  request: 0x01,
  /** host → client: a chunk of a `RelayResponseEnvelope`. */
  response: 0x02,
  /** Either way: abandon the stream. Body is `{"error": code}`. */
  reset: 0x03,
  ping: 0x04,
  pong: 0x05,
  /** host → client, stream 0: one JSON value, unsolicited. */
  event: 0x06,
} as const;
/** Flags bit: the last chunk of the message on this stream. */
export const CHANNEL_FIN = 0x01;

export class RelayError extends Error {
  readonly code: string;
  constructor(code: string) {
    super(code);
    this.name = 'RelayError';
    this.code = code;
  }
}

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: false });
const EMPTY: Bytes = new Uint8Array(0);

export function concatBytes(...parts: Uint8Array[]): Bytes {
  const out = new Uint8Array(parts.reduce((size, part) => size + part.byteLength, 0));
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.byteLength;
  }
  return out;
}
function utf8(text: string): Bytes {
  return concatBytes(encoder.encode(text));
}
function owned(bytes: Uint8Array): Bytes {
  return concatBytes(bytes);
}
export function toHex(bytes: Uint8Array) {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}
export function fromHex(text: string): Bytes {
  if (!/^(?:[0-9a-f]{2})*$/i.test(text)) throw new RelayError('invalid_encoding');
  const out = new Uint8Array(text.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = Number.parseInt(text.slice(i * 2, i * 2 + 2), 16);
  return out;
}
/** Unpadded base64url, the only text encoding of bytes in this protocol. */
export function toBase64Url(bytes: Uint8Array) {
  let binary = '';
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
}
export function fromBase64Url(text: string): Bytes {
  if (!/^[A-Za-z0-9_-]*$/.test(text) || text.length % 4 === 1)
    throw new RelayError('invalid_encoding');
  const binary = atob(text.replaceAll('-', '+').replaceAll('_', '/'));
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < out.length; i++) out[i] = binary.charCodeAt(i);
  return out;
}
function randomBytes(length: number): Bytes {
  return crypto.getRandomValues(new Uint8Array(length));
}
async function sha256(...parts: Uint8Array[]): Promise<Bytes> {
  return new Uint8Array(await crypto.subtle.digest('SHA-256', concatBytes(...parts)));
}
async function hmac(key: Uint8Array, data: Uint8Array): Promise<Bytes> {
  const imported = await crypto.subtle.importKey(
    'raw',
    owned(key),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign'],
  );
  return new Uint8Array(await crypto.subtle.sign('HMAC', imported, owned(data)));
}
function u32(value: number): Bytes {
  const out = new Uint8Array(4);
  new DataView(out.buffer).setUint32(0, value);
  return out;
}
function readU32(bytes: Uint8Array, offset: number) {
  return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength).getUint32(offset);
}

// Keys. Private keys are the 32-byte seeds that x25519-dalek `StaticSecret` and
// ed25519-dalek `SigningKey` take; WebCrypto only imports them wrapped in PKCS#8.
const X25519_PKCS8 = fromHex('302e020100300506032b656e04220420');
const ED25519_PKCS8 = fromHex('302e020100300506032b657004220420');

async function importPrivate(name: 'X25519' | 'Ed25519', seed: Uint8Array) {
  if (seed.byteLength !== 32) throw new RelayError('invalid_key');
  return crypto.subtle.importKey(
    'pkcs8',
    concatBytes(name === 'X25519' ? X25519_PKCS8 : ED25519_PKCS8, seed),
    { name },
    true,
    name === 'X25519' ? ['deriveBits'] : ['sign'],
  );
}
async function publicOf(key: CryptoKey): Promise<Bytes> {
  const jwk = (await crypto.subtle.exportKey('jwk', key)) as JsonWebKey;
  if (!jwk.x) throw new RelayError('invalid_key');
  return fromBase64Url(jwk.x);
}
async function dh(secret: CryptoKey, remote: Uint8Array): Promise<Bytes> {
  if (remote.byteLength !== 32) throw new RelayError('invalid_key');
  let shared: Bytes;
  try {
    const key = await crypto.subtle.importKey('raw', owned(remote), { name: 'X25519' }, true, []);
    // Named first so the Workers and DOM typings, which spell this field differently, both accept it.
    const algorithm = { name: 'X25519', public: key };
    shared = new Uint8Array(await crypto.subtle.deriveBits(algorithm, secret, 256));
  } catch {
    throw new RelayError('invalid_key');
  }
  if (shared.every((byte) => byte === 0)) throw new RelayError('invalid_key');
  return shared;
}

/** The X25519 public key for a 32-byte private key. */
export async function x25519PublicKey(privateKey: Uint8Array) {
  return publicOf(await importPrivate('X25519', privateKey));
}
/** The Ed25519 public key for a 32-byte seed. */
export async function ed25519PublicKey(seed: Uint8Array) {
  return publicOf(await importPrivate('Ed25519', seed));
}
async function ed25519Sign(seed: Uint8Array, message: Uint8Array): Promise<Bytes> {
  const key = await importPrivate('Ed25519', seed);
  return new Uint8Array(await crypto.subtle.sign('Ed25519', key, owned(message)));
}
async function ed25519Verify(publicKey: Uint8Array, signature: Uint8Array, message: Uint8Array) {
  if (publicKey.byteLength !== 32 || signature.byteLength !== 64) return false;
  try {
    const key = await crypto.subtle.importKey('raw', owned(publicKey), { name: 'Ed25519' }, false, [
      'verify',
    ]);
    return await crypto.subtle.verify('Ed25519', key, owned(signature), owned(message));
  } catch {
    return false;
  }
}

/**
 * A host's two long-lived keys. `signing` (Ed25519) proves the host to the relay
 * and names its mailbox; `noise` (X25519) is the static key clients pin from the
 * pairing link. Both stay in the host's protected storage.
 */
export interface RelayHostKeys {
  signing: { publicKey: Bytes; privateKey: Bytes };
  noise: { publicKey: Bytes; privateKey: Bytes };
}
export async function generateRelayHostKeys(): Promise<RelayHostKeys> {
  const signing = randomBytes(32);
  const noise = randomBytes(32);
  return {
    signing: { publicKey: await ed25519PublicKey(signing), privateKey: signing },
    noise: { publicKey: await x25519PublicKey(noise), privateKey: noise },
  };
}

export const RELAY_HOST_ID = /^[A-Za-z0-9_-]{22}$/;
export function isRelayHostId(value: unknown): value is string {
  return typeof value === 'string' && RELAY_HOST_ID.test(value);
}
/** `base64url(SHA-256("jackalope-relay-host-v1" ‖ 0x00 ‖ signingPublicKey)[0..16])`: 22 characters. */
export async function relayHostId(signingPublicKey: Uint8Array) {
  if (signingPublicKey.byteLength !== 32) throw new RelayError('invalid_key');
  const digest = await sha256(utf8('jackalope-relay-host-v1\0'), signingPublicKey);
  return toBase64Url(digest.subarray(0, 16));
}

function relayBase(relay: string) {
  const url = new URL(relay);
  const local = url.hostname === 'localhost' || url.hostname === '127.0.0.1';
  if (url.protocol !== 'wss:' && !(local && url.protocol === 'ws:'))
    throw new RelayError('invalid_relay');
  return `${url.protocol}//${url.host}`;
}
/** The socket a host keeps open. */
export function relayAttachUrl(relay: string, hostId: string) {
  return `${relayBase(relay)}/v1/hosts/${hostId}/attach`;
}
/** The socket a client opens. */
export function relayConnectUrl(relay: string, hostId: string) {
  return `${relayBase(relay)}/v1/hosts/${hostId}/connect`;
}

/**
 * What a pairing link's fragment carries (`#p=<encodeRelayOffer>`), so it never
 * reaches the server that hosts the link page.
 */
export interface RelayOffer {
  v: 1;
  /** Relay origin, `wss://…`. */
  relay: string;
  hostId: string;
  /** The host's static X25519 public key, base64url. */
  hostKey: string;
  /** Single-use pairing code, redeemed inside the encrypted channel. */
  code?: string;
  /** Host name to show before the first connection. */
  name?: string;
  /** Direct `https://` addresses to race against the relay. */
  direct?: string[];
  /** Milliseconds since the epoch after which the code is no longer valid. */
  expiresAt?: number;
}
export function encodeRelayOffer(offer: RelayOffer) {
  return toBase64Url(utf8(JSON.stringify(checkedOffer(offer))));
}
/** Accepts the bare value, `p=<value>` or a whole fragment or link containing it. */
export function decodeRelayOffer(text: string): RelayOffer {
  const value = /(?:^|[#&?])p=([A-Za-z0-9_-]+)/.exec(text)?.[1] ?? text;
  let parsed: unknown;
  try {
    parsed = JSON.parse(decoder.decode(fromBase64Url(value)));
  } catch {
    throw new RelayError('invalid_offer');
  }
  return checkedOffer(parsed);
}
function checkedOffer(value: unknown): RelayOffer {
  const offer = value as Partial<RelayOffer> | null;
  const text = (field: unknown, max: number) =>
    field === undefined || (typeof field === 'string' && field.length <= max);
  try {
    if (
      !offer ||
      typeof offer !== 'object' ||
      offer.v !== 1 ||
      typeof offer.relay !== 'string' ||
      !relayBase(offer.relay) ||
      !isRelayHostId(offer.hostId) ||
      typeof offer.hostKey !== 'string' ||
      fromBase64Url(offer.hostKey).byteLength !== 32 ||
      !text(offer.code, 128) ||
      !text(offer.name, 120) ||
      (offer.expiresAt !== undefined && !Number.isSafeInteger(offer.expiresAt)) ||
      (offer.direct !== undefined &&
        (!Array.isArray(offer.direct) ||
          offer.direct.length > 8 ||
          !offer.direct.every((entry) => typeof entry === 'string' && entry.length <= 300)))
    )
      throw new RelayError('invalid_offer');
  } catch {
    throw new RelayError('invalid_offer');
  }
  const { v, relay, hostId, hostKey, code, name, direct, expiresAt } = offer;
  return JSON.parse(JSON.stringify({ v, relay, hostId, hostKey, code, name, direct, expiresAt }));
}

// Host authentication to the relay.

function attachMessage(hostId: string, nonce: Uint8Array) {
  return concatBytes(utf8(`jackalope-relay-attach-v1\0${hostId}\0`), nonce);
}
/** The AUTH frame answering a CHALLENGE: proves the host holds the signing key behind `hostId`. */
export async function relayAuthFrame(signingPrivateKey: Uint8Array, nonce: Uint8Array) {
  const publicKey = await ed25519PublicKey(signingPrivateKey);
  const signature = await ed25519Sign(
    signingPrivateKey,
    attachMessage(await relayHostId(publicKey), nonce),
  );
  return concatBytes(Uint8Array.of(RELAY_FRAME.auth), publicKey, signature);
}
/** Relay side: whether an AUTH frame answers `nonce` for `hostId`. */
export async function verifyRelayAuthFrame(frame: Uint8Array, hostId: string, nonce: Uint8Array) {
  if (frame.byteLength !== 97 || frame[0] !== RELAY_FRAME.auth) return false;
  const publicKey = frame.subarray(1, 33);
  if ((await relayHostId(publicKey)) !== hostId) return false;
  return ed25519Verify(publicKey, frame.subarray(33), attachMessage(hostId, nonce));
}

const REQUEST_SCHEME = 'Jackalope-Host';
/** How far a signed request's timestamp may be from the relay's clock. */
export const RELAY_REQUEST_SKEW_MS = 5 * 60_000;

async function requestMessage(method: string, url: string, timestamp: number, body: Uint8Array) {
  const { host, pathname } = new URL(url);
  return utf8(
    [
      'jackalope-relay-request-v1',
      method.toUpperCase(),
      host,
      pathname,
      String(timestamp),
      toHex(await sha256(body)),
    ].join('\n'),
  );
}
/**
 * The `Authorization` header for a host's HTTP request to the relay (the push
 * gateway): `Jackalope-Host <publicKey>.<timestamp>.<signature>`. Timestamps
 * must increase with every request a host sends, so send them one at a time.
 */
export async function signRelayRequest(request: {
  method: string;
  url: string;
  body?: Uint8Array | string;
  signingPrivateKey: Uint8Array;
  timestamp?: number;
}) {
  const body = typeof request.body === 'string' ? utf8(request.body) : (request.body ?? EMPTY);
  const timestamp = request.timestamp ?? Date.now();
  const publicKey = await ed25519PublicKey(request.signingPrivateKey);
  const signature = await ed25519Sign(
    request.signingPrivateKey,
    await requestMessage(request.method, request.url, timestamp, body),
  );
  return `${REQUEST_SCHEME} ${toBase64Url(publicKey)}.${timestamp}.${toBase64Url(signature)}`;
}
/** Relay side: the host a signed request speaks for, or null. Freshness and replay are the caller's checks. */
export async function verifyRelayRequest(request: {
  method: string;
  url: string;
  body: Uint8Array;
  authorization: string | null;
}): Promise<{ hostId: string; timestamp: number } | null> {
  const match = /^Jackalope-Host ([A-Za-z0-9_-]{43})\.(\d{13})\.([A-Za-z0-9_-]{86})$/.exec(
    request.authorization ?? '',
  );
  if (!match) return null;
  const publicKey = fromBase64Url(match[1]);
  const timestamp = Number(match[2]);
  const message = await requestMessage(request.method, request.url, timestamp, request.body);
  if (!(await ed25519Verify(publicKey, fromBase64Url(match[3]), message))) return null;
  return { hostId: await relayHostId(publicKey), timestamp };
}

// Relay frames.

export type RelayHostEvent =
  | { type: 'challenge'; nonce: Bytes }
  | { type: 'ready'; limits: RelayLimits }
  | { type: 'open'; clientId: number }
  | { type: 'close'; clientId: number; code: number }
  | { type: 'data'; clientId: number; payload: Bytes };
export type RelayClientEvent =
  | { type: 'ready'; limits: RelayLimits }
  | { type: 'waiting' }
  | { type: 'data'; payload: Bytes };

function limitsOf(body: Uint8Array): RelayLimits {
  try {
    return JSON.parse(decoder.decode(body));
  } catch {
    throw new RelayError('invalid_frame');
  }
}
/** Host side: a binary frame the relay sent. */
export function decodeRelayHostFrame(frame: Uint8Array): RelayHostEvent {
  const body = frame.subarray(1);
  switch (frame[0]) {
    case RELAY_FRAME.challenge:
      if (body.byteLength === 32) return { type: 'challenge', nonce: owned(body) };
      break;
    case RELAY_FRAME.ready:
      return { type: 'ready', limits: limitsOf(body) };
    case RELAY_FRAME.open:
      if (body.byteLength === 4) return { type: 'open', clientId: readU32(body, 0) };
      break;
    case RELAY_FRAME.close:
      if (body.byteLength === 6)
        return {
          type: 'close',
          clientId: readU32(body, 0),
          code: (body[4] << 8) | body[5],
        };
      break;
    case RELAY_FRAME.data:
      if (body.byteLength > 4)
        return { type: 'data', clientId: readU32(body, 0), payload: owned(body.subarray(4)) };
      break;
  }
  throw new RelayError('invalid_frame');
}
/** Host side: a payload for one client. */
export function relayHostData(clientId: number, payload: Uint8Array) {
  return concatBytes(Uint8Array.of(RELAY_FRAME.data), u32(clientId), payload);
}
/** Host side: ask the relay to drop a client. `code` is a `RELAY_CLOSE` value. */
export function relayHostClose(clientId: number, code: number = RELAY_CLOSE.refused) {
  return concatBytes(
    Uint8Array.of(RELAY_FRAME.close),
    u32(clientId),
    Uint8Array.of(code >> 8, code & 0xff),
  );
}
/** Client side: a binary frame the relay sent. */
export function decodeRelayClientFrame(frame: Uint8Array): RelayClientEvent {
  const body = frame.subarray(1);
  if (frame[0] === RELAY_FRAME.ready) return { type: 'ready', limits: limitsOf(body) };
  if (frame[0] === RELAY_FRAME.waiting && body.byteLength === 0) return { type: 'waiting' };
  if (frame[0] === RELAY_FRAME.data && body.byteLength > 0)
    return { type: 'data', payload: owned(body) };
  throw new RelayError('invalid_frame');
}
/** Client side: a payload for the host. Only after READY. */
export function relayClientData(payload: Uint8Array) {
  return concatBytes(Uint8Array.of(RELAY_FRAME.data), payload);
}

/**
 * Sender-side pacing against `RelayLimits.bytesPerMinute`. The relay runs a
 * token bucket holding one minute of bytes and closes a connection that
 * overdraws it; this bucket holds three quarters of that, so a sender that waits
 * as told stays inside the relay's allowance despite network jitter.
 */
export function relayPacer(bytesPerMinute: number, startedAt = Date.now()) {
  const capacity = bytesPerMinute * 0.75;
  const rate = bytesPerMinute / 60_000;
  let tokens = capacity;
  let last = startedAt;
  return {
    /** Reserves one frame of `bytes` and returns how many milliseconds to wait before sending it. */
    reserve(bytes: number, now = Date.now()) {
      tokens = Math.min(capacity, tokens + Math.max(0, now - last) * rate);
      last = Math.max(last, now);
      tokens -= Math.max(bytes, RELAY_FRAME_FLOOR);
      return tokens >= 0 ? 0 : Math.ceil(-tokens / rate);
    },
  };
}

// Noise NK.

async function hkdf2(chainingKey: Uint8Array, material: Uint8Array): Promise<[Bytes, Bytes]> {
  const temp = await hmac(chainingKey, material);
  const first = await hmac(temp, Uint8Array.of(1));
  return [first, await hmac(temp, concatBytes(first, Uint8Array.of(2)))];
}
function aesKey(raw: Uint8Array) {
  return crypto.subtle.importKey('raw', owned(raw), { name: 'AES-GCM' }, false, [
    'encrypt',
    'decrypt',
  ]);
}
/** Noise AESGCM nonce: four zero bytes, then the counter as a big-endian u64. */
function nonce(counter: number): Bytes {
  const out = new Uint8Array(12);
  const view = new DataView(out.buffer);
  view.setUint32(4, Math.floor(counter / 2 ** 32));
  view.setUint32(8, counter >>> 0);
  return out;
}
async function seal(key: CryptoKey, counter: number, ad: Uint8Array, plaintext: Uint8Array) {
  const params = { name: 'AES-GCM', iv: nonce(counter), additionalData: owned(ad), tagLength: 128 };
  return new Uint8Array(await crypto.subtle.encrypt(params, key, owned(plaintext)));
}
async function open(key: CryptoKey, counter: number, ad: Uint8Array, ciphertext: Uint8Array) {
  if (ciphertext.byteLength < TAG) throw new RelayError('decrypt_failed');
  const params = { name: 'AES-GCM', iv: nonce(counter), additionalData: owned(ad), tagLength: 128 };
  try {
    return new Uint8Array(await crypto.subtle.decrypt(params, key, owned(ciphertext)));
  } catch {
    throw new RelayError('decrypt_failed');
  }
}

class SymmetricState {
  chainingKey: Bytes;
  hash: Bytes;
  key: CryptoKey | null = null;
  counter = 0;
  constructor(hash: Bytes) {
    this.chainingKey = hash;
    this.hash = hash;
  }
  static async start(prologue: Uint8Array, responderStatic: Uint8Array) {
    // The protocol name is under 32 bytes, so it is zero-padded rather than hashed.
    const name = new Uint8Array(32);
    name.set(utf8(RELAY_NOISE_PROTOCOL));
    const state = new SymmetricState(name);
    await state.mixHash(prologue);
    await state.mixHash(responderStatic);
    return state;
  }
  async mixHash(data: Uint8Array) {
    this.hash = await sha256(this.hash, data);
  }
  async mixKey(material: Uint8Array) {
    const [chainingKey, key] = await hkdf2(this.chainingKey, material);
    this.chainingKey = chainingKey;
    this.key = await aesKey(key);
    this.counter = 0;
  }
  async encryptAndHash(plaintext: Uint8Array) {
    if (!this.key) throw new RelayError('invalid_state');
    const ciphertext = await seal(this.key, this.counter++, this.hash, plaintext);
    await this.mixHash(ciphertext);
    return ciphertext;
  }
  async decryptAndHash(ciphertext: Uint8Array) {
    if (!this.key) throw new RelayError('invalid_state');
    const plaintext = await open(this.key, this.counter++, this.hash, ciphertext);
    await this.mixHash(ciphertext);
    return plaintext;
  }
  async split(initiator: boolean): Promise<NoiseTransport> {
    const [first, second] = await hkdf2(this.chainingKey, EMPTY);
    const sending = await aesKey(initiator ? first : second);
    const receiving = await aesKey(initiator ? second : first);
    let sent = 0;
    let received = 0;
    return {
      handshakeHash: this.hash,
      async encrypt(plaintext) {
        if (sent >= NOISE_MAX_MESSAGES) throw new RelayError('session_exhausted');
        if (plaintext.byteLength > NOISE_MAX_MESSAGE - TAG) throw new RelayError('frame_too_large');
        return seal(sending, sent++, EMPTY, plaintext);
      },
      async decrypt(ciphertext) {
        if (received >= NOISE_MAX_MESSAGES) throw new RelayError('session_exhausted');
        if (ciphertext.byteLength > NOISE_MAX_MESSAGE) throw new RelayError('frame_too_large');
        return open(receiving, received++, EMPTY, ciphertext);
      },
    };
  }
}

/**
 * Transport keys after the handshake. Each direction has an implicit counter, so
 * calls in one direction must be awaited in the order the messages travel; a
 * dropped, repeated or reordered message fails to decrypt and ends the session.
 */
export interface NoiseTransport {
  encrypt(plaintext: Uint8Array): Promise<Bytes>;
  decrypt(ciphertext: Uint8Array): Promise<Bytes>;
  /** Noise `h` after the handshake: a public value unique to this session. */
  readonly handshakeHash: Bytes;
}

/** Initiator of `Noise_NK_25519_AESGCM_SHA256`. `ephemeral` is for test vectors only. */
export async function noiseInitiator(options: {
  remoteStatic: Uint8Array;
  prologue: Uint8Array;
  ephemeral?: Uint8Array;
}) {
  const state = await SymmetricState.start(options.prologue, options.remoteStatic);
  const ephemeral = await importPrivate('X25519', options.ephemeral ?? randomBytes(32));
  const ephemeralPublic = await publicOf(ephemeral);
  return {
    /** `-> e, es`. The payload is not forward secret and can be replayed: nothing private goes in it. */
    async writeMessage(payload: Uint8Array = EMPTY) {
      await state.mixHash(ephemeralPublic);
      await state.mixKey(await dh(ephemeral, options.remoteStatic));
      return concatBytes(ephemeralPublic, await state.encryptAndHash(payload));
    },
    /** `<- e, ee`. */
    async readMessage(message: Uint8Array) {
      if (message.byteLength < 32 + TAG) throw new RelayError('handshake_failed');
      const remote = message.subarray(0, 32);
      await state.mixHash(remote);
      await state.mixKey(await dh(ephemeral, remote));
      const payload = await state.decryptAndHash(message.subarray(32));
      return { payload, transport: await state.split(true) };
    },
  };
}

/** Responder of `Noise_NK_25519_AESGCM_SHA256`. `ephemeral` is for test vectors only. */
export async function noiseResponder(options: {
  staticPrivateKey: Uint8Array;
  prologue: Uint8Array;
  ephemeral?: Uint8Array;
}) {
  const identity = await importPrivate('X25519', options.staticPrivateKey);
  const state = await SymmetricState.start(options.prologue, await publicOf(identity));
  const ephemeral = await importPrivate('X25519', options.ephemeral ?? randomBytes(32));
  const ephemeralPublic = await publicOf(ephemeral);
  let remote: Uint8Array | null = null;
  return {
    /** `-> e, es`. */
    async readMessage(message: Uint8Array) {
      if (message.byteLength < 32 + TAG) throw new RelayError('handshake_failed');
      remote = owned(message.subarray(0, 32));
      await state.mixHash(remote);
      await state.mixKey(await dh(identity, remote));
      return state.decryptAndHash(message.subarray(32));
    },
    /** `<- e, ee`. */
    async writeMessage(payload: Uint8Array = EMPTY) {
      if (!remote) throw new RelayError('invalid_state');
      await state.mixHash(ephemeralPublic);
      await state.mixKey(await dh(ephemeral, remote));
      const message = concatBytes(ephemeralPublic, await state.encryptAndHash(payload));
      return { message, transport: await state.split(false) };
    },
  };
}

/** Noise prologue: binds a handshake to this protocol version and to one host id. */
export function relayPrologue(hostId: string) {
  return utf8(`jackalope-relay-v1\0${hostId}`);
}
/**
 * Six digits both ends can show while pairing, derived from the handshake hash.
 * A person comparing them confirms the phone in their hand is the one that
 * redeemed the code.
 */
export async function relayShortCode(handshakeHash: Uint8Array) {
  const digest = await sha256(utf8('jackalope-relay-code-v1\0'), handshakeHash);
  return String(readU32(digest, 0) % 1_000_000).padStart(6, '0');
}

// Channel frames.

export interface ChannelFrame {
  type: number;
  /** Requests use odd ids chosen by the client, starting at 1 and increasing; 0 carries pings and events. */
  stream: number;
  fin: boolean;
  body: Uint8Array;
}
export function encodeChannelFrame(frame: ChannelFrame) {
  if (frame.body.byteLength > CHANNEL_MAX_CHUNK) throw new RelayError('frame_too_large');
  return concatBytes(
    Uint8Array.of(frame.type, frame.fin ? CHANNEL_FIN : 0),
    u32(frame.stream),
    frame.body,
  );
}
export function decodeChannelFrame(bytes: Uint8Array): ChannelFrame {
  if (bytes.byteLength < CHANNEL_HEADER || (bytes[1] & ~CHANNEL_FIN) !== 0)
    throw new RelayError('invalid_frame');
  return {
    type: bytes[0],
    fin: (bytes[1] & CHANNEL_FIN) !== 0,
    stream: readU32(bytes, 2),
    body: owned(bytes.subarray(CHANNEL_HEADER)),
  };
}
/** A JSON message as the channel frames that carry it, in order. */
export function channelMessageFrames(type: number, stream: number, value: unknown) {
  const body = utf8(JSON.stringify(value));
  if (body.byteLength > CHANNEL_MAX_MESSAGE) throw new RelayError('message_too_large');
  const frames: Bytes[] = [];
  for (let offset = 0; offset === 0 || offset < body.byteLength; offset += CHANNEL_MAX_CHUNK) {
    const chunk = body.subarray(offset, offset + CHANNEL_MAX_CHUNK);
    const fin = offset + CHANNEL_MAX_CHUNK >= body.byteLength;
    frames.push(encodeChannelFrame({ type, stream, fin, body: chunk }));
  }
  return frames;
}
/** Reassembles chunked JSON messages per stream, within the size and stream limits. */
export function channelAssembler() {
  const partial = new Map<number, { chunks: Uint8Array[]; size: number }>();
  return {
    /** The decoded message when `frame` completes one, otherwise undefined. */
    push(frame: ChannelFrame): { value: unknown } | undefined {
      const entry = partial.get(frame.stream) ?? { chunks: [], size: 0 };
      if (!partial.has(frame.stream) && partial.size >= CHANNEL_MAX_STREAMS)
        throw new RelayError('too_many_streams');
      entry.chunks.push(frame.body);
      entry.size += frame.body.byteLength;
      if (entry.size > CHANNEL_MAX_MESSAGE) throw new RelayError('message_too_large');
      if (!frame.fin) {
        partial.set(frame.stream, entry);
        return undefined;
      }
      partial.delete(frame.stream);
      try {
        return { value: JSON.parse(decoder.decode(concatBytes(...entry.chunks))) };
      } catch {
        throw new RelayError('invalid_message');
      }
    },
    drop(stream: number) {
      partial.delete(stream);
    },
  };
}

/**
 * A request inside the channel. `path` and `body` are what the companion would
 * POST to the host directly (`/api/pair` with the pairing code, `/api/request`
 * with a `RemoteAction`), and `token` is the device token it would send as a
 * bearer credential. The host runs the same authorization for both transports.
 */
export interface RelayRequestEnvelope {
  path: string;
  token?: string;
  body: unknown;
}
/** The host's reply: the HTTP status and JSON body the direct route would have returned. */
export interface RelayResponseEnvelope<T = unknown> {
  status: number;
  body: T;
}
/** First handshake payloads. Sent before the channel is forward secret: version negotiation only. */
export interface RelayHello {
  v: 1;
}
export interface RelayChannelInfo {
  handshakeHash: Bytes;
  shortCode: string;
}

function serial() {
  let tail: Promise<unknown> = Promise.resolve();
  return <T>(task: () => Promise<T>): Promise<T> => {
    const run = tail.then(task);
    tail = run.catch(() => undefined);
    return run;
  };
}
function checkedHello(payload: Uint8Array) {
  let hello: Partial<RelayHello> | null;
  try {
    hello = JSON.parse(decoder.decode(payload));
  } catch {
    throw new RelayError('handshake_failed');
  }
  if (hello?.v !== 1) throw new RelayError('unsupported_version');
}
function resetCode(body: Uint8Array) {
  try {
    const code = JSON.parse(decoder.decode(body))?.error;
    return typeof code === 'string' ? code : 'stream_reset';
  } catch {
    return 'stream_reset';
  }
}
const HELLO = utf8(JSON.stringify({ v: 1 } satisfies RelayHello));

export interface RelayClientSession {
  /** Settles when the host's handshake reply verifies. */
  readonly established: Promise<RelayChannelInfo>;
  /** Give every relay DATA payload to this, in order. Rejects when the session is broken. */
  receive(payload: Uint8Array): Promise<void>;
  /** Rejects with `RelayError` when the stream is reset or the session ends. Never resent. */
  request<T = unknown>(request: RelayRequestEnvelope): Promise<RelayResponseEnvelope<T>>;
  /** Resolves when the host answers through the encrypted channel. */
  ping(): Promise<void>;
  /** Ends the session locally and rejects everything pending. The caller closes the socket. */
  close(code?: string): void;
}

/**
 * The client end of the channel. Create it after the relay's READY; it sends the
 * first handshake message through `send` at once. `send` takes payloads for
 * `relayClientData`; when it returns a promise the session waits for it before
 * sealing the next frame, which is where a sender applies `relayPacer`. A session lives as long as its socket: after a disconnect
 * make a new one.
 */
export async function relayClientSession(options: {
  hostId: string;
  hostKey: Uint8Array;
  send: (payload: Bytes) => void | Promise<void>;
  onEvent?: (event: unknown) => void;
  ephemeral?: Uint8Array;
}): Promise<RelayClientSession> {
  const handshake = await noiseInitiator({
    remoteStatic: options.hostKey,
    prologue: relayPrologue(options.hostId),
    ephemeral: options.ephemeral,
  });
  const inbound = serial();
  const outbound = serial();
  const assembler = channelAssembler();
  const pending = new Map<
    number,
    { resolve: (value: RelayResponseEnvelope<never>) => void; reject: (error: Error) => void }
  >();
  const pings: Array<{ resolve: () => void; reject: (error: Error) => void }> = [];
  let transport: NoiseTransport | null = null;
  let closed: RelayError | null = null;
  let nextStream = 1;
  let settle: { resolve: (info: RelayChannelInfo) => void; reject: (error: Error) => void };
  const established = new Promise<RelayChannelInfo>((resolve, reject) => {
    settle = { resolve, reject };
  });
  established.catch(() => undefined);

  const fail = (code: string) => {
    if (closed) return;
    closed = new RelayError(code);
    settle.reject(closed);
    for (const entry of pending.values()) entry.reject(closed);
    for (const entry of pings) entry.reject(closed);
    pending.clear();
    pings.length = 0;
  };
  const write = (frames: Bytes[]) =>
    outbound(async () => {
      await established;
      for (const frame of frames) {
        if (closed || !transport) throw closed ?? new RelayError('closed');
        await options.send(await transport.encrypt(frame));
      }
    });
  const accept = async (payload: Uint8Array) => {
    if (closed) throw closed;
    if (!transport) {
      const reply = await handshake.readMessage(payload);
      checkedHello(reply.payload);
      transport = reply.transport;
      settle.resolve({
        handshakeHash: transport.handshakeHash,
        shortCode: await relayShortCode(transport.handshakeHash),
      });
      return;
    }
    const frame = decodeChannelFrame(await transport.decrypt(payload));
    if (frame.type === CHANNEL_FRAME.pong) {
      pings.shift()?.resolve();
    } else if (frame.type === CHANNEL_FRAME.ping) {
      void write([
        encodeChannelFrame({ type: CHANNEL_FRAME.pong, stream: 0, fin: true, body: EMPTY }),
      ]).catch(() => undefined);
    } else if (frame.type === CHANNEL_FRAME.event) {
      const event = assembler.push(frame);
      if (event) options.onEvent?.(event.value);
    } else if (frame.type === CHANNEL_FRAME.response || frame.type === CHANNEL_FRAME.reset) {
      const entry = pending.get(frame.stream);
      if (!entry) return;
      if (frame.type === CHANNEL_FRAME.reset) {
        assembler.drop(frame.stream);
        pending.delete(frame.stream);
        entry.reject(new RelayError(resetCode(frame.body)));
        return;
      }
      const message = assembler.push(frame);
      if (!message) return;
      pending.delete(frame.stream);
      entry.resolve(message.value as RelayResponseEnvelope<never>);
    } else throw new RelayError('invalid_frame');
  };

  await options.send(await handshake.writeMessage(HELLO));
  return {
    established,
    receive: (payload) =>
      inbound(() =>
        accept(payload).catch((error) => {
          fail(error instanceof RelayError ? error.code : 'invalid_frame');
          throw error;
        }),
      ),
    request<T>(request: RelayRequestEnvelope) {
      if (closed) return Promise.reject(closed);
      if (pending.size >= CHANNEL_MAX_STREAMS)
        return Promise.reject(new RelayError('too_many_streams'));
      const stream = nextStream;
      nextStream += 2;
      return new Promise<RelayResponseEnvelope<T>>((resolve, reject) => {
        pending.set(stream, { resolve, reject });
        let frames: Bytes[];
        try {
          frames = channelMessageFrames(CHANNEL_FRAME.request, stream, request);
        } catch (error) {
          pending.delete(stream);
          reject(error as Error);
          return;
        }
        write(frames).catch((error) => {
          if (pending.delete(stream)) reject(error);
        });
      });
    },
    ping() {
      if (closed) return Promise.reject(closed);
      return new Promise<void>((resolve, reject) => {
        const entry = { resolve, reject };
        pings.push(entry);
        write([
          encodeChannelFrame({ type: CHANNEL_FRAME.ping, stream: 0, fin: true, body: EMPTY }),
        ]).catch((error) => {
          const index = pings.indexOf(entry);
          if (index >= 0) pings.splice(index, 1);
          reject(error);
        });
      });
    },
    close: (code = 'closed') => fail(code),
  };
}

export interface RelayHostSession {
  /** Null until the client's first message completes the handshake. */
  readonly info: RelayChannelInfo | null;
  /**
   * Give every DATA payload for this client to this, in order. Rejects when the
   * handshake or a frame is invalid: send `relayHostClose(clientId)` and drop
   * the session.
   */
  receive(payload: Uint8Array): Promise<void>;
  /** Sends an unsolicited JSON value, for example "the snapshot changed". */
  notify(event: unknown): Promise<void>;
  close(): void;
}

/**
 * The host end of the channel for one client: make one per relay OPEN and drop
 * it on CLOSE. `send` takes payloads for `relayHostData(clientId, …)`. `handle`
 * answers one request; what it throws reaches the client only as a stream reset.
 */
export function relayHostSession(options: {
  hostId: string;
  noisePrivateKey: Uint8Array;
  send: (payload: Bytes) => void | Promise<void>;
  handle: (request: RelayRequestEnvelope, info: RelayChannelInfo) => Promise<RelayResponseEnvelope>;
  ephemeral?: Uint8Array;
}): RelayHostSession {
  const inbound = serial();
  const outbound = serial();
  const assembler = channelAssembler();
  const active = new Set<number>();
  let transport: NoiseTransport | null = null;
  let info: RelayChannelInfo | null = null;
  let closed = false;

  const write = (frames: Bytes[]) =>
    outbound(async () => {
      for (const frame of frames) {
        if (closed || !transport) throw new RelayError('closed');
        await options.send(await transport.encrypt(frame));
      }
    });
  const reset = (stream: number, code: string) =>
    write([
      encodeChannelFrame({
        type: CHANNEL_FRAME.reset,
        stream,
        fin: true,
        body: utf8(JSON.stringify({ error: code })),
      }),
    ]).catch(() => undefined);
  const answer = async (stream: number, value: unknown, channel: RelayChannelInfo) => {
    try {
      const request = value as Partial<RelayRequestEnvelope> | null;
      if (
        !request ||
        typeof request !== 'object' ||
        typeof request.path !== 'string' ||
        (request.token !== undefined && typeof request.token !== 'string')
      )
        throw new RelayError('invalid_request');
      const response = await options.handle(request as RelayRequestEnvelope, channel);
      await write(channelMessageFrames(CHANNEL_FRAME.response, stream, response));
    } catch (error) {
      await reset(stream, error instanceof RelayError ? error.code : 'request_failed');
    } finally {
      active.delete(stream);
    }
  };
  const accept = async (payload: Uint8Array) => {
    if (closed) throw new RelayError('closed');
    if (!transport) {
      const handshake = await noiseResponder({
        staticPrivateKey: options.noisePrivateKey,
        prologue: relayPrologue(options.hostId),
        ephemeral: options.ephemeral,
      });
      checkedHello(await handshake.readMessage(payload));
      const reply = await handshake.writeMessage(HELLO);
      info = {
        handshakeHash: reply.transport.handshakeHash,
        shortCode: await relayShortCode(reply.transport.handshakeHash),
      };
      await options.send(reply.message);
      transport = reply.transport;
      return;
    }
    const frame = decodeChannelFrame(await transport.decrypt(payload));
    if (frame.type === CHANNEL_FRAME.ping) {
      void write([
        encodeChannelFrame({ type: CHANNEL_FRAME.pong, stream: 0, fin: true, body: EMPTY }),
      ]).catch(() => undefined);
    } else if (frame.type === CHANNEL_FRAME.reset) {
      assembler.drop(frame.stream);
    } else if (frame.type === CHANNEL_FRAME.request) {
      if (frame.stream % 2 !== 1 || active.has(frame.stream)) throw new RelayError('invalid_frame');
      const message = assembler.push(frame);
      if (!message) return;
      if (active.size >= CHANNEL_MAX_STREAMS) {
        void reset(frame.stream, 'too_many_streams');
        return;
      }
      active.add(frame.stream);
      void answer(frame.stream, message.value, info as RelayChannelInfo);
    } else if (frame.type !== CHANNEL_FRAME.pong) throw new RelayError('invalid_frame');
  };

  return {
    get info() {
      return info;
    },
    receive: (payload) =>
      inbound(() =>
        accept(payload).catch((error) => {
          closed = true;
          throw error;
        }),
      ),
    notify: (event) => write(channelMessageFrames(CHANNEL_FRAME.event, 0, event)),
    close() {
      closed = true;
    },
  };
}

// Push.

/** Largest sealed push payload the gateway forwards. */
export const PUSH_MAX_SEALED = 2048;
const PUSH_AD = utf8('jackalope-push-v1');

/**
 * Encrypts a notification for one paired phone with the 32-byte key that phone
 * sent its host inside the channel: `0x01 ‖ nonce(12) ‖ AES-256-GCM(JSON)`,
 * with `"jackalope-push-v1"` as associated data. The gateway and the push
 * providers carry it unread. `nonce` is for test vectors only.
 */
export async function sealPush(key: Uint8Array, value: unknown, nonceBytes?: Uint8Array) {
  if (key.byteLength !== 32) throw new RelayError('invalid_key');
  const iv = owned(nonceBytes ?? randomBytes(12));
  const sealed = await crypto.subtle.encrypt(
    { name: 'AES-GCM', iv, additionalData: PUSH_AD, tagLength: 128 },
    await aesKey(key),
    utf8(JSON.stringify(value)),
  );
  const out = concatBytes(Uint8Array.of(1), iv, new Uint8Array(sealed));
  if (out.byteLength > PUSH_MAX_SEALED) throw new RelayError('message_too_large');
  return out;
}
export async function openPush(key: Uint8Array, sealed: Uint8Array): Promise<unknown> {
  if (key.byteLength !== 32 || sealed.byteLength < 13 + TAG || sealed[0] !== 1)
    throw new RelayError('decrypt_failed');
  try {
    const plaintext = await crypto.subtle.decrypt(
      { name: 'AES-GCM', iv: owned(sealed.subarray(1, 13)), additionalData: PUSH_AD },
      await aesKey(key),
      owned(sealed.subarray(13)),
    );
    return JSON.parse(decoder.decode(plaintext));
  } catch {
    throw new RelayError('decrypt_failed');
  }
}

export type PushPlatform = 'apns' | 'fcm';
/** Fixed notification texts; the gateway never forwards free text. */
export type PushCategory = 'needs-you' | 'finished';
/** `PUT /v1/hosts/{hostId}/push/devices/{deviceId}`. `deviceId` is the host's own name for the phone. */
export interface PushRegistration {
  platform: PushPlatform;
  /** The provider's device token, exactly as the phone reported it. */
  token: string;
  /** APNs only; defaults to `production`. */
  environment?: 'production' | 'sandbox';
}
/** `POST /v1/hosts/{hostId}/push/send`. */
export interface PushSendRequest {
  /** Defaults to every registered device. */
  devices?: string[];
  category: PushCategory;
  /** `sealPush` output, base64url. The phone shows the fixed text when it cannot decrypt. */
  sealed?: string;
  /** Replaces an earlier notification with the same id on the device. */
  collapseId?: string;
}
export interface PushSendResult {
  results: Array<{
    deviceId: string;
    /** `unregistered`: the provider no longer knows the token and the gateway deleted it. */
    status: 'sent' | 'unregistered' | 'not_configured' | 'failed';
  }>;
}
/** `GET /v1/hosts/{hostId}/push/devices`. */
export interface PushDeviceList {
  devices: Array<{ deviceId: string; platform: PushPlatform; updatedAt: number }>;
}
