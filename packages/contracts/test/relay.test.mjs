import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import test from 'node:test';
import {
  CHANNEL_FRAME,
  CHANNEL_MAX_CHUNK,
  CHANNEL_MAX_STREAMS,
  channelAssembler,
  channelMessageFrames,
  decodeChannelFrame,
  decodeRelayClientFrame,
  decodeRelayHostFrame,
  decodeRelayOffer,
  ed25519PublicKey,
  encodeRelayOffer,
  fromBase64Url,
  fromHex,
  generateRelayHostKeys,
  noiseInitiator,
  noiseResponder,
  openPush,
  RELAY_CLOSE,
  RELAY_FRAME,
  relayAuthFrame,
  relayClientData,
  relayClientSession,
  relayConnectUrl,
  relayHostClose,
  relayHostData,
  relayHostId,
  relayHostSession,
  relayPacer,
  relayPrologue,
  relayShortCode,
  sealPush,
  signRelayRequest,
  toBase64Url,
  toHex,
  verifyRelayAuthFrame,
  verifyRelayRequest,
  x25519PublicKey,
} from '../src/relay.ts';

const vectorsFile = new URL('./relay-vectors.json', import.meta.url);
const vectors = JSON.parse(readFileSync(vectorsFile, 'utf8'));
const text = (value) => new TextEncoder().encode(value);

/** Everything in relay-vectors.json except the published Noise vector, recomputed. */
async function computeVectors(input) {
  const signingPublicKey = await ed25519PublicKey(fromHex(input.host.signingPrivateKey));
  const noisePublicKey = await x25519PublicKey(fromHex(input.host.noisePrivateKey));
  const hostId = await relayHostId(signingPublicKey);
  const authFrame = await relayAuthFrame(
    fromHex(input.host.signingPrivateKey),
    fromHex(input.attach.nonce),
  );
  const authorization = await signRelayRequest({
    ...input.request,
    signingPrivateKey: fromHex(input.host.signingPrivateKey),
  });

  const wire = { client: [], host: [] };
  const host = relayHostSession({
    hostId,
    noisePrivateKey: fromHex(input.host.noisePrivateKey),
    ephemeral: fromHex(input.channel.hostEphemeral),
    send: (payload) => wire.host.push(payload),
    handle: async () => input.channel.response,
  });
  const client = await relayClientSession({
    hostId,
    hostKey: noisePublicKey,
    ephemeral: fromHex(input.channel.clientEphemeral),
    send: (payload) => wire.client.push(payload),
  });
  await host.receive(wire.client[0]);
  await client.receive(wire.host[0]);
  const { handshakeHash, shortCode } = await client.established;
  const pending = client.request(input.channel.request);
  while (wire.client.length < 2) await new Promise((resolve) => setTimeout(resolve, 1));
  await host.receive(wire.client[1]);
  while (wire.host.length < 2) await new Promise((resolve) => setTimeout(resolve, 1));
  await client.receive(wire.host[1]);
  assert.deepEqual(await pending, input.channel.response);

  return {
    host: {
      signingPublicKey: toHex(signingPublicKey),
      noisePublicKey: toHex(noisePublicKey),
      hostId,
    },
    attach: { authFrame: toHex(authFrame) },
    request: { authorization },
    channel: {
      prologue: toHex(relayPrologue(hostId)),
      message1: toHex(wire.client[0]),
      message2: toHex(wire.host[0]),
      handshakeHash: toHex(handshakeHash),
      shortCode,
      requestFrame: toHex(channelMessageFrames(CHANNEL_FRAME.request, 1, input.channel.request)[0]),
      requestCiphertext: toHex(wire.client[1]),
      responseFrame: toHex(
        channelMessageFrames(CHANNEL_FRAME.response, 1, input.channel.response)[0],
      ),
      responseCiphertext: toHex(wire.host[1]),
    },
    relayFrames: {
      hostData: toHex(relayHostData(0x01020304, fromHex('aabbcc'))),
      hostClose: toHex(relayHostClose(0x01020304, RELAY_CLOSE.refused)),
      clientData: toHex(relayClientData(fromHex('aabbcc'))),
    },
    push: {
      sealed: toHex(
        await sealPush(fromHex(input.push.key), input.push.value, fromHex(input.push.nonce)),
      ),
    },
    offer: {
      encoded: encodeRelayOffer({ ...input.offer, hostId, hostKey: toBase64Url(noisePublicKey) }),
    },
  };
}

