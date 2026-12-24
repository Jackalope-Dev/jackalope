import { RefreshCw } from 'lucide-react';
import { type CSSProperties, useEffect, useRef, useState } from 'react';
import { PULL_THRESHOLD, pullDistance } from './timing';

/**
 * Pull down from the top of the page to refresh. The mark follows the finger, turns as it
 * nears the point where letting go refreshes, and spins while `onRefresh` runs.
 */
export function PullToRefresh({ onRefresh }: { onRefresh: () => Promise<unknown> }) {
  const [distance, setDistance] = useState(0);
  const [refreshing, setRefreshing] = useState(false);
  const refresh = useRef(onRefresh);
  refresh.current = onRefresh;
  useEffect(() => {
    let startY: number | null = null;
    let pulled = 0;
    let running = false;
    const top = () => (document.scrollingElement?.scrollTop ?? 0) <= 0;
    const start = (event: TouchEvent) => {
      startY = !running && top() && event.touches.length === 1 ? event.touches[0].clientY : null;
    };
    const move = (event: TouchEvent) => {
      if (startY === null) return;
      pulled = top() ? pullDistance(event.touches[0].clientY - startY) : 0;
      setDistance(pulled);
    };
    const end = () => {
      if (startY === null) return;
      startY = null;
      const go = pulled >= PULL_THRESHOLD;
      pulled = 0;
      setDistance(0);
      if (!go) return;
      running = true;
      setRefreshing(true);
      // Long enough to see that it happened, even when every computer answers at once.
      void Promise.allSettled([
        refresh.current(),
        new Promise((resolve) => setTimeout(resolve, 500)),
      ]).then(() => {
        running = false;
        setRefreshing(false);
      });
    };
    window.addEventListener('touchstart', start, { passive: true });
    window.addEventListener('touchmove', move, { passive: true });
    window.addEventListener('touchend', end);
    window.addEventListener('touchcancel', end);
    return () => {
      window.removeEventListener('touchstart', start);
      window.removeEventListener('touchmove', move);
      window.removeEventListener('touchend', end);
      window.removeEventListener('touchcancel', end);
    };
  }, []);
  const shown = refreshing ? PULL_THRESHOLD : distance;
  if (!shown) return null;
  return (
    <div
      className="mobile-pull"
      role="status"
      data-refreshing={refreshing || undefined}
      data-ready={distance >= PULL_THRESHOLD || undefined}
      style={{ '--pull': `${shown}px`, '--turn': `${shown * 3}deg` } as CSSProperties}
    >
      <span className="mobile-pull-mark mobile-glass">
        <RefreshCw size={18} aria-hidden="true" />
      </span>
      <span className="ui-sr-only">{refreshing ? 'Refreshing…' : 'Pull to refresh'}</span>
    </div>
  );
}
