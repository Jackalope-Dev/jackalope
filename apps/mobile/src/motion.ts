import { flushSync } from 'react-dom';

type ViewTransitionDocument = Document & {
  startViewTransition?: (update: () => void) => { finished: Promise<unknown> };
};

/** Deeper screens enter from the right and leave to it; forms rise from the bottom; peers cross-fade. */
export type Direction = 'forward' | 'back' | 'up' | 'down' | 'fade';

/**
 * Moves between screens. Where the WebView supports view transitions and motion is
 * allowed, the old screen slides out as the next slides in along the direction of travel
 * (the animation is in mobile.css, keyed on `data-nav`); otherwise the screen simply
 * changes. The update itself never waits on the animation.
 */
export function moveTo(update: () => void, direction: Direction = 'fade') {
  const doc = document as ViewTransitionDocument;
  if (!doc.startViewTransition || matchMedia('(prefers-reduced-motion: reduce)').matches) {
    update();
    return;
  }
  const root = document.documentElement;
  root.dataset.nav = direction;
  const done = () => {
    if (root.dataset.nav === direction) delete root.dataset.nav;
  };
  doc.startViewTransition(() => flushSync(update)).finished.then(done, done);
}
