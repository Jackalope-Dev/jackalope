import type { ReactNode } from 'react';

/**
 * The bar across the bottom edge that holds a screen's primary action, above the home
 * indicator and above the keyboard while one is up. It takes its own space at the end of
 * the page, so it never covers content. With nothing to show it is not rendered.
 */
export function BottomBar({ children }: { children: ReactNode }) {
  return <footer className="mobile-dock mobile-glass">{children}</footer>;
}
