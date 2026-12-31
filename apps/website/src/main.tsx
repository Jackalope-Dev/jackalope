import { applyThemeTokens } from '@jackalope/brand/theme';
import { MotionConfig } from 'motion/react';
import { StrictMode } from 'react';
import { createRoot, hydrateRoot } from 'react-dom/client';
import { App } from './App';
import { normalizePath } from './paths';
import { readWebsiteTheme } from './theme';
import { signupCampaign } from './WaitlistPreferences';
import '@jackalope/brand/fonts.css';
import './styles.css';
import './launch.css';
import './growth.css';
import './refinement.css';
import './header.css';
import './site.css';

applyThemeTokens(readWebsiteTheme());
signupCampaign();
// The tools describe every page, so they load only in a browser that can take them.
if ('modelContext' in document || 'modelContext' in navigator) {
  void import('./webmcp').then((module) => module.registerWebMcpTools());
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing website root');
const application = (
  <StrictMode>
    <MotionConfig reducedMotion="user">
      <App path={normalizePath(window.location.pathname)} />
    </MotionConfig>
  </StrictMode>
);
if (root.hasChildNodes()) {
  // The prerendered page is complete. Let the browser paint it before hydration takes the
  // main thread, which on a slow phone would otherwise hold back the first paint.
  requestAnimationFrame(() => setTimeout(() => hydrateRoot(root, application), 0));
} else createRoot(root).render(application);
