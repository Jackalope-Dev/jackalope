import type { AccessMember, ReleaseBuild } from '@jackalope/contracts/access';
import { isAccessToken } from '@jackalope/contracts/links';
import type { Platform } from '@jackalope/contracts/platform';
import { Badge, Button, InlineNotice, Select, SelectItem } from '@jackalope/ui';
import {
  ArrowDownToLine,
  ArrowRight,
  Command,
  Monitor,
  Play,
  Terminal,
  Ticket,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { AccessRequestError, accessMessage, accessOrigin, accessRequest } from './access-api';
import { reportConversion } from './analytics';
import { BrandMark } from './BrandMark';
import { desktopDownloads } from './download-config';
import {
  detectDesktopPlatform,
  type PlatformDownload,
  publicReleaseBuilds,
} from './platform-downloads';
import { WaitlistButton } from './Signup';
import './download.css';

const platformIcons = { windows: Monitor, macos: Command, linux: Terminal };
type DownloadMember = Pick<AccessMember, 'email' | 'download' | 'macos' | 'linux'>;
const channelNames = { stable: 'Stable', beta: 'Beta' } as const;

/** The member's builds for one platform, with a release channel choice when several are offered. */
function ReleaseDownloads({ builds }: { builds: ReleaseBuild[] }) {
  // Stable leads and is the default; beta stays available for people who choose it.
  const channels = [...new Set(builds.map((build) => build.channel))].sort(
    (a, b) => Number(b === 'stable') - Number(a === 'stable'),
  );
  const [channel, setChannel] = useState(channels[0]);
  const selected = channels.includes(channel) ? channel : channels[0];
  return (
    <>
      {channels.length > 1 && (
        <Select
          aria-label="Release channel"
          value={selected}
          onValueChange={(value) => setChannel(value as ReleaseBuild['channel'])}
        >
          {channels.map((option) => (
            <SelectItem key={option} value={option}>
              {channelNames[option]}
            </SelectItem>
          ))}
        </Select>
      )}
      {builds
        .filter((build) => build.channel === selected)
        .map((build, index) => (
          <a
            key={build.id}
            className={`button ${index === 0 ? 'button-primary' : 'button-quiet'}`}
            href={build.url}
            onClick={() => reportConversion('download')}
          >
            Download for {build.label} <ArrowDownToLine size={17} />
          </a>
        ))}
    </>
  );
}

export function DownloadPage({ downloads = desktopDownloads }: { downloads?: PlatformDownload[] }) {
  const [platform, setPlatform] = useState<Platform | null>(null);
  const [member, setMember] = useState<DownloadMember | null>(null);
  const email = member?.email ?? '';
  const [token, setToken] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);
  const accountRequest = useRef<AbortController | null>(null);
  const confirmation = useRef<HTMLHeadingElement>(null);
  const accessHeading = useRef<HTMLHeadingElement>(null);
  const focusAccess = useRef(false);
  useEffect(() => {
    const browser = navigator as Navigator & { userAgentData?: { platform?: string } };
    setPlatform(
      detectDesktopPlatform({
        platform: browser.userAgentData?.platform || browser.platform,
        userAgent: browser.userAgent,
        maxTouchPoints: browser.maxTouchPoints,
      }),
    );
    function readLink() {
      const current = new URL(window.location.href);
      const raw = new URLSearchParams(current.hash.slice(1)).get('token');
      if (!raw) return;
      history.replaceState(null, '', current.pathname + current.search);
      if (isAccessToken(raw)) {
        setToken(raw);
        setError('');
      } else {
        setToken('');
        setError('This link is incomplete. Request a new sign-in link.');
      }
    }
    readLink();
    window.addEventListener('hashchange', readLink);
    const controller = new AbortController();
    accountRequest.current = controller;
    if (accessOrigin) {
      void accessRequest<DownloadMember>('me', undefined, controller.signal)
        .then((member) => {
          if (!controller.signal.aborted) setMember(member);
        })
        .catch(() => undefined);
    }
    return () => {
      accountRequest.current?.abort();
      window.removeEventListener('hashchange', readLink);
    };
  }, []);
  useEffect(() => {
    if (token) confirmation.current?.focus({ preventScroll: true });
  }, [token]);
  useEffect(() => {
    if (member && !token && focusAccess.current) {
      accessHeading.current?.focus();
      focusAccess.current = false;
    }
  }, [member, token]);
  async function accept() {
    if (pending.current) return;
    pending.current = true;
    accountRequest.current?.abort();
    const controller = new AbortController();
    accountRequest.current = controller;
    setBusy(true);
    setError('');
    setMember(null);
    try {
      await accessRequest('accept', { token }, controller.signal);
      setToken('');
      const member = await accessRequest<DownloadMember>('me', undefined, controller.signal);
      focusAccess.current = true;
      setMember(member);
    } catch (failure) {
      if (controller.signal.aborted) return;
      if (failure instanceof AccessRequestError && failure.code === 'link_expired') setToken('');
      setError(accessMessage(failure));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  const ordered = [...downloads].sort(
    (a, b) => Number(b.id === platform) - Number(a.id === platform),
  );
  return (
    <main id="main" className="download-page page-width">
      <header className="download-heading">
        <div>
          <h1>Download Jackalope.</h1>
          <p className="download-lede">
            A little more room for your projects, coding agents, and ideas.
          </p>
        </div>
        <div className="download-app-icon" aria-hidden="true">
          <BrandMark />
        </div>
      </header>

      {error && (
        <InlineNotice tone="error" className="download-notice">
          {error} <a href="/access/">Get a fresh link</a>.
        </InlineNotice>
      )}
      {token && (
        <section className="download-confirmation" aria-labelledby="download-confirm-title">
          <div>
            <h2 id="download-confirm-title" tabIndex={-1} ref={confirmation}>
              Confirm your email.
            </h2>
            <p>Verify your email to finish signing in.</p>
            <p className="download-terms">
              By continuing, you confirm you’re 18 or older and agree to the{' '}
              <a href="/terms/">Terms</a>. See our <a href="/privacy/">Privacy Policy</a>.
            </p>
          </div>
          <Button
            variant="primary"
            onClick={accept}
            loading={busy}
            loadingLabel="Confirming…"
            disabled={!accessOrigin}
          >
            Confirm email <ArrowRight size={17} />
          </Button>
          {!accessOrigin && (
            <p role="status">
              Email confirmation is temporarily unavailable. Please try again later.
            </p>
          )}
        </section>
      )}

      <section className="download-platforms" aria-label="Desktop downloads">
        {ordered.map((option) => {
          const Icon = platformIcons[option.id];
          const builds =
            option.id === 'windows'
              ? undefined
              : member?.[option.id]?.length
                ? member[option.id]
                : publicReleaseBuilds(option.id);
          return (
            <article
              className={`download-platform${option.id === platform ? ' download-platform-detected' : ''}`}
              key={option.id}
              data-platform={option.id}
            >
              <div className="download-platform-top">
                <Icon size={28} strokeWidth={1.5} aria-hidden="true" />
                {option.id === platform && <span className="download-detected">Your platform</span>}
              </div>
              <h2>{option.name}</h2>
              <p>{option.detail}</p>
              <div className="download-platform-action">
                {!option.url && builds?.length ? (
                  <ReleaseDownloads builds={builds} />
                ) : option.url ? (
                  <a
                    className="button button-primary"
                    href={
                      option.store && member?.download?.kind === 'store'
                        ? `${accessOrigin}/v1/access/download`
                        : option.url
                    }
                    onClick={() => reportConversion('download')}
                  >
                    {option.store ? 'Get it from Microsoft Store' : `Download for ${option.name}`}{' '}
                    <ArrowDownToLine size={17} />
                  </a>
                ) : (
                  <Badge appearance="plain">Coming soon</Badge>
                )}
              </div>
            </article>
          );
        })}
      </section>
      <p className="download-platform-note">
        {platform
          ? 'Using another computer? All platforms are listed above.'
          : 'Jackalope is a desktop app. Choose the platform you use on your computer.'}
      </p>

      <section className="download-install" aria-labelledby="download-install-title">
        <h2 id="download-install-title">Other ways to install</h2>
        <div className="download-install-grid">
          <div>
            <h3>macOS with Homebrew</h3>
            <p>
              The cask installs the same Stable build and links the <code>jackalope</code> terminal
              command. Homebrew 7 and later asks you to trust the tap once. Jackalope needs macOS 11
              or later.
            </p>
            {/* biome-ignore lint/a11y/noNoninteractiveTabindex: Overflowing commands must be keyboard-scrollable. */}
            <pre tabIndex={0}>
              <code>
                {
                  'brew tap jackalope-dev/tap\nbrew trust jackalope-dev/tap\nbrew install --cask jackalope'
                }
              </code>
            </pre>
            <a className="text-link" href="https://github.com/Jackalope-Dev/homebrew-tap">
              The Jackalope Homebrew tap <ArrowRight size={15} aria-hidden="true" />
            </a>
          </div>
          <div>
            <h3>Windows beta builds</h3>
            <p>
              Microsoft Store installs the Stable release and needs no account. To get Beta builds
              on Windows, join the beta program in Settings → Updates; that request needs a free
              account, and the beta builds then arrive through Microsoft Store.
            </p>
          </div>
          <div>
            <h3>Linux</h3>
            <p>
              Make the AppImage executable with <code>chmod +x</code>, then run it. Desktop control
              works on X11 and on Wayland desktops with the remote desktop portal.
            </p>
            <a className="text-link" href="/guides/run-coding-agents-side-by-side-on-linux/">
              Run agents side by side on Linux <ArrowRight size={15} aria-hidden="true" />
            </a>
          </div>
        </div>
      </section>

      <section className="download-access" aria-labelledby="download-access-title">
        <div className="download-access-copy">
          <Ticket size={23} strokeWidth={1.5} aria-hidden="true" />
          <div>
            <h2 id="download-access-title" ref={accessHeading} tabIndex={-1}>
              {email && !token ? 'Your account is ready.' : 'Create a free account (optional).'}
            </h2>
            <p>
              {email && !token
                ? `You’re signed in as ${email}. Choose your platform above to get started.`
                : 'The app works without one. An account syncs settings, lessons and skills across your computers. Sign up with your email, confirm it, then connect the app.'}
            </p>
            {email && !token ? (
              <a className="text-link" href="/access/">
                Your account <ArrowRight size={15} />
              </a>
            ) : (
              <p className="download-pass-note">
                Already have an account? <a href="/access/">Sign in</a>.
              </p>
            )}
          </div>
        </div>
        {!email && !token && <WaitlistButton />}
      </section>
      <nav className="download-explore" aria-label="Learn about Jackalope">
        <a href="/tour/">
          <Play size={16} aria-hidden="true" /> Take the app tour{' '}
          <ArrowRight size={15} aria-hidden="true" />
        </a>
        <a href="/parallel-coding-agents/">
          Run coding agents in parallel <ArrowRight size={15} aria-hidden="true" />
        </a>
        <a href="/knowledge/">
          Get to know your workspace <ArrowRight size={15} aria-hidden="true" />
        </a>
      </nav>
    </main>
  );
}
