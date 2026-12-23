import { type ReactNode, Suspense, useEffect, useRef, useState } from 'react';
import { emitAppEvent, useAppEvent } from '../../lib/app-events';
import { useIdleEffect } from '../../lib/idle';

type OpenEvent = 'open-shortcuts' | 'open-history-import' | 'open-project-discovery';

/** Mounted after the host, so its effect runs once the host is listening. */
function Listening({ onReady }: { onReady: () => void }) {
  const ready = useRef(onReady);
  ready.current = onReady;
  useEffect(() => ready.current(), []);
  return null;
}

/**
 * Keeps a dialog host, and the code it loads, out of the first paint. The host mounts
 * when `event` first asks for it, or once the page is idle when `idle` is set, for hosts
 * that also act on their own. An event that arrives before the host listens is repeated
 * for it once it does.
 */
export function DeferredHost({
  event,
  idle = false,
  children,
}: {
  event?: OpenEvent;
  idle?: boolean;
  children: ReactNode;
}) {
  const [mounted, setMounted] = useState(false);
  const listening = useRef(false);
  const missed = useRef(false);
  useIdleEffect(() => {
    if (idle) setMounted(true);
  });
  // Hosts without an event still call the hook; the name is unused then.
  useAppEvent(event ?? 'open-shortcuts', () => {
    if (!event || listening.current) return;
    missed.current = true;
    setMounted(true);
  });
  return mounted ? (
    <Suspense fallback={null}>
      {children}
      <Listening
        onReady={() => {
          listening.current = true;
          if (event && missed.current) emitAppEvent(event);
          missed.current = false;
        }}
      />
    </Suspense>
  ) : null;
}
