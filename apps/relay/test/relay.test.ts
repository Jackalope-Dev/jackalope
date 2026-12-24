import { evictDurableObject, runDurableObjectAlarm, runInDurableObject } from 'cloudflare:test';
import { env } from 'cloudflare:workers';
import {
  decodeRelayClientFrame,
  decodeRelayHostFrame,
  generateRelayHostKeys,
  type PushDeviceList,
  type PushSendResult,
  RELAY_CLOSE,
  RELAY_MAX_FRAME,
  RELAY_SUBPROTOCOL,
  type RelayHostEvent,
  type RelayHostKeys,
  relayAuthFrame,
  relayClientData,
  relayClientSession,
  relayHostClose,
  relayHostData,
  relayHostId,
  relayHostSession,
  sealPush,
  signRelayRequest,
  toBase64Url,
} from '@jackalope/contracts/relay';
import { afterEach, expect, it, vi } from 'vitest';
import worker from '../src/index';

const allow = { limit: async () => ({ success: true }) } as unknown as RateLimit;
const deny = { limit: async () => ({ success: false }) } as unknown as RateLimit;
/** The Worker's bindings with limiters that always pass, so tests do not share one address budget. */
const open: Env = { ...env, ADDRESS_LIMITER: allow, HOST_LIMITER: allow, PUSH_LIMITER: allow };
const ORIGIN = 'https://relay.test';
const relay = (request: Request, bindings: Env) =>
  worker.fetch(request as Parameters<typeof worker.fetch>[0], bindings);

type Received = { data: Uint8Array } | { text: string } | { closed: number };
interface Peer {
  socket: WebSocket;
  next(): Promise<Received>;
  /** The next binary frame; fails on anything else. */
  frame(): Promise<Uint8Array>;
  closed(): Promise<number>;
}
const peers: Peer[] = [];
afterEach(() => {
  for (const peer of peers.splice(0))
    try {
      peer.socket.close(1000);
    } catch {
      // Already closed by the test.
    }
  vi.restoreAllMocks();
});

async function connect(path: string, bindings = open): Promise<Peer> {
  const response = await relay(
    new Request(`${ORIGIN}${path}`, {
      headers: { upgrade: 'websocket', 'sec-websocket-protocol': RELAY_SUBPROTOCOL },
    }),
    bindings,
  );
  const socket = response.webSocket;
  if (!socket) throw new Error(`${response.status} ${await response.text()}`);
  expect(response.headers.get('sec-websocket-protocol')).toBe(RELAY_SUBPROTOCOL);
  const inbox: Received[] = [];
  const waiting: Array<(value: Received) => void> = [];
  const deliver = (value: Received) => {
    const waiter = waiting.shift();
    if (waiter) waiter(value);
    else inbox.push(value);
  };
  socket.addEventListener('message', ({ data }) =>
    deliver(typeof data === 'string' ? { text: data } : { data: new Uint8Array(data) }),
  );
  socket.addEventListener('close', ({ code }) => deliver({ closed: code }));
  socket.binaryType = 'arraybuffer';
  socket.accept();
  const next = () =>
    new Promise<Received>((resolve) => {
      const ready = inbox.shift();
      if (ready) resolve(ready);
      else waiting.push(resolve);
    });
  const peer: Peer = {
    socket,
    next,
    async frame() {
      const received = await next();
      if (!('data' in received))
        throw new Error(`expected a frame, got ${JSON.stringify(received)}`);
      return received.data;
    },
    async closed() {
      for (;;) {
        const received = await next();
        if ('closed' in received) return received.closed;
      }
    },
  };
  peers.push(peer);
  return peer;
}

async function newHost() {
  const keys = await generateRelayHostKeys();
  const hostId = await relayHostId(keys.signing.publicKey);
  return { keys, hostId, stub: env.HOSTS.get(env.HOSTS.idFromName(hostId)) };
}
async function attach(hostId: string, keys: RelayHostKeys) {
  const host = await connect(`/v1/hosts/${hostId}/attach`);
  const challenge = decodeRelayHostFrame(await host.frame());
  if (challenge.type !== 'challenge') throw new Error('expected a challenge');
  host.socket.send(await relayAuthFrame(keys.signing.privateKey, challenge.nonce));
  const ready = decodeRelayHostFrame(await host.frame());
  expect(ready).toMatchObject({
    type: 'ready',
    limits: { maxClients: 2, maxFrame: RELAY_MAX_FRAME },
  });
  return host;
}
const hostEvent = async (host: Peer) => decodeRelayHostFrame(await host.frame());
const clientEvent = async (client: Peer) => decodeRelayClientFrame(await client.frame());
/** A client connected to an attached host, past READY and OPEN. */
async function join(hostId: string, host: Peer) {
  const client = await connect(`/v1/hosts/${hostId}/connect`);
  expect(await clientEvent(client)).toMatchObject({
    type: 'ready',
    limits: { bytesPerMinute: 200000 },
  });
  const opened = (await hostEvent(host)) as Extract<RelayHostEvent, { type: 'open' }>;
  expect(opened.type).toBe('open');
  return { client, clientId: opened.clientId };
}

