import { AsciiMark } from '@jackalope/brand/ascii-mark';
import { describeError } from '@jackalope/contracts/errors';
import {
  Button,
  Disclosure,
  DisclosureBody,
  DisclosureSummary,
  FormField,
  InlineNotice,
  Input,
} from '@jackalope/ui';
import { ClipboardPaste, QrCode } from 'lucide-react';
import { useRef, useState } from 'react';
import { checkPairingCode, formatPairingCode } from '../../desktop/src/lib/remote-checks.ts';
import { Bar, BarButton } from './Bar';
import { haptic } from './haptics';
import { forget, type Host, pair, scanPairingCode } from './native';

/** A starting name the person can keep: phones rarely need telling apart beyond their kind. */
function defaultName() {
  if (/iPad/.test(navigator.userAgent)) return 'iPad';
  if (/iPhone/.test(navigator.userAgent)) return 'iPhone';
  if (/Android/.test(navigator.userAgent)) return 'Android phone';
  return 'My phone';
}

/** The clicks on the computer that bring up its pairing QR code. */
const COMPUTER_PATH = ['Devices', 'Let devices use this one', 'Pair a phone'];

/** A pairing link carries its own code, in either form a computer makes. */
const isPairingLink = (text: string) => /#pair=|(?:^|[#&?])p=[\w-]{20,}/.test(text.trim());

/**
 * Pairs this phone with a computer. Scanning the QR code Devices shows, or pasting the
 * link beside it, is the path; typing the computer's address and code waits in a collapsed
 * section with the phone's name, which the computer fills in from its owner when generic.
 * A pairing through the relay ends on the code both ends show, which the person compares.
 */
