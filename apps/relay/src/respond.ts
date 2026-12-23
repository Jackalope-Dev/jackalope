/** An error with the HTTP status and stable error code a client receives. */
export class ServiceError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
  ) {
    super(code);
  }
}

const HEADERS = { 'cache-control': 'no-store', 'x-content-type-options': 'nosniff' } as const;
const RETRY_AFTER: Partial<Record<number, string>> = { 429: '60', 503: '300' };

export function json(value: unknown, status = 200) {
  return Response.json(value, { status, headers: HEADERS });
}

/** The `{ error }` response for anything a route throws. */
export function errorResponse(error: unknown) {
  const { status, code } =
    error instanceof ServiceError ? error : { status: 503, code: 'service_unavailable' };
  if (!(error instanceof ServiceError)) console.log(JSON.stringify({ event: 'relay_error', code }));
  const retry = RETRY_AFTER[status];
  return Response.json(
    { error: code },
    { status, headers: retry ? { ...HEADERS, 'retry-after': retry } : HEADERS },
  );
}