it('answers health and refuses anything that is not this protocol', async () => {
  const health = await relay(new Request(`${ORIGIN}/health`), open);
  expect(await health.json()).toEqual({
    ok: true,
    service: 'jackalope-relay',
    push: { apns: false, fcm: false },
  });
  const { hostId } = await newHost();
  const cases: Array<[string, RequestInit, number, string]> = [
    ['/nothing', {}, 404, 'not_found'],
    ['/v1/hosts/short/connect', {}, 400, 'invalid_host'],
    [`/v1/hosts/${hostId}/connect`, {}, 426, 'upgrade_required'],
    [
      `/v1/hosts/${hostId}/connect`,
      { headers: { upgrade: 'websocket' } },
      400,
      'protocol_required',
    ],
    [`/v1/hosts/${hostId}/attach`, { method: 'POST' }, 405, 'method_not_allowed'],
  ];
  for (const [path, init, status, error] of cases) {
    const response = await relay(new Request(`${ORIGIN}${path}`, init), open);
    expect([path, response.status, await response.json()]).toEqual([path, status, { error }]);
    expect(response.headers.get('cache-control')).toBe('no-store');
  }
  const limited = await relay(new Request(`${ORIGIN}/v1/hosts/${hostId}/connect`), {
    ...open,
    HOST_LIMITER: deny,
  });
  expect([limited.status, limited.headers.get('retry-after')]).toEqual([429, '60']);
  const outside = await relay(new Request(`${ORIGIN}/v1/hosts/${hostId}/connect`), {
    ...open,
    ENVIRONMENT: 'production',
  });
  expect(await outside.json()).toEqual({ error: 'edge_identity_required' });
});

it('carries an end-to-end encrypted conversation it cannot read', async () => {
  const { keys, hostId } = await newHost();
  const host = await attach(hostId, keys);
  const { client, clientId } = await join(hostId, host);
  const relayed: Uint8Array[] = [];

  const hostSide = relayHostSession({
    hostId,
    noisePrivateKey: keys.noise.privateKey,
    send: (payload) => host.socket.send(relayHostData(clientId, payload)),
    handle: async (request) => ({
      status: 200,
      body: { path: request.path, token: request.token, echo: request.body },
    }),
  });
  const clientSide = await relayClientSession({
    hostId,
    hostKey: keys.noise.publicKey,
    send: (payload) => client.socket.send(relayClientData(payload)),
  });
  const pump = async (peer: Peer, receive: (payload: Uint8Array) => Promise<void>) => {
    for (;;) {
      const received = await peer.next();
      if (!('data' in received)) return;
      const event =
        peer === host ? decodeRelayHostFrame(received.data) : decodeRelayClientFrame(received.data);
      if (event.type !== 'data') continue;
      if ('clientId' in event) expect(event.clientId).toBe(clientId);
      relayed.push(event.payload);
      await receive(event.payload);
    }
  };
  void pump(host, (payload) => hostSide.receive(payload));
  void pump(client, (payload) => clientSide.receive(payload));

  const info = await clientSide.established;
  const reply = await clientSide.request({
    path: '/api/request',
    token: 'secret-device-token',
    body: { action: 'snapshot', text: 'private words '.repeat(9000) },
  });
  expect(reply).toMatchObject({
    status: 200,
    body: { path: '/api/request', token: 'secret-device-token', echo: { action: 'snapshot' } },
  });
  expect(hostSide.info?.shortCode).toBe(info.shortCode);
  const seen = new TextDecoder().decode(
    Uint8Array.from(relayed.flatMap((payload) => Array.from(payload))),
  );
  expect(relayed.length).toBeGreaterThan(4);
  expect(seen).not.toContain('secret-device-token');
  expect(seen).not.toContain('private words');
});