export function Pairing({
  onPaired,
  onBack,
  onForgotten,
}: {
  onPaired: (host: Host) => void;
  /** Present when another computer is already paired; the form then closes with Cancel. */
  onBack?: () => void;
  /** A pairing whose codes differed was dropped again; saved computers may have changed. */
  onForgotten: () => void;
}) {
  const [name, setName] = useState(defaultName);
  const [link, setLink] = useState('');
  const [code, setCode] = useState('');
  const [manual, setManual] = useState(false);
  const linked = isPairingLink(link);
  // Paired through the relay: the computer shows the same digits for the person to compare.
  const [paired, setPaired] = useState<Host | null>(null);
  const codeCheck = checkPairingCode(code);
  const [busy, setBusy] = useState<'scan' | 'paste' | 'manual' | null>(null);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const attempt = useRef(0);
  const connect = async (target: string, by: 'scan' | 'paste' | 'manual', pairingCode?: string) => {
    if (busy) return;
    setBusy(by);
    setError('');
    setNotice('');
    const current = ++attempt.current;
    try {
      const host = await pair(target.trim(), name.trim() || defaultName(), pairingCode);
      if (current !== attempt.current) return;
      haptic('success');
      if (host.verification) setPaired(host);
      else onPaired(host);
    } catch (cause) {
      if (current === attempt.current) setError(describeError(cause));
    } finally {
      if (current === attempt.current) setBusy(null);
    }
  };
  const scan = async () => {
    setError('');
    try {
      const scanned = await scanPairingCode();
      if (scanned) await connect(scanned, 'scan');
    } catch (cause) {
      const message = describeError(cause);
      // Backing out of the camera is not a failure.
      if (!/cancel/i.test(message)) setError(message);
    }
  };
  /** A copied pairing link connects at once; anything else lands in the form to finish. */
  const paste = async () => {
    setError('');
    let text = '';
    try {
      text = (await navigator.clipboard.readText()).trim();
    } catch {
      // No clipboard access: the form takes a paste by hand.
    }
    if (isPairingLink(text)) return connect(text, 'paste');
    if (text && /^https?:\/\//i.test(text)) setLink(text);
    setManual(true);
    setNotice(
      text
        ? 'That isn’t a pairing link. Copy the link under the QR code, or enter the code below.'
        : 'Paste the link from your computer below.',
    );
  };
  /** The codes differ: drop the pairing here and send the person to revoke it there. */
  const mismatch = async (host: Host) => {
    setPaired(null);
    await forget(host.id).catch(() => {});
    onForgotten();
    setError(
      `Removed ${host.label} from this phone. On the computer, remove this phone under Devices, then pair again with a new code.`,
    );
  };
  return (
    <main className="mobile-screen mobile-pairing">
      {onBack && (
        <Bar title="Pair a computer" leading={<BarButton onClick={onBack}>Cancel</BarButton>} />
      )}
      <div className="mobile-pairing-hero" aria-hidden="true">
        <AsciiMark className="mobile-pairing-mark" echoes={4} />
      </div>
      {paired?.verification ? (
        <section className="mobile-pairing-form" aria-labelledby="verify-title">
          <div className="mobile-pairing-intro">
            <h2 id="verify-title">Check the code</h2>
            <p>
              {paired.label} shows a code under Devices. If it matches this one, the connection is
              private to your two devices.
            </p>
          </div>
          <output
            className="mobile-verify-code mobile-card"
            aria-label={`Verification code ${[...paired.verification].join(' ')}`}
          >
            <span>{paired.verification.slice(0, 3)}</span>
            <span>{paired.verification.slice(3)}</span>
          </output>
          <div className="mobile-pairing-actions">
            <Button size="lg" onClick={() => onPaired(paired)}>
              They match
            </Button>
            <Button size="lg" variant="outline" onClick={() => void mismatch(paired)}>
              They don’t match
            </Button>
          </div>
        </section>
      ) : (
        <section className="mobile-pairing-form" aria-labelledby="pair-title">
          <div className="mobile-pairing-intro">
            <h2 id="pair-title">Connect to your computer</h2>
            <p>Pair once, then follow and steer your agents from here.</p>
          </div>
          <ol className="mobile-list mobile-pairing-steps">
            <li>
              <span className="mobile-step-number">1</span>
              <span>Open Jackalope on your computer.</span>
            </li>
            <li>
              <span className="mobile-step-number">2</span>
              <span>
                Go to{' '}
                {COMPUTER_PATH.map((part, index) => (
                  <span key={part}>
                    {index > 0 && ' › '}
                    <strong>{part}</strong>
                  </span>
                ))}
                .
              </span>
            </li>
            <li>
              <span className="mobile-step-number">3</span>
              <span>Scan the code it shows.</span>
            </li>
          </ol>
          {error && (
            <InlineNotice tone="error" className="mobile-pairing-error">
              {error}
            </InlineNotice>
          )}
          <div className="mobile-pairing-actions">
            <Button
              size="lg"
              disabled={busy !== null}
              loading={busy === 'scan'}
              loadingLabel="Connecting…"
              onClick={() => void scan()}
            >
              <QrCode size={20} aria-hidden="true" />
              Scan QR code
            </Button>
            <Button
              size="lg"
              variant="outline"
              disabled={busy !== null}
              loading={busy === 'paste'}
              loadingLabel="Connecting…"
              onClick={() => void paste()}
            >
              <ClipboardPaste size={20} aria-hidden="true" />
              Paste pairing link
            </Button>
            <p className="mobile-note">Each code works once, for five minutes.</p>
          </div>
          <Disclosure
            className="mobile-pairing-manual"
            open={manual}
            onToggle={(event) => setManual(event.currentTarget.open)}
          >
            <DisclosureSummary>Enter the address and code</DisclosureSummary>
            <DisclosureBody>
              <form
                className="mobile-pairing-fields"
                onSubmit={(event) => {
                  event.preventDefault();
                  void connect(link, 'manual', linked ? undefined : code.trim());
                }}
              >
                {notice && <p className="mobile-note">{notice}</p>}
                <FormField label="Computer's address" description="Or paste a pairing link.">
                  <Input
                    value={link}
                    disabled={busy !== null}
                    required
                    inputMode="url"
                    autoComplete="off"
                    autoCapitalize="none"
                    placeholder="https://your-computer.example"
                    onChange={(event) => setLink(event.target.value)}
                  />
                </FormField>
                {!linked && (
                  <FormField label="Pairing code">
                    <Input
                      className="mobile-pairing-code"
                      value={code}
                      disabled={busy !== null}
                      required
                      autoComplete="one-time-code"
                      autoCapitalize="characters"
                      autoCorrect="off"
                      spellCheck={false}
                      placeholder="ABCDE-FGHJK"
                      aria-describedby="pair-code-check"
                      onChange={(event) => setCode(formatPairingCode(event.target.value))}
                    />
                  </FormField>
                )}
                {!linked && codeCheck && (
                  <p
                    id="pair-code-check"
                    className="mobile-field-check"
                    data-tone={codeCheck.tone}
                    aria-live="polite"
                  >
                    {codeCheck.message}
                  </p>
                )}
                <FormField label="This phone's name">
                  <Input
                    value={name}
                    disabled={busy !== null}
                    required
                    maxLength={80}
                    autoComplete="off"
                    onChange={(event) => setName(event.target.value)}
                  />
                </FormField>
                <Button
                  type="submit"
                  size="lg"
                  loading={busy === 'manual'}
                  loadingLabel="Connecting…"
                  disabled={
                    busy !== null ||
                    !link.trim() ||
                    !name.trim() ||
                    (!linked && (!code.trim() || codeCheck?.tone === 'error'))
                  }
                >
                  Connect
                </Button>
              </form>
            </DisclosureBody>
          </Disclosure>
        </section>
      )}
    </main>
  );
}
