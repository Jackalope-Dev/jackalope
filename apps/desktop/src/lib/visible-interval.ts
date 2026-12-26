/**
 * An interval for work only a visible window needs, such as refreshing what is on screen.
 * Ticks are skipped while the window is hidden; one runs when it is shown again if any
 * were skipped, so the view catches up at once. Returns a stop function.
 */
export function visibleInterval(tick: () => void, ms: number) {
  let skipped = false;
  const timer = setInterval(() => {
    if (document.hidden) skipped = true;
    else tick();
  }, ms);
  const shown = () => {
    if (document.hidden || !skipped) return;
    skipped = false;
    tick();
  };
  document.addEventListener('visibilitychange', shown);
  return () => {
    clearInterval(timer);
    document.removeEventListener('visibilitychange', shown);
  };
}