it('gives the mailbox only to the host that holds its key', async () => {
  const { keys, hostId } = await newHost();
  const stranger = await generateRelayHostKeys();

  const forged = await connect(`/v1/hosts/${hostId}/attach`);
  const challenge = (await hostEvent(forged)) as Extract<RelayHostEvent, { type: 'challenge' }>;
  forged.socket.send(await relayAuthFrame(stranger.signing.privateKey, challenge.nonce));
  expect(await forged.closed()).toBe(RELAY_CLOSE.authFailed);

  const replayed = await connect(`/v1/hosts/${hostId}/attach`);
  await replayed.frame();
  replayed.socket.send(await relayAuthFrame(keys.signing.privateKey, challenge.nonce));
  expect(await replayed.closed()).toBe(RELAY_CLOSE.authFailed);

  const impatient = await connect(`/v1/hosts/${hostId}/attach`);
  await impatient.frame();
  impatient.socket.send(relayHostData(1, Uint8Array.of(1, 2, 3)));
  expect(await impatient.closed()).toBe(RELAY_CLOSE.authFailed);

  // A socket that has not authenticated is not a host: clients wait for the real one.
  const silent = await connect(`/v1/hosts/${hostId}/attach`);
  await silent.frame();
  const client = await connect(`/v1/hosts/${hostId}/connect`);
  expect(await clientEvent(client)).toEqual({ type: 'waiting' });
  client.socket.send(relayClientData(Uint8Array.of(1)));
  expect(await client.closed()).toBe(RELAY_CLOSE.protocolError);

  const early = await connect(`/v1/hosts/${hostId}/connect`);
  expect(await clientEvent(early)).toEqual({ type: 'waiting' });
  const host = await attach(hostId, keys);
  const opened = await hostEvent(host);
  expect(opened.type).toBe('open');
  expect((await clientEvent(early)).type).toBe('ready');
  early.socket.send(relayClientData(Uint8Array.of(7, 7)));
  expect(await hostEvent(host)).toEqual({
    type: 'data',
    clientId: (opened as { clientId: number }).clientId,
    payload: Uint8Array.of(7, 7),
  });
});

it('enforces connection caps, frame sizes and the byte allowance', async () => {
  const { keys, hostId } = await newHost();
  const host = await attach(hostId, keys);
  const first = await join(hostId, host);
  const second = await join(hostId, host);
  const third = await relay(
    new Request(`${ORIGIN}/v1/hosts/${hostId}/connect`, {
      headers: { upgrade: 'websocket', 'sec-websocket-protocol': RELAY_SUBPROTOCOL },
    }),
    open,
  );
  expect([third.status, await third.json()]).toEqual([429, { error: 'host_busy' }]);

  first.client.socket.send(new Uint8Array(RELAY_MAX_FRAME + 1));
  expect(await first.client.closed()).toBe(RELAY_CLOSE.frameTooLarge);
  expect(await hostEvent(host)).toEqual({
    type: 'close',
    clientId: first.clientId,
    code: RELAY_CLOSE.frameTooLarge,
  });

  // 200,000 bytes a minute in the test configuration: the fourth 60,000-byte frame overdraws it.
  const chunk = relayClientData(new Uint8Array(60_000));
  for (let sent = 0; sent < 4; sent++) second.client.socket.send(chunk);
  for (let sent = 0; sent < 3; sent++) expect((await hostEvent(host)).type).toBe('data');
  expect(await hostEvent(host)).toEqual({
    type: 'close',
    clientId: second.clientId,
    code: RELAY_CLOSE.budget,
  });
  expect(await second.client.closed()).toBe(RELAY_CLOSE.budget);

  // The allowance is per direction and per connection: a new client is not affected.
  const fresh = await join(hostId, host);
  const down = relayHostData(fresh.clientId, new Uint8Array(60_000));
  for (let sent = 0; sent < 4; sent++) host.socket.send(down);
  for (let sent = 0; sent < 3; sent++) expect((await clientEvent(fresh.client)).type).toBe('data');
  expect(await fresh.client.closed()).toBe(RELAY_CLOSE.budget);
  expect(await hostEvent(host)).toMatchObject({ type: 'close', code: RELAY_CLOSE.budget });

  const texting = await join(hostId, host);
  texting.client.socket.send('hello');
  expect(await texting.client.closed()).toBe(RELAY_CLOSE.protocolError);
  host.socket.send(Uint8Array.of(0x7f, 1, 2));
  expect(await host.closed()).toBe(RELAY_CLOSE.protocolError);
});

