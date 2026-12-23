import {
  isRelayHostId,
  PUSH_MAX_SEALED,
  type PushRegistration,
  type PushSendRequest,
  type PushSendResult,
  RELAY_REQUEST_SKEW_MS,
  RELAY_SUBPROTOCOL,
  verifyRelayRequest,
} from '@jackalope/contracts/relay';
import type { HostMailbox } from './host';
import { PUSH_CATEGORIES, pushConfigured, sendPush } from './push';
import { errorResponse, json, ServiceError } from './respond';

export { HostMailbox } from './host';

const ROUTE = /^\/v1\/hosts\/([^/]+)\/(attach|connect|push\/send|push\/devices(?:\/([^/]+))?)$/;
const NAME = /^[A-Za-z0-9_-]{1,64}$/;
const BODY_LIMIT = 8192;

async function limit(limiter: RateLimit, key: string) {
  if (!(await limiter.limit({ key })).success) throw new ServiceError(429, 'rate_limited');
}
function address(request: Request, env: Env) {
  const value = request.headers.get('cf-connecting-ip');
  if (!value && env.ENVIRONMENT !== 'local') throw new ServiceError(403, 'edge_identity_required');
  return value ?? 'local';
}
function replayed<T>(result: T | 'replayed'): T {
  if (result === 'replayed') throw new ServiceError(401, 'host_signature_replayed');
  return result;
}
function object(text: string): Record<string, unknown> {
  try {
    const value: unknown = JSON.parse(text);
    if (value && typeof value === 'object' && !Array.isArray(value))
      return value as Record<string, unknown>;
  } catch {
    // Reported below.
  }
  throw new ServiceError(400, 'invalid_request');
}
function registration(text: string): PushRegistration {
  const { platform, token, environment } = object(text);
  const shape =
    platform === 'apns' ? /^[0-9a-f]{64,200}$/i : platform === 'fcm' ? /^[\w:.-]{32,1024}$/ : null;
  if (
    !shape ||
    typeof token !== 'string' ||
    !shape.test(token) ||
    (environment !== undefined && environment !== 'production' && environment !== 'sandbox')
  )
    throw new ServiceError(400, 'invalid_request');
  return { platform: platform as PushRegistration['platform'], token, environment };
}
function sendRequest(text: string): PushSendRequest {
  const { devices, category, sealed, collapseId } = object(text);
  if (
    !PUSH_CATEGORIES.includes(category as never) ||
    (devices !== undefined &&
      (!Array.isArray(devices) ||
        devices.length > 64 ||
        !devices.every((id) => typeof id === 'string' && NAME.test(id)))) ||
    (sealed !== undefined &&
      (typeof sealed !== 'string' ||
        !/^[A-Za-z0-9_-]+$/.test(sealed) ||
        sealed.length > Math.ceil((PUSH_MAX_SEALED * 4) / 3))) ||
    (collapseId !== undefined && (typeof collapseId !== 'string' || !NAME.test(collapseId)))
  )
    throw new ServiceError(400, 'invalid_request');
  return { devices, category, sealed, collapseId } as PushSendRequest;
}

function socket(request: Request, env: Env, hostId: string, action: string) {
  if (request.method !== 'GET') throw new ServiceError(405, 'method_not_allowed');
  if (request.headers.get('upgrade')?.toLowerCase() !== 'websocket')
    throw new ServiceError(426, 'upgrade_required');
  const offered = (request.headers.get('sec-websocket-protocol') ?? '')
    .split(',')
    .map((value) => value.trim());
  if (!offered.includes(RELAY_SUBPROTOCOL)) throw new ServiceError(400, 'protocol_required');
  return env.HOSTS.get(env.HOSTS.idFromName(hostId)).fetch(
    new Request(`https://relay/v1/hosts/${hostId}/${action}`, request),
  );
}

