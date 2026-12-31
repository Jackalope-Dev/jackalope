import { type ComponentType, lazy, Suspense } from 'react';
import type { PagesProps } from './pages';

/**
 * Parts of the site the home page does not need at first: the other pages, with all
 * articles and guides, and the terminal demo below the fold. Prerendering provides the
 * modules themselves, so every page's HTML is complete. In the browser they load lazily
 * inside a Suspense boundary, where React keeps the prerendered HTML until the chunk
 * arrives and then hydrates it, so nothing flashes or shifts.
 */
interface ServerModules {
  Pages: ComponentType<PagesProps>;
  TerminalDemo: ComponentType;
}

const server: Partial<ServerModules> = {};

/** Called by the server entry before it renders, never in the browser. */
export function provideServerModules(modules: ServerModules) {
  Object.assign(server, modules);
}

const LazyPages = lazy(() => import('./pages').then((module) => ({ default: module.Pages })));
const LazyTerminalDemo = lazy(() =>
  import('./TerminalDemo').then((module) => ({ default: module.TerminalDemo })),
);

export function PagesSlot(props: PagesProps) {
  const Pages = server.Pages ?? LazyPages;
  return (
    <Suspense fallback={null}>
      <Pages {...props} />
    </Suspense>
  );
}

export function TerminalDemoSlot() {
  const TerminalDemo = server.TerminalDemo ?? LazyTerminalDemo;
  return (
    <Suspense fallback={null}>
      <TerminalDemo />
    </Suspense>
  );
}