it('keeps every connection across hibernation and answers pings without waking', async () => {
  const { keys, hostId, stub } = await newHost();
  const host = await attach(hostId, keys);
  const { client, clientId } = await join(hostId, host);
  const state = await runInDurableObject(stub, (_, ctx) =>
    ctx.getWebSockets().map((socket) => socket.deserializeAttachment() as Record<string, unknown>),
  );
  expect(state).toEqual(
    expect.arrayContaining([
      expect.objectContaining({ role: 'host', hostId, ready: true, nonce: '' }),
      expect.objectContaining({ role: 'client', id: clientId, open: true }),
    ]),
  );

  await evictDurableObject(stub);
  client.socket.send(relayClientData(Uint8Array.of(1, 2, 3)));
  expect(await hostEvent(host)).toEqual({
    type: 'data',
    clientId,
    payload: Uint8Array.of(1, 2, 3),
  });
  await evictDurableObject(stub);
  host.socket.send(relayHostData(clientId, Uint8Array.of(4, 5)));
  expect(await clientEvent(client)).toEqual({ type: 'data', payload: Uint8Array.of(4, 5) });
  await evictDurableObject(stub);
  client.socket.send('ping');
  expect(await client.next()).toEqual({ text: 'pong' });
  host.socket.send('ping');
  expect(await host.next()).toEqual({ text: 'pong' });
  // The runtime answered both pings itself: the mailbox is still asleep.
  await expect(evictDurableObject(stub)).rejects.toThrow('not currently running');

  host.socket.send(relayHostClose(clientId, RELAY_CLOSE.refused));
  expect(await client.closed()).toBe(RELAY_CLOSE.refused);
});

it('closes idle and expired clients and hosts that never authenticate', async () => {
  const { keys, hostId, stub } = await newHost();
  const host = await attach(hostId, keys);
  const idle = await join(hostId, host);
  const old = await join(hostId, host);
  const pending = await connect(`/v1/hosts/${hostId}/attach`);
  await pending.frame();

  expect(await runDurableObjectAlarm(stub)).toBe(true);
  await runInDurableObject(stub, (_, ctx) => {
    for (const socket of ctx.getWebSockets()) {
      const state = socket.deserializeAttachment() as Record<string, number | string | boolean>;
      if (state.id === idle.clientId) state.active = Date.now() - 301_000;
      if (state.id === old.clientId) state.since = Date.now() - 86_401_000;
      if (state.role === 'host' && !state.ready) state.since = Date.now() - 11_000;
      socket.serializeAttachment(state);
    }
  });
  expect(await runDurableObjectAlarm(stub)).toBe(true);
  expect(await idle.client.closed()).toBe(RELAY_CLOSE.idle);
  expect(await old.client.closed()).toBe(RELAY_CLOSE.expired);
  expect(await pending.closed()).toBe(RELAY_CLOSE.authFailed);
  const told = [await hostEvent(host), await hostEvent(host)];
  expect(told).toEqual(
    expect.arrayContaining([
      { type: 'close', clientId: idle.clientId, code: RELAY_CLOSE.idle },
      { type: 'close', clientId: old.clientId, code: RELAY_CLOSE.expired },
    ]),
  );
  // Nothing left to time out, so nothing wakes the mailbox again.
  expect(await runDurableObjectAlarm(stub)).toBe(false);
});

it('ends client sessions when the host is replaced or leaves', async () => {
  const { keys, hostId } = await newHost();
  const first = await attach(hostId, keys);
  const bound = await join(hostId, first);
  const second = await attach(hostId, keys);
  expect(await first.closed()).toBe(RELAY_CLOSE.replaced);
  expect(await bound.client.closed()).toBe(RELAY_CLOSE.hostDisconnected);

  const next = await join(hostId, second);
  next.client.socket.close(1000);
  expect(await hostEvent(second)).toEqual({ type: 'close', clientId: next.clientId, code: 1000 });
  const last = await join(hostId, second);
  second.socket.close(1000);
  expect(await last.client.closed()).toBe(RELAY_CLOSE.hostDisconnected);
});