test('the Noise core reproduces the published cacophony vector', async () => {
  const vector = vectors.noise;
  const initiator = await noiseInitiator({
    remoteStatic: fromHex(vector.init_remote_static),
    prologue: fromHex(vector.init_prologue),
    ephemeral: fromHex(vector.init_ephemeral),
  });
  const responder = await noiseResponder({
    staticPrivateKey: fromHex(vector.resp_static),
    prologue: fromHex(vector.resp_prologue),
    ephemeral: fromHex(vector.resp_ephemeral),
  });
  const [first, second, ...rest] = vector.messages;
  const one = await initiator.writeMessage(fromHex(first.payload));
  assert.equal(toHex(one), first.ciphertext);
  assert.equal(toHex(await responder.readMessage(one)), first.payload);
  const two = await responder.writeMessage(fromHex(second.payload));
  assert.equal(toHex(two.message), second.ciphertext);
  const done = await initiator.readMessage(two.message);
  assert.equal(toHex(done.payload), second.payload);
  assert.equal(toHex(done.transport.handshakeHash), vector.handshake_hash);
  for (const [index, message] of rest.entries()) {
    const [from, to] =
      index % 2 === 0 ? [done.transport, two.transport] : [two.transport, done.transport];
    const sealed = await from.encrypt(fromHex(message.payload));
    assert.equal(toHex(sealed), message.ciphertext);
    assert.equal(toHex(await to.decrypt(sealed)), message.payload);
  }
});

test('the protocol vectors a native implementation is checked against still hold', async () => {
  const expected = await computeVectors(vectors.input);
  // After a deliberate protocol change: RELAY_VECTORS=write node --test test/relay.test.mjs
  if (process.env.RELAY_VECTORS === 'write')
    writeFileSync(vectorsFile, `${JSON.stringify({ ...vectors, expected }, null, 2)}\n`);
  else assert.deepEqual(expected, vectors.expected);
});

test('a host proves its key to the relay and nobody else can claim its id', async () => {
  const keys = await generateRelayHostKeys();
  const other = await generateRelayHostKeys();
  const hostId = await relayHostId(keys.signing.publicKey);
  const nonce = crypto.getRandomValues(new Uint8Array(32));
  const frame = await relayAuthFrame(keys.signing.privateKey, nonce);
  assert.equal(await verifyRelayAuthFrame(frame, hostId, nonce), true);
  assert.equal(await verifyRelayAuthFrame(frame, hostId, new Uint8Array(32)), false);
  assert.equal(
    await verifyRelayAuthFrame(
      await relayAuthFrame(other.signing.privateKey, nonce),
      hostId,
      nonce,
    ),
    false,
  );
  const forged = frame.slice();
  forged.set(other.signing.publicKey, 1);
  assert.equal(await verifyRelayAuthFrame(forged, hostId, nonce), false);
});

test('signed requests bind the method, address, time and body', async () => {
  const keys = await generateRelayHostKeys();
  const hostId = await relayHostId(keys.signing.publicKey);
  const url = `https://relay.example/v1/hosts/${hostId}/push/send`;
  const body = text('{"category":"needs-you"}');
  const authorization = await signRelayRequest({
    method: 'POST',
    url,
    body,
    signingPrivateKey: keys.signing.privateKey,
    timestamp: 1_800_000_000_000,
  });
  const request = { method: 'POST', url, body, authorization };
  assert.deepEqual(await verifyRelayRequest(request), { hostId, timestamp: 1_800_000_000_000 });
  assert.equal(await verifyRelayRequest({ ...request, method: 'DELETE' }), null);
  assert.equal(await verifyRelayRequest({ ...request, url: `${url}x` }), null);
  assert.equal(
    await verifyRelayRequest({ ...request, url: url.replace('example', 'other') }),
    null,
  );
  assert.equal(await verifyRelayRequest({ ...request, body: text('{}') }), null);
  assert.equal(
    await verifyRelayRequest({ ...request, authorization: authorization.replace('.18', '.19') }),
    null,
  );
  assert.equal(await verifyRelayRequest({ ...request, authorization: null }), null);
});

