import { useEffect, useRef } from 'react';

const queue: Array<() => void> = [];
let scheduled = false;

function drain() {
  scheduled = false;
  const task = queue.shift();
  try {
    task?.();
  } finally {
    if (queue.length) schedule();
  }
}

function schedule() {
  if (scheduled) return;
  scheduled = true;
  // The timeout bounds the wait while the page stays busy; WebKit has no idle callback.
  if (typeof requestIdleCallback === 'function') requestIdleCallback(drain, { timeout: 1000 });
  else setTimeout(drain, 1);
}

/**
 * Runs `task` once the page is idle, one queued task per idle period, so work that the
 * first paint does not need never lands in the same frame. Returns a cancel.
 */
function whenIdle(task: () => void) {
  queue.push(task);
  schedule();
  return () => {
    const index = queue.indexOf(task);
    if (index >= 0) queue.splice(index, 1);
  };
}

type Effect = ReturnType<Parameters<typeof useEffect>[0]>;

/** A mount effect that starts once the page is idle; its cleanup still runs on unmount. */
export function useIdleEffect(effect: () => Effect) {
  const latest = useRef(effect);
  latest.current = effect;
  useEffect(() => {
    let stop: Effect;
    const cancel = whenIdle(() => {
      stop = latest.current();
    });
    return () => {
      cancel();
      stop?.();
    };
  }, []);
}