async function signed(
  keys: RelayHostKeys,
  method: string,
  path: string,
  body: unknown,
  bindings: Env,
  timestamp = Date.now(),
) {
  const url = `${ORIGIN}${path}`;
  const text = body === undefined ? '' : JSON.stringify(body);
  const authorization = await signRelayRequest({
    method,
    url,
    body: text,
    signingPrivateKey: keys.signing.privateKey,
    timestamp,
  });
  const response = await relay(
    new Request(url, { method, headers: { authorization }, body: text || undefined }),
    bindings,
  );
  return { status: response.status, body: (await response.json()) as never, authorization };
}
function pem(der: ArrayBuffer) {
  return `-----BEGIN PRIVATE KEY-----\n${btoa(String.fromCharCode(...new Uint8Array(der)))}\n-----END PRIVATE KEY-----`;
}
async function pushBindings(): Promise<Env> {
  const apple = (await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
    'sign',
  ])) as CryptoKeyPair;
  const google = (await crypto.subtle.generateKey(
    {
      name: 'RSASSA-PKCS1-v1_5',
      modulusLength: 2048,
      publicExponent: Uint8Array.of(1, 0, 1),
      hash: 'SHA-256',
    },
    true,
    ['sign'],
  )) as CryptoKeyPair;
  return {
    ...open,
    APNS_KEY_ID: 'TESTKEY123',
    APNS_TEAM_ID: 'TESTTEAM12',
    APNS_TOPIC: 'dev.jackalope.test',
    APNS_PRIVATE_KEY: pem(
      (await crypto.subtle.exportKey('pkcs8', apple.privateKey)) as ArrayBuffer,
    ),
    FCM_SERVICE_ACCOUNT: JSON.stringify({
      project_id: 'synthetic-project',
      client_email: 'push@synthetic-project.invalid',
      private_key: pem((await crypto.subtle.exportKey('pkcs8', google.privateKey)) as ArrayBuffer),
    }),
  };
}
const APPLE_TOKEN = 'ab'.repeat(32);
const ANDROID_TOKEN = 'synthetic-fcm-registration-token:APA91b-0123456789';

it('says push is not configured until provider credentials exist', async () => {
  const { keys, hostId } = await newHost();
  const base = `/v1/hosts/${hostId}/push`;
  const register = await signed(
    keys,
    'PUT',
    `${base}/devices/phone`,
    { platform: 'apns', token: APPLE_TOKEN },
    open,
  );
  expect(register).toMatchObject({ status: 503, body: { error: 'push_not_configured' } });
  const send = await signed(keys, 'POST', `${base}/send`, { category: 'needs-you' }, open);
  expect(send).toMatchObject({ status: 503, body: { error: 'push_not_configured' } });
  // Unpairing still works, so a gateway that lost its credentials can be cleaned up.
  expect(await signed(keys, 'DELETE', `${base}/devices/phone`, undefined, open)).toMatchObject({
    status: 200,
  });
});

