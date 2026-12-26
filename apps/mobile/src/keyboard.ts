/** Shorter than any on-screen keyboard, taller than a browser toolbar sliding away. */
const KEYBOARD_MIN = 120;

/**
 * Publishes how much of the page the on-screen keyboard covers as `--keyboard` and marks
 * the root with `data-keyboard` while it is up. WKWebView leaves the layout viewport at
 * full height and shrinks only the visual one, so bars pinned to the bottom would sit
 * under the keyboard; a WebView that resizes the page instead reports zero here.
 */
export function watchKeyboard() {
  const viewport = window.visualViewport;
  if (!viewport) return () => {};
  const root = document.documentElement;
  const update = () => {
    const covered = Math.round(window.innerHeight - viewport.height - viewport.offsetTop);
    const open = covered >= KEYBOARD_MIN;
    root.style.setProperty('--keyboard', `${open ? covered : 0}px`);
    root.toggleAttribute('data-keyboard', open);
  };
  update();
  viewport.addEventListener('resize', update);
  viewport.addEventListener('scroll', update);
  return () => {
    viewport.removeEventListener('resize', update);
    viewport.removeEventListener('scroll', update);
  };
}
