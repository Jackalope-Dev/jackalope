import { applyThemeTokens, DEFAULT_THEME } from '@jackalope/brand/theme';
import { useEffect, useState } from 'react';

/** Follow the phone, or keep the app light or dark whatever the phone uses. */
export type Appearance = 'system' | 'light' | 'dark';

const STORED_AS = 'jackalope-companion-appearance-v1';

function read(): Appearance {
  try {
    const saved = localStorage.getItem(STORED_AS);
    return saved === 'light' || saved === 'dark' ? saved : 'system';
  } catch {
    return 'system';
  }
}

/**
 * The chosen appearance, saved on this phone, and the theme it applies. "System" follows
 * the phone's setting as it changes.
 */
export function useAppearance() {
  const [appearance, setAppearance] = useState<Appearance>(read);
  useEffect(() => {
    const query = matchMedia('(prefers-color-scheme: dark)');
    const apply = () => {
      const dark = appearance === 'system' ? query.matches : appearance === 'dark';
      applyThemeTokens({ ...DEFAULT_THEME, isDark: dark });
      document.documentElement.style.colorScheme = dark ? 'dark' : 'light';
    };
    apply();
    query.addEventListener('change', apply);
    return () => query.removeEventListener('change', apply);
  }, [appearance]);
  const choose = (next: Appearance) => {
    setAppearance(next);
    try {
      if (next === 'system') localStorage.removeItem(STORED_AS);
      else localStorage.setItem(STORED_AS, next);
    } catch {
      // Without storage the choice lasts until the app closes.
    }
  };
  return [appearance, choose] as const;
}
