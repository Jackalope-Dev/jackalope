import {
  fromBase64Url,
  type PushCategory,
  type PushPlatform,
  type PushSendResult,
  toBase64Url,
} from '@jackalope/contracts/relay';
import type { PushTarget } from './host';

/** The only texts the gateway sends. Anything specific travels sealed, for the phone alone. */
const TEXT: Record<PushCategory, { title: string; body: string }> = {
  'needs-you': { title: 'Jackalope', body: 'Work needs you' },
  finished: { title: 'Jackalope', body: 'Work finished' },
};
export const PUSH_CATEGORIES = Object.keys(TEXT) as PushCategory[];

export interface PushMessage {
  hostId: string;
  category: PushCategory;
  sealed?: string;
  collapseId?: string;
}
type Outcome = PushSendResult['results'][number]['status'];

/** Which providers have credentials. Push answers "not configured" for the rest. */
export function pushConfigured(env: Env): Record<PushPlatform, boolean> {
  return {
    apns: Boolean(env.APNS_PRIVATE_KEY && env.APNS_KEY_ID && env.APNS_TEAM_ID && env.APNS_TOPIC),
    fcm: Boolean(env.FCM_SERVICE_ACCOUNT),
  };
}

const encoder = new TextEncoder();
const part = (value: unknown) => toBase64Url(encoder.encode(JSON.stringify(value)));

async function signedJwt(
  header: Record<string, string>,
  claims: Record<string, unknown>,
  pem: string,
  algorithm:
    | { name: 'ECDSA'; namedCurve: 'P-256' }
    | { name: 'RSASSA-PKCS1-v1_5'; hash: 'SHA-256' },
) {
  const der = Uint8Array.from(
    atob(pem.replaceAll('\\n', '\n').replace(/-----[A-Z ]+-----|\s/g, '')),
    (character) => character.charCodeAt(0),
  );
  const key = await crypto.subtle.importKey('pkcs8', der, algorithm, false, ['sign']);
  const input = `${part(header)}.${part(claims)}`;
  // WebCrypto's ECDSA signature is already the r ‖ s form a JWT carries.
  const signature = await crypto.subtle.sign(
    algorithm.name === 'ECDSA' ? { name: 'ECDSA', hash: 'SHA-256' } : algorithm.name,
    key,
    encoder.encode(input),
  );
  return `${input}.${toBase64Url(new Uint8Array(signature))}`;
}

// Provider credentials are reused until shortly before they expire. Apple
// rejects provider tokens refreshed more than once every 20 minutes.
const cached = new Map<string, { value: string; until: number }>();
async function reuse(name: string, make: () => Promise<{ value: string; until: number }>) {
  const entry = cached.get(name);
  if (entry && entry.until > Date.now()) return entry.value;
  const made = await make();
  cached.set(name, made);
  return made.value;
}

async function sendApns(env: Env, target: PushTarget, message: PushMessage): Promise<Outcome> {
  const name = `apns:${env.APNS_KEY_ID}`;
  const token = await reuse(name, async () => ({
    value: await signedJwt(
      { alg: 'ES256', kid: env.APNS_KEY_ID },
      { iss: env.APNS_TEAM_ID, iat: Math.floor(Date.now() / 1000) },
      env.APNS_PRIVATE_KEY as string,
      { name: 'ECDSA', namedCurve: 'P-256' },
    ),
    until: Date.now() + 40 * 60_000,
  }));
  const host =
    target.environment === 'sandbox' ? 'api.sandbox.push.apple.com' : 'api.push.apple.com';
  const headers: Record<string, string> = {
    authorization: `bearer ${token}`,
    'apns-topic': env.APNS_TOPIC,
    'apns-push-type': 'alert',
    'apns-priority': '10',
    'apns-expiration': String(Math.floor(Date.now() / 1000) + 3600),
  };
  if (message.collapseId) headers['apns-collapse-id'] = message.collapseId;
  const response = await fetch(`https://${host}/3/device/${target.token}`, {
    method: 'POST',
    headers,
    body: JSON.stringify({
      aps: {
        alert: TEXT[message.category],
        sound: 'default',
        category: message.category,
        'thread-id': message.hostId,
        // Lets the app's notification service extension open `sealed` and replace the text.
        ...(message.sealed ? { 'mutable-content': 1 } : {}),
      },
      host: message.hostId,
      ...(message.sealed ? { sealed: message.sealed } : {}),
    }),
  });
  if (response.ok) return 'sent';
  const reason = ((await response.json().catch(() => null)) as { reason?: string } | null)?.reason;
  if (reason === 'ExpiredProviderToken') cached.delete(name);
  if (
    response.status === 410 ||
    reason === 'BadDeviceToken' ||
    reason === 'Unregistered' ||
    reason === 'DeviceTokenNotForTopic'
  )
    return 'unregistered';
  console.log(JSON.stringify({ event: 'push_failed', platform: 'apns', status: response.status }));
  return 'failed';
}

