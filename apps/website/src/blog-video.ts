/**
 * The video id when `href` points at one YouTube video (a watch, short, shorts or
 * embed URL), else undefined. Channel, playlist and search links are not videos.
 */
export function youtubeId(href: string): string | undefined {
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return undefined;
  }
  if (url.protocol !== 'https:' && url.protocol !== 'http:') return undefined;
  const host = url.hostname.replace(/^(www|m)\./, '');
  const [first, second] = url.pathname.split('/').filter(Boolean);
  const id =
    host === 'youtu.be'
      ? first
      : host === 'youtube.com' || host === 'youtube-nocookie.com'
        ? first === 'watch'
          ? url.searchParams.get('v')
          : first === 'embed' || first === 'shorts'
            ? second
            : undefined
        : undefined;
  return id && /^[\w-]{11}$/.test(id) ? id : undefined;
}
