import { DurableObject } from 'cloudflare:workers';
import {
  fromBase64Url,
  type PushDeviceList,
  type PushPlatform,
  type PushRegistration,
  RELAY_CLOSE,
  RELAY_FRAME,
  RELAY_FRAME_FLOOR,
  RELAY_MAX_FRAME,
  RELAY_PING,
  RELAY_PONG,
  RELAY_SUBPROTOCOL,
  type RelayLimits,
  toBase64Url,
  verifyRelayAuthFrame,
} from '@jackalope/contracts/relay';
import { json } from './respond';

/** How long an attaching host has to answer its challenge. */
const AUTH_MS = 10_000;
/** Unauthenticated host sockets one mailbox holds at a time. */
const MAX_PENDING_HOSTS = 4;
const OPEN = 1;

/** A token bucket: tokens left, and when they were counted. */
type Bucket = [tokens: number, at: number];
interface HostSocket {
  role: 'host';
  hostId: string;
  ready: boolean;
  nonce: string;
  since: number;
}
interface ClientSocket {
  role: 'client';
  id: number;
  since: number;
  active: number;
  /** The host has been told about this client and not yet told it left. */
  open: boolean;
  up: Bucket;
  down: Bucket;
}
export interface PushTarget {
  deviceId: string;
  platform: PushPlatform;
  token: string;
  environment: 'production' | 'sandbox';
}

function number(value: string | undefined, fallback: number) {
  const parsed = Number(value);
  return Number.isSafeInteger(parsed) && parsed > 0 ? parsed : fallback;
}
function frame(type: number, ...parts: Uint8Array[]) {
  const out = new Uint8Array(1 + parts.reduce((size, part) => size + part.byteLength, 0));
  out[0] = type;
  let offset = 1;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.byteLength;
  }
  return out;
}
function u32(value: number) {
  const out = new Uint8Array(4);
  new DataView(out.buffer).setUint32(0, value);
  return out;
}
function charge(bucket: Bucket, bytes: number, perMinute: number, now: number) {
  const tokens =
    Math.min(perMinute, bucket[0] + ((now - bucket[1]) * perMinute) / 60_000) -
    Math.max(bytes, RELAY_FRAME_FLOOR);
  bucket[0] = tokens;
  bucket[1] = now;
  return tokens >= 0;
}

/**
 * One host's mailbox. The host keeps one authenticated socket here; clients
 * connect and the mailbox passes opaque payloads between each client and the
 * host. It holds no state in memory: sockets are accepted with the Hibernation
 * API and everything about a connection lives in its attachment, so the object
 * sleeps between frames and an idle paired host costs nothing.
 */