it('registers, sends to and forgets push devices only for the signing host', async () => {
  const bindings = await pushBindings();
  const { keys, hostId, stub } = await newHost();
  const stranger = await generateRelayHostKeys();
  const base = `/v1/hosts/${hostId}/push`;
  const apple = { platform: 'apns', token: APPLE_TOKEN, environment: 'sandbox' };
  const android = { platform: 'fcm', token: ANDROID_TOKEN };
  let now = Date.now();
  const call = (method: string, path: string, body?: unknown, signer = keys) =>
    signed(signer, method, `${base}${path}`, body, bindings, now++);

  expect(await call('PUT', '/devices/iphone', apple, stranger)).toMatchObject({
    status: 401,
    body: { error: 'host_signature_invalid' },
  });
  const unsigned = await relay(
    new Request(`${ORIGIN}${base}/devices/iphone`, { method: 'PUT', body: JSON.stringify(apple) }),
    bindings,
  );
  expect(unsigned.status).toBe(401);
  expect(
    await signed(keys, 'PUT', `${base}/devices/iphone`, apple, bindings, Date.now() - 600_000),
  ).toMatchObject({ status: 401, body: { error: 'host_signature_expired' } });
  expect(await call('PUT', '/devices/iphone', { platform: 'apns', token: 'short' })).toMatchObject({
    status: 400,
    body: { error: 'invalid_request' },
  });

  const registered = await call('PUT', '/devices/iphone', apple);
  expect(registered).toMatchObject({ status: 200, body: { ok: true } });
  const again = await relay(
    new Request(`${ORIGIN}${base}/devices/iphone`, {
      method: 'PUT',
      headers: { authorization: registered.authorization },
      body: JSON.stringify(apple),
    }),
    bindings,
  );
  expect([again.status, await again.json()]).toEqual([401, { error: 'host_signature_replayed' }]);
  expect(await call('PUT', '/devices/pixel', android)).toMatchObject({ status: 200 });
  const listed = (await call('GET', '/devices')).body as PushDeviceList;
  expect(listed.devices.map(({ deviceId, platform }) => [deviceId, platform])).toEqual([
    ['iphone', 'apns'],
    ['pixel', 'fcm'],
  ]);
  expect(JSON.stringify(listed)).not.toContain(APPLE_TOKEN);

  const requests: Array<{ url: string; headers: Headers; body: string }> = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
    const request = new Request(input as RequestInfo, init);
    requests.push({
      url: request.url,
      headers: request.headers,
      body: new TextDecoder().decode(await request.arrayBuffer()),
    });
    if (new URL(request.url).hostname === 'oauth2.googleapis.com')
      return Response.json({ access_token: 'synthetic-access', expires_in: 3600 });
    if (new URL(request.url).hostname === 'fcm.googleapis.com')
      return Response.json(
        { error: { status: 'NOT_FOUND', details: [{ errorCode: 'UNREGISTERED' }] } },
        { status: 404 },
      );
    return new Response(null, { status: 200 });
  });
  const sealed = toBase64Url(await sealPush(new Uint8Array(32).fill(7), { title: 'Review ready' }));
  expect(
    await call('POST', '/send', { category: 'needs-you', text: 'x', sealed: '***' }),
  ).toMatchObject({
    status: 400,
  });
  const sent = (await call('POST', '/send', { category: 'needs-you', sealed, collapseId: 'run-1' }))
    .body as PushSendResult;
  expect(sent.results).toEqual([
    { deviceId: 'iphone', status: 'sent' },
    { deviceId: 'pixel', status: 'unregistered' },
  ]);

  const toApple = requests.find(({ url }) => new URL(url).hostname.endsWith('.push.apple.com'));
  expect(toApple?.url).toBe(`https://api.sandbox.push.apple.com/3/device/${APPLE_TOKEN}`);
  expect(toApple?.headers.get('apns-topic')).toBe('dev.jackalope.test');
  expect(toApple?.headers.get('apns-collapse-id')).toBe('run-1');
  const [header, claims, signature] = (toApple?.headers.get('authorization') ?? '')
    .replace('bearer ', '')
    .split('.');
  expect(JSON.parse(atob(header))).toEqual({ alg: 'ES256', kid: 'TESTKEY123' });
  expect(JSON.parse(atob(claims))).toMatchObject({ iss: 'TESTTEAM12' });
  expect(signature).toHaveLength(86);
  expect(JSON.parse(toApple?.body ?? '')).toEqual({
    aps: {
      alert: { title: 'Jackalope', body: 'Work needs you' },
      sound: 'default',
      category: 'needs-you',
      'thread-id': hostId,
      'mutable-content': 1,
    },
    host: hostId,
    sealed,
  });
  const toGoogle = requests.find(({ url }) => new URL(url).hostname === 'fcm.googleapis.com');
  expect(toGoogle?.url).toBe(
    'https://fcm.googleapis.com/v1/projects/synthetic-project/messages:send',
  );
  expect(toGoogle?.headers.get('authorization')).toBe('Bearer synthetic-access');
  const { message } = JSON.parse(toGoogle?.body ?? '');
  expect(message).toMatchObject({ token: ANDROID_TOKEN, data: { host: hostId, sealed } });
  expect(message.notification).toBeUndefined();

  // The provider no longer knows the Android token, so the gateway dropped it.
  const after = (await call('GET', '/devices')).body as PushDeviceList;
  expect(after.devices.map(({ deviceId }) => deviceId)).toEqual(['iphone']);
  expect(await call('DELETE', '/devices/iphone')).toMatchObject({ status: 200 });
  expect(((await call('GET', '/devices')).body as PushDeviceList).devices).toEqual([]);
  const rows = await runInDurableObject(stub, (_, ctx) =>
    ctx.storage.sql.exec('SELECT COUNT(*) AS count FROM push_devices').one(),
  );
  expect(rows).toEqual({ count: 0 });

  const limited = await signed(keys, 'GET', `${base}/devices`, undefined, {
    ...bindings,
    PUSH_LIMITER: deny,
  });
  expect(limited).toMatchObject({ status: 429, body: { error: 'rate_limited' } });
});
