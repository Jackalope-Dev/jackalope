import assert from 'node:assert/strict';
import test from 'node:test';
import { channelConfig, RELAY_URL, releaseChannelConfig } from './channels.mjs';

test('local builds have no community transport; trusted endpoints must match both channels', () => {
  assert.deepEqual(channelConfig('beta'), { channel: 'beta' });
  const endpoints = {
    stableEndpoint: 'https://api.example/updates/stable/latest.json',
    betaEndpoint: 'https://beta.example/updates/beta/latest.json',
  };
  assert.equal(channelConfig('beta', endpoints).channel, 'beta');
  for (const values of [
    { serviceUrl: 'http://api.example' },
    { serviceUrl: 'https://secret@api.example' },
    { serviceUrl: 'https://api.example?secret=x' },
    { accountServiceUrl: 'http://api.example' },
    { accountWebUrl: 'https://example.com/access/' },
    { accountServiceUrl: 'https://secret@api.example' },
    { stableEndpoint: endpoints.betaEndpoint },
    { stableEndpoint: endpoints.stableEndpoint },
  ])
    assert.throws(() => channelConfig('stable', values));
  assert.throws(() => channelConfig('internal'));
});

test('the relay address ships only as a wss origin', () => {
  assert.equal(
    channelConfig('beta', { relayUrl: 'wss://relay.example/' }).relayUrl,
    'wss://relay.example',
  );
  for (const relayUrl of [
    'ws://relay.example',
    'https://relay.example',
    'wss://secret@relay.example',
    'wss://relay.example/v1',
    'wss://relay.example?x=1',
  ])
    assert.throws(() => channelConfig('beta', { relayUrl }));
});

test('release builds carry the public relay unless another is named', () => {
  assert.equal(releaseChannelConfig('beta').relayUrl, RELAY_URL);
  assert.equal(
    releaseChannelConfig('beta', { relayUrl: 'wss://relay.example' }).relayUrl,
    'wss://relay.example',
  );
  assert.equal(channelConfig('beta').relayUrl, undefined);
});
