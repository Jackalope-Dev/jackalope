// Secrets are not in the generated types: set them with `wrangler secret put`.
interface Env {
  /** Apple's .p8 token signing key (PKCS#8 PEM). */
  APNS_PRIVATE_KEY?: string;
  /** A Firebase service account key file, as JSON. */
  FCM_SERVICE_ACCOUNT?: string;
}
