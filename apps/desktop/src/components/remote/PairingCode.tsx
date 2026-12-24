import {
  BorderBeamLayer,
  CopyButton,
  Disclosure,
  DisclosureBody,
  DisclosureSummary,
  ThinkingOrb,
} from '@jackalope/ui';
import { useEffect, useState } from 'react';

/** A pairing code as the host creates it, for this computer's Remote access or an invite. */
export interface PairingCode {
  /** The short code for typing, grouped as ABCDE-FGHJK. */
  code: string;
  /** A relay offer when `relay` is set, else the link at this computer's HTTPS address. */
  link: string | null;
  /** The link as QR rows, '1' for a dark module; present when there is a link. */
  qr: string[] | null;
  expiresIn: number;
  /** The link pairs through the relay, so the phone needs no route to this computer. */
  relay?: boolean;
  /** With a relay link, the HTTPS address link as the other way to pair. */
  direct?: { link: string; qr: string[] } | null;
}

/** Scannable from the companion app. Always dark on white so phone cameras read it in any theme. */
function PairingQr({
  rows,
  label = 'QR code for the pairing link',
}: {
  rows: string[];
  label?: string;
}) {
  const size = rows.length + 8;
  const path = rows
    .flatMap((row, y) =>
      [...row].flatMap((module, x) => (module === '1' ? [`M${x + 4} ${y + 4}h1v1h-1z`] : [])),
    )
    .join('');
  return (
    <svg
      className="remote-qr"
      viewBox={`0 0 ${size} ${size}`}
      role="img"
      aria-label={label}
      shapeRendering="crispEdges"
    >
      <rect width={size} height={size} fill="#fff" />
      <path d={path} fill="#000" />
    </svg>
  );
}
/** The typed code, large enough to read across a desk, with copy and the address. */
function TypedCode({ pair, origin }: { pair: PairingCode; origin: string }) {
  return (
    <div className="remote-pair-code">
      <output className="remote-code" aria-label={`Pairing code ${[...pair.code].join(' ')}`}>
        {pair.code}
      </output>
      {origin && (
        <p className="task-muted">
          Address: <span className="font-mono">{origin}</span>
        </p>
      )}
      <div className="remote-toolbar">
        <CopyButton size="sm" variant="outline" text={pair.code} label="Copy code" />
        {pair.link && (
          <CopyButton size="sm" variant="outline" text={pair.link} label="Copy phone link" />
        )}
      </div>
    </div>
  );
}
/**
 * A new pairing: the QR code to scan with the phone app, with the typed code folded away
 * for when the camera can't be used. The code pairs through the relay when this computer
 * is attached to it, with the HTTPS address link folded away as the other way. Without
 * either there is no QR code, and the typed code is for connecting another computer over SSH.
 */
export function PairingView({
  pair,
  expires,
  origin,
  scanHint = 'Scan this with the Jackalope app on your phone.',
  waiting = false,
}: {
  pair: PairingCode;
  expires: number;
  origin: string;
  scanHint?: string;
  /** This computer is watching for the device to pair, so the view can say it is waiting. */
  waiting?: boolean;
}) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const left = Math.max(0, Math.ceil((expires - now) / 1000));
  const remaining = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`;
  const watching = waiting && left > 0;
  const status = watching && (
    <p className="remote-pair-waiting" role="status">
      <ThinkingOrb state="connecting" size={20} aria-hidden="true" />
      Waiting for {pair.qr ? 'your phone' : 'the other computer'} to pair
    </p>
  );
  if (!pair.qr)
    return (
      <div className="remote-pair px-5 py-4">
        <BorderBeamLayer variant="pulse" active={watching} strength={0.6} />
        <TypedCode pair={pair} origin={origin} />
        <p className="task-muted">
          Enter it where you connect this computer. It works once and expires in {remaining}.
        </p>
        {status}
      </div>
    );
  return (
    <div className="remote-pair remote-pair-hero px-5 py-4">
      <BorderBeamLayer variant="pulse" active={watching} strength={0.6} />
      <PairingQr rows={pair.qr} />
      <p>{scanHint}</p>
      <p className="task-muted">Works once · expires in {remaining}</p>
      {status}
      {pair.relay && (
        <p className="task-muted">
          Works from any network. Only your phone and this computer can read what they send.
        </p>
      )}
      {pair.direct && (
        <Disclosure className="remote-pair-manual">
          <DisclosureSummary>Use a direct address instead</DisclosureSummary>
          <DisclosureBody>
            <div className="remote-pair-direct">
              <PairingQr rows={pair.direct.qr} label="QR code for the direct address" />
              <p className="task-muted">
                Pairs a phone that can reach <span className="font-mono">{origin}</span>, without
                the relay.
              </p>
              <CopyButton
                size="sm"
                variant="outline"
                text={pair.direct.link}
                label="Copy direct link"
              />
            </div>
          </DisclosureBody>
        </Disclosure>
      )}
      <Disclosure className="remote-pair-manual">
        <DisclosureSummary>
          {pair.relay && !origin
            ? 'Pairing another computer? Enter a code'
            : "Can't scan? Enter a code"}
        </DisclosureSummary>
        <DisclosureBody>
          <TypedCode pair={pair} origin={origin} />
        </DisclosureBody>
      </Disclosure>
    </div>
  );
}