async function push(request: Request, env: Env, hostId: string, action: string, device?: string) {
  if (request.headers.has('content-encoding'))
    throw new ServiceError(415, 'encoding_not_supported');
  const declared = Number(request.headers.get('content-length') ?? 0);
  if (!(declared <= BODY_LIMIT)) throw new ServiceError(413, 'payload_too_large');
  const body = new Uint8Array(await request.arrayBuffer());
  if (body.byteLength > BODY_LIMIT) throw new ServiceError(413, 'payload_too_large');
  const signed = await verifyRelayRequest({
    method: request.method,
    url: request.url,
    body,
    authorization: request.headers.get('authorization'),
  });
  if (!signed || signed.hostId !== hostId) throw new ServiceError(401, 'host_signature_invalid');
  if (Math.abs(Date.now() - signed.timestamp) > RELAY_REQUEST_SKEW_MS)
    throw new ServiceError(401, 'host_signature_expired');
  await limit(env.PUSH_LIMITER, hostId);

  const configured = pushConfigured(env);
  const mailbox = (env.HOSTS as DurableObjectNamespace<HostMailbox>).get(
    env.HOSTS.idFromName(hostId),
  );
  const text = new TextDecoder().decode(body);
  const { method } = request;
  if (action === 'push/send' && method === 'POST') {
    if (!configured.apns && !configured.fcm) throw new ServiceError(503, 'push_not_configured');
    const message = sendRequest(text);
    const targets = replayed(await mailbox.pushTargets(signed.timestamp, message.devices ?? null));
    const results = await sendPush(env, targets, { ...message, hostId });
    const stale = targets.filter(
      (target) =>
        results.find((result) => result.deviceId === target.deviceId)?.status === 'unregistered',
    );
    if (stale.length)
      await mailbox.pushForget(stale.map(({ deviceId, token }) => ({ deviceId, token })));
    return json({ results } satisfies PushSendResult);
  }
  if (action === 'push/send') throw new ServiceError(405, 'method_not_allowed');
  if (!device) {
    if (method === 'GET') return json(replayed(await mailbox.pushList(signed.timestamp)));
    if (method === 'DELETE') {
      replayed(await mailbox.pushUnregister(signed.timestamp, null));
      return json({ ok: true });
    }
    throw new ServiceError(405, 'method_not_allowed');
  }
  if (!NAME.test(device)) throw new ServiceError(400, 'invalid_request');
  if (method === 'PUT') {
    const wanted = registration(text);
    if (!configured[wanted.platform]) throw new ServiceError(503, 'push_not_configured');
    const result = replayed(await mailbox.pushRegister(signed.timestamp, device, wanted));
    if (result === 'device_limit') throw new ServiceError(409, 'device_limit');
    return json({ ok: true });
  }
  if (method === 'DELETE') {
    replayed(await mailbox.pushUnregister(signed.timestamp, device));
    return json({ ok: true });
  }
  throw new ServiceError(405, 'method_not_allowed');
}

export default {
  async fetch(request, env): Promise<Response> {
    try {
      const { pathname } = new URL(request.url);
      if (pathname === '/health') {
        if (request.method !== 'GET') throw new ServiceError(405, 'method_not_allowed');
        return json({ ok: true, service: 'jackalope-relay', push: pushConfigured(env) });
      }
      const match = ROUTE.exec(pathname);
      if (!match) throw new ServiceError(404, 'not_found');
      const [, hostId, action, device] = match;
      if (!isRelayHostId(hostId)) throw new ServiceError(400, 'invalid_host');
      await limit(env.ADDRESS_LIMITER, address(request, env));
      if (action === 'attach') return await socket(request, env, hostId, action);
      if (action === 'connect') {
        await limit(env.HOST_LIMITER, hostId);
        return await socket(request, env, hostId, action);
      }
      return await push(request, env, hostId, device ? 'push/devices' : action, device);
    } catch (error) {
      return errorResponse(error);
    }
  },
} satisfies ExportedHandler<Env>;
