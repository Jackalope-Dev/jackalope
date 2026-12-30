/** The site's canonical form of a path: no index.html, one trailing slash. */
export function normalizePath(path: string) {
  const trimmed = path.replace(/\/index\.html$/, '/').replace(/\/+$/, '');
  return trimmed ? `${trimmed}/` : '/';
}