async function sendFcm(env: Env, target: PushTarget, message: PushMessage): Promise<Outcome> {
  const account = JSON.parse(env.FCM_SERVICE_ACCOUNT as string) as {
    project_id: string;
    client_email: string;
    private_key: string;
  };
  const name = `fcm:${account.client_email}`;
  const access = await reuse(name, async () => {
    const now = Math.floor(Date.now() / 1000);
    const assertion = await signedJwt(
      { alg: 'RS256', typ: 'JWT' },
      {
        iss: account.client_email,
        scope: 'https://www.googleapis.com/auth/firebase.messaging',
        aud: 'https://oauth2.googleapis.com/token',
        iat: now,
        exp: now + 3600,
      },
      account.private_key,
      { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' },
    );
    const response = await fetch('https://oauth2.googleapis.com/token', {
      method: 'POST',
      headers: { 'content-type': 'application/x-www-form-urlencoded' },
      body: new URLSearchParams({
        grant_type: 'urn:ietf:params:oauth:grant-type:jwt-bearer',
        assertion,
      }),
    });
    if (!response.ok) throw new Error('fcm_token');
    const { access_token, expires_in } = (await response.json()) as {
      access_token: string;
      expires_in: number;
    };
    return { value: access_token, until: Date.now() + (expires_in - 300) * 1000 };
  });
  const text = TEXT[message.category];
  const response = await fetch(
    `https://fcm.googleapis.com/v1/projects/${account.project_id}/messages:send`,
    {
      method: 'POST',
      headers: { authorization: `Bearer ${access}`, 'content-type': 'application/json' },
      body: JSON.stringify({
        message: {
          token: target.token,
          // A sealed message is data only, so the app opens it and posts the notification itself.
          ...(message.sealed ? {} : { notification: text }),
          data: {
            host: message.hostId,
            category: message.category,
            title: text.title,
            body: text.body,
            ...(message.sealed ? { sealed: message.sealed } : {}),
          },
          android: {
            priority: 'HIGH',
            ...(message.collapseId ? { collapse_key: message.collapseId } : {}),
          },
        },
      }),
    },
  );
  if (response.ok) return 'sent';
  const detail = await response.text().catch(() => '');
  if (response.status === 401) cached.delete(name);
  if (response.status === 404 || detail.includes('UNREGISTERED')) return 'unregistered';
  console.log(JSON.stringify({ event: 'push_failed', platform: 'fcm', status: response.status }));
  return 'failed';
}

/** Sends one notification to each target and reports what each provider said. */
export async function sendPush(env: Env, targets: PushTarget[], message: PushMessage) {
  const configured = pushConfigured(env);
  if (message.sealed) fromBase64Url(message.sealed);
  return Promise.all(
    targets.map(async (target) => {
      let status: Outcome = 'not_configured';
      if (configured[target.platform])
        try {
          status = await (target.platform === 'apns' ? sendApns : sendFcm)(env, target, message);
        } catch {
          console.log(JSON.stringify({ event: 'push_failed', platform: target.platform }));
          status = 'failed';
        }
      return { deviceId: target.deviceId, status };
    }),
  );
}