/** Passes a payload on, unless the test's stand-in for the relay returns null to drop it. */
function deliver(interfere, payload, receive) {
  const bytes = interfere ? interfere(payload) : payload;
  if (bytes) receive(bytes).catch(() => undefined);
}
async function channel(handle, overrides = {}) {
  const keys = await generateRelayHostKeys();
  const hostId = await relayHostId(keys.signing.publicKey);
  const events = [];
  let client;
  const host = relayHostSession({
    hostId,
    noisePrivateKey: keys.noise.privateKey,
    send: (payload) => deliver(overrides.toClient, payload, (bytes) => client.receive(bytes)),
    handle,
  });
  client = await relayClientSession({
    hostId: overrides.hostId ?? hostId,
    hostKey: overrides.hostKey ?? keys.noise.publicKey,
    send: (payload) => deliver(overrides.toHost, payload, (bytes) => host.receive(bytes)),
    onEvent: (event) => events.push(event),
  });
  return { client, host, events, keys, hostId };
}

test('requests and responses of any size cross the channel and correlate by stream', async () => {
  const large = 'x'.repeat(CHANNEL_MAX_CHUNK * 2 + 17);
  const { client, host, events } = await channel(async (request) => {
    if (request.body.action === 'slow') await new Promise((resolve) => setTimeout(resolve, 20));
    return { status: 200, body: { echo: request.body, token: request.token ?? null } };
  });
  const info = await client.established;
  assert.match(info.shortCode, /^\d{6}$/);
  assert.equal(host.info.shortCode, info.shortCode);
  const [slow, fast, big] = await Promise.all([
    client.request({ path: '/api/request', token: 'device', body: { action: 'slow' } }),
    client.request({ path: '/api/request', body: { action: 'fast' } }),
    client.request({ path: '/api/request', body: { action: 'big', text: large } }),
  ]);
  assert.deepEqual(slow, { status: 200, body: { echo: { action: 'slow' }, token: 'device' } });
  assert.deepEqual(fast.body, { echo: { action: 'fast' }, token: null });
  assert.equal(big.body.echo.text, large);
  await client.ping();
  await host.notify({ changed: 'snapshot' });
  await client.ping();
  assert.deepEqual(events, [{ changed: 'snapshot' }]);
});

test('a failing handler resets only its own stream', async () => {
  const { client } = await channel(async (request) => {
    if (request.body === 'fail') throw new Error('private detail');
    return { status: 200, body: 'ok' };
  });
  await assert.rejects(client.request({ path: '/api/request', body: 'fail' }), {
    code: 'request_failed',
  });
  assert.deepEqual(await client.request({ path: '/api/request', body: 'fine' }), {
    status: 200,
    body: 'ok',
  });
});

test('a client that pinned another key or host id never gets a session', async () => {
  const stranger = await generateRelayHostKeys();
  for (const overrides of [
    { hostKey: stranger.noise.publicKey },
    { hostId: await relayHostId(stranger.signing.publicKey) },
  ]) {
    const { client, host } = await channel(async () => ({ status: 200, body: null }), overrides);
    await assert.rejects(Promise.race([client.established, timeout(200)]), /timeout/);
    assert.equal(host.info, null);
  }
});
const timeout = (ms) =>
  new Promise((_, reject) => setTimeout(() => reject(new Error('timeout')), ms));

test('tampered, replayed and dropped frames end the session', async () => {
  for (const mode of ['tamper', 'replay', 'drop']) {
    let seen = 0;
    let previous;
    const { client } = await channel(async () => ({ status: 200, body: null }), {
      toClient(payload) {
        seen += 1;
        // The first payload is the handshake reply; interfere with the responses after it.
        if (seen === 2) previous = payload;
        if (seen !== 3) return payload;
        if (mode === 'replay') return previous;
        if (mode === 'drop') return null;
        const changed = payload.slice();
        changed[changed.length - 1] ^= 1;
        return changed;
      },
    });
    await client.established;
    await client.request({ path: '/api/request', body: 1 });
    const second = client.request({ path: '/api/request', body: 2 });
    if (mode === 'drop') {
      // The relay lost one message: the next one no longer decrypts.
      const third = client.request({ path: '/api/request', body: 3 });
      await assert.rejects(third, { code: 'decrypt_failed' });
    }
    await assert.rejects(second, { code: 'decrypt_failed' });
    await assert.rejects(client.request({ path: '/api/request', body: 4 }), {
      code: 'decrypt_failed',
    });
  }
});