export class HostMailbox extends DurableObject<Env> {
  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    // Keepalives are answered by the runtime without waking the object.
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair(RELAY_PING, RELAY_PONG));
  }

  private limits(): Required<RelayLimits> {
    return {
      maxFrame: RELAY_MAX_FRAME,
      maxClients: number(this.env.MAX_CLIENTS, 8),
      idleSeconds: number(this.env.IDLE_SECONDS, 300),
      sessionSeconds: number(this.env.SESSION_SECONDS, 86_400),
      bytesPerMinute: number(this.env.BYTES_PER_MINUTE, 8_388_608),
    };
  }
  private sockets<T>(tag: string, except?: WebSocket) {
    return this.ctx
      .getWebSockets(tag)
      .filter((socket) => socket !== except && socket.readyState === OPEN)
      .map((socket) => ({ socket, state: socket.deserializeAttachment() as T }));
  }
  private host(except?: WebSocket) {
    return this.sockets<HostSocket>('host', except).find(({ state }) => state.ready)?.socket;
  }
  private ready(limits: Required<RelayLimits>, host: boolean) {
    const { maxClients, ...shared } = limits;
    return frame(
      RELAY_FRAME.ready,
      new TextEncoder().encode(JSON.stringify(host ? limits : shared)),
    );
  }
  /** Closes a client and, when the host knows it, tells the host. */
  private drop(socket: WebSocket, state: ClientSocket, code: number, host = this.host()) {
    if (state.open) {
      state.open = false;
      socket.serializeAttachment(state);
      host?.send(frame(RELAY_FRAME.close, u32(state.id), Uint8Array.of(code >> 8, code & 0xff)));
    }
    socket.close(code);
  }
  private async wakeBy(deadline: number) {
    const alarm = await this.ctx.storage.getAlarm();
    if (alarm === null || alarm > deadline) await this.ctx.storage.setAlarm(deadline);
  }

  async fetch(request: Request): Promise<Response> {
    const [, hostId, action] = /^\/v1\/hosts\/([^/]+)\/(attach|connect)$/.exec(
      new URL(request.url).pathname,
    ) ?? [null, '', ''];
    const limits = this.limits();
    const now = Date.now();
    const accepted = (socket: WebSocket) =>
      new Response(null, {
        status: 101,
        webSocket: socket,
        headers: { 'sec-websocket-protocol': RELAY_SUBPROTOCOL },
      });

    if (action === 'attach') {
      const pending = this.sockets<HostSocket>('host').filter(({ state }) => !state.ready);
      if (pending.length >= MAX_PENDING_HOSTS) return json({ error: 'rate_limited' }, 429);
      const [client, server] = Object.values(new WebSocketPair());
      const nonce = crypto.getRandomValues(new Uint8Array(32));
      this.ctx.acceptWebSocket(server, ['host']);
      server.serializeAttachment({
        role: 'host',
        hostId,
        ready: false,
        nonce: toBase64Url(nonce),
        since: now,
      } satisfies HostSocket);
      server.send(frame(RELAY_FRAME.challenge, nonce));
      await this.wakeBy(now + AUTH_MS);
      return accepted(client);
    }
    if (action === 'connect') {
      const clients = this.sockets<ClientSocket>('client');
      if (clients.length >= limits.maxClients) return json({ error: 'host_busy' }, 429);
      const taken = new Set(clients.map(({ state }) => state.id));
      let id = 0;
      while (id === 0 || taken.has(id)) id = crypto.getRandomValues(new Uint32Array(1))[0];
      const host = this.host();
      const [client, server] = Object.values(new WebSocketPair());
      this.ctx.acceptWebSocket(server, ['client', `c:${id}`]);
      server.serializeAttachment({
        role: 'client',
        id,
        since: now,
        active: now,
        open: Boolean(host),
        up: [limits.bytesPerMinute, now],
        down: [limits.bytesPerMinute, now],
      } satisfies ClientSocket);
      if (host) {
        host.send(frame(RELAY_FRAME.open, u32(id)));
        server.send(this.ready(limits, false));
      } else server.send(frame(RELAY_FRAME.waiting));
      await this.wakeBy(now + limits.idleSeconds * 1000);
      return accepted(client);
    }
    return json({ error: 'not_found' }, 404);
  }

  async webSocketMessage(socket: WebSocket, message: ArrayBuffer | string) {
    const state = socket.deserializeAttachment() as HostSocket | ClientSocket;
    if (typeof message === 'string') return socket.close(RELAY_CLOSE.protocolError);
    if (message.byteLength > RELAY_MAX_FRAME) {
      if (state.role === 'client') this.drop(socket, state, RELAY_CLOSE.frameTooLarge);
      else socket.close(RELAY_CLOSE.frameTooLarge);
      return;
    }
    const bytes = new Uint8Array(message);
    if (state.role === 'client') return this.fromClient(socket, state, bytes);
    if (state.ready) return this.fromHost(socket, bytes);
    return this.authenticate(socket, state, bytes);
  }

  private async authenticate(socket: WebSocket, state: HostSocket, bytes: Uint8Array) {
    if (!(await verifyRelayAuthFrame(bytes, state.hostId, fromBase64Url(state.nonce))))
      return socket.close(RELAY_CLOSE.authFailed);
    // A new attachment starts clean: the host no longer has the sessions of the
    // clients its previous socket carried, so they reconnect and handshake again.
    for (const previous of this.sockets<HostSocket>('host', socket))
      if (previous.state.ready) previous.socket.close(RELAY_CLOSE.replaced);
    const limits = this.limits();
    socket.serializeAttachment({ ...state, ready: true, nonce: '' } satisfies HostSocket);
    socket.send(this.ready(limits, true));
    for (const client of this.sockets<ClientSocket>('client')) {
      if (client.state.open) {
        client.state.open = false;
        client.socket.serializeAttachment(client.state);
        client.socket.close(RELAY_CLOSE.hostDisconnected);
        continue;
      }
      client.state.open = true;
      client.socket.serializeAttachment(client.state);
      socket.send(frame(RELAY_FRAME.open, u32(client.state.id)));
      client.socket.send(this.ready(limits, false));
    }
  }

  private fromClient(socket: WebSocket, state: ClientSocket, bytes: Uint8Array) {
    const host = this.host();
    if (bytes[0] !== RELAY_FRAME.data || bytes.byteLength < 2 || !state.open)
      return this.drop(socket, state, RELAY_CLOSE.protocolError, host);
    if (!host) return this.drop(socket, state, RELAY_CLOSE.hostDisconnected);
    const now = Date.now();
    if (!charge(state.up, bytes.byteLength - 1, this.limits().bytesPerMinute, now))
      return this.drop(socket, state, RELAY_CLOSE.budget, host);
    state.active = now;
    socket.serializeAttachment(state);
    host.send(frame(RELAY_FRAME.data, u32(state.id), bytes.subarray(1)));
  }

  private fromHost(host: WebSocket, bytes: Uint8Array) {
    const type = bytes[0];
    const size = bytes.byteLength;
    if (!(type === RELAY_FRAME.data && size > 5) && !(type === RELAY_FRAME.close && size === 7))
      return host.close(RELAY_CLOSE.protocolError);
    const id = new DataView(bytes.buffer, bytes.byteOffset, size).getUint32(1);
    // The client may have left before the host heard; the host has a CLOSE on its way.
    const client = this.sockets<ClientSocket>(`c:${id}`)[0];
    if (!client?.state.open) return;
    const { socket, state } = client;
    if (type === RELAY_FRAME.close) {
      const code = (bytes[5] << 8) | bytes[6];
      state.open = false;
      socket.serializeAttachment(state);
      return socket.close(code >= 4000 && code <= 4999 ? code : RELAY_CLOSE.refused);
    }
    const now = Date.now();
    if (!charge(state.down, size - 5, this.limits().bytesPerMinute, now))
      return this.drop(socket, state, RELAY_CLOSE.budget, host);
    state.active = now;
    socket.serializeAttachment(state);
    socket.send(frame(RELAY_FRAME.data, bytes.subarray(5)));
  }

  private gone(socket: WebSocket, code: number) {
    const state = socket.deserializeAttachment() as HostSocket | ClientSocket | null;
    if (!state) return;
    if (state.role === 'client') {
      if (!state.open) return;
      this.host()?.send(
        frame(RELAY_FRAME.close, u32(state.id), Uint8Array.of(code >> 8, code & 0xff)),
      );
      return;
    }
    if (!state.ready || this.host(socket)) return;
    for (const client of this.sockets<ClientSocket>('client'))
      if (client.state.open) {
        client.state.open = false;
        client.socket.serializeAttachment(client.state);
        client.socket.close(RELAY_CLOSE.hostDisconnected);
      }
  }
  webSocketClose(socket: WebSocket, code: number) {
    this.gone(socket, code >= 4000 && code <= 4999 ? code : 1000);
    try {
      socket.close(code >= 4000 && code <= 4999 ? code : 1000);
    } catch {
      // Already closed from this side.
    }
  }
  webSocketError(socket: WebSocket) {
    this.gone(socket, 1006);
  }

  /** Closes hosts that never authenticated and clients that are idle or past the session lifetime. */
  async alarm() {
    const limits = this.limits();
    const now = Date.now();
    let next = Number.POSITIVE_INFINITY;
    for (const { socket, state } of this.sockets<HostSocket>('host')) {
      if (state.ready) continue;
      if (now - state.since >= AUTH_MS) socket.close(RELAY_CLOSE.authFailed);
      else next = Math.min(next, state.since + AUTH_MS);
    }
    const host = this.host();
    for (const { socket, state } of this.sockets<ClientSocket>('client')) {
      const pinged = this.ctx.getWebSocketAutoResponseTimestamp(socket)?.getTime() ?? 0;
      const idleAt = Math.max(state.active, pinged) + limits.idleSeconds * 1000;
      const expiresAt = state.since + limits.sessionSeconds * 1000;
      if (now >= expiresAt) this.drop(socket, state, RELAY_CLOSE.expired, host);
      else if (now >= idleAt) this.drop(socket, state, RELAY_CLOSE.idle, host);
      else next = Math.min(next, idleAt, expiresAt);
    }
    if (Number.isFinite(next)) await this.ctx.storage.setAlarm(next);
  }

  // Push registrations. The Worker has already verified the host's signature;
  // `signedAt` is the request's timestamp, accepted only when it is newer than
  // the last one so a captured request cannot be sent again.

  private database() {
    const { sql } = this.ctx.storage;
    sql.exec(
      'CREATE TABLE IF NOT EXISTS push_devices (device_id TEXT PRIMARY KEY, platform TEXT NOT NULL, token TEXT NOT NULL, environment TEXT NOT NULL, updated_at INTEGER NOT NULL)',
    );
    sql.exec('CREATE TABLE IF NOT EXISTS meta (name TEXT PRIMARY KEY, value INTEGER NOT NULL)');
    return sql;
  }
  private fresh(signedAt: number) {
    const sql = this.database();
    const last = sql
      .exec<{ value: number }>("SELECT value FROM meta WHERE name='signed'")
      .toArray();
    if (last.length && signedAt <= last[0].value) return null;
    sql.exec("INSERT OR REPLACE INTO meta (name, value) VALUES ('signed', ?)", signedAt);
    return sql;
  }

  async pushRegister(
    signedAt: number,
    deviceId: string,
    registration: PushRegistration,
  ): Promise<'registered' | 'replayed' | 'device_limit'> {
    const sql = this.fresh(signedAt);
    if (!sql) return 'replayed';
    const others = sql
      .exec<{ count: number }>(
        'SELECT COUNT(*) AS count FROM push_devices WHERE device_id<>?',
        deviceId,
      )
      .one().count;
    if (others >= number(this.env.MAX_PUSH_DEVICES, 16)) return 'device_limit';
    sql.exec(
      'INSERT OR REPLACE INTO push_devices (device_id, platform, token, environment, updated_at) VALUES (?, ?, ?, ?, ?)',
      deviceId,
      registration.platform,
      registration.token,
      registration.environment ?? 'production',
      Date.now(),
    );
    return 'registered';
  }

  /** Deletes one device, or every device when `deviceId` is null (the host turned remote access off). */
  async pushUnregister(signedAt: number, deviceId: string | null): Promise<'removed' | 'replayed'> {
    const sql = this.fresh(signedAt);
    if (!sql) return 'replayed';
    if (deviceId === null) sql.exec('DELETE FROM push_devices');
    else sql.exec('DELETE FROM push_devices WHERE device_id=?', deviceId);
    return 'removed';
  }

  async pushList(signedAt: number): Promise<PushDeviceList | 'replayed'> {
    const sql = this.fresh(signedAt);
    if (!sql) return 'replayed';
    return {
      devices: sql
        .exec<{ deviceId: string; platform: PushPlatform; updatedAt: number }>(
          'SELECT device_id AS deviceId, platform, updated_at AS updatedAt FROM push_devices ORDER BY device_id',
        )
        .toArray(),
    };
  }

  async pushTargets(
    signedAt: number,
    devices: string[] | null,
  ): Promise<PushTarget[] | 'replayed'> {
    const sql = this.fresh(signedAt);
    if (!sql) return 'replayed';
    const rows = sql
      .exec<PushTarget & Record<string, SqlStorageValue>>(
        'SELECT device_id AS deviceId, platform, token, environment FROM push_devices ORDER BY device_id',
      )
      .toArray();
    return devices ? rows.filter((row) => devices.includes(row.deviceId)) : rows;
  }

  /** Removes tokens a provider reported as no longer registered, unless the host has replaced them since. */
  async pushForget(targets: Array<Pick<PushTarget, 'deviceId' | 'token'>>) {
    const sql = this.database();
    for (const { deviceId, token } of targets)
      sql.exec('DELETE FROM push_devices WHERE device_id=? AND token=?', deviceId, token);
  }
}