test('frames, limits and offers round-trip and reject malformed input', async () => {
  assert.deepEqual(decodeRelayHostFrame(relayHostData(9, fromHex('0102'))), {
    type: 'data',
    clientId: 9,
    payload: fromHex('0102'),
  });
  assert.deepEqual(decodeRelayHostFrame(Uint8Array.of(RELAY_FRAME.open, 0, 0, 0, 5)), {
    type: 'open',
    clientId: 5,
  });
  assert.deepEqual(decodeRelayHostFrame(relayHostClose(5, RELAY_CLOSE.idle)), {
    type: 'close',
    clientId: 5,
    code: RELAY_CLOSE.idle,
  });
  assert.deepEqual(decodeRelayClientFrame(relayClientData(fromHex('ff'))), {
    type: 'data',
    payload: fromHex('ff'),
  });
  assert.deepEqual(decodeRelayClientFrame(Uint8Array.of(RELAY_FRAME.waiting)), { type: 'waiting' });
  assert.throws(() => decodeRelayHostFrame(Uint8Array.of(0x7f)), { code: 'invalid_frame' });
  assert.throws(() => decodeChannelFrame(Uint8Array.of(1, 2, 0, 0, 0, 1)), {
    code: 'invalid_frame',
  });

  const assembler = channelAssembler();
  for (let stream = 1; stream <= CHANNEL_MAX_STREAMS * 2; stream += 2)
    assembler.push({ type: CHANNEL_FRAME.request, stream, fin: false, body: text('"') });
  assert.throws(
    () => assembler.push({ type: CHANNEL_FRAME.request, stream: 99, fin: false, body: text('"') }),
    { code: 'too_many_streams' },
  );

  const keys = await generateRelayHostKeys();
  const offer = {
    v: 1,
    relay: 'wss://relay.jackalope.dev',
    hostId: await relayHostId(keys.signing.publicKey),
    hostKey: toBase64Url(keys.noise.publicKey),
    code: 'ABCDEFGHJK',
    direct: ['https://desk.example.ts.net:8443'],
    expiresAt: 1_800_000_000_000,
  };
  const encoded = encodeRelayOffer(offer);
  assert.deepEqual(decodeRelayOffer(encoded), offer);
  assert.deepEqual(decodeRelayOffer(`https://jackalope.dev/pair/#p=${encoded}`), offer);
  assert.equal(
    relayConnectUrl(offer.relay, offer.hostId),
    `wss://relay.jackalope.dev/v1/hosts/${offer.hostId}/connect`,
  );
  assert.throws(() => encodeRelayOffer({ ...offer, relay: 'ws://relay.example' }), {
    code: 'invalid_offer',
  });
  assert.throws(() => decodeRelayOffer('not-an-offer'), { code: 'invalid_offer' });
  assert.equal(fromBase64Url(offer.hostKey).byteLength, 32);
  assert.match(await relayShortCode(new Uint8Array(32)), /^\d{6}$/);
});

test('the pacer keeps a sender inside the relay allowance', () => {
  const pacer = relayPacer(6_000_000, 0);
  assert.equal(pacer.reserve(4_000_000, 0), 0);
  assert.equal(pacer.reserve(500_000, 0), 0);
  assert.equal(pacer.reserve(100_000, 0), 1000);
  assert.equal(pacer.reserve(100_000, 2000), 0);
});

test('sealed push payloads open only with the device key', async () => {
  const key = crypto.getRandomValues(new Uint8Array(32));
  const sealed = await sealPush(key, { title: 'Review ready', runId: 'r1' });
  assert.deepEqual(await openPush(key, sealed), { title: 'Review ready', runId: 'r1' });
  await assert.rejects(openPush(new Uint8Array(32), sealed), { code: 'decrypt_failed' });
  await assert.rejects(sealPush(key, { text: 'x'.repeat(4000) }), { code: 'message_too_large' });
});
