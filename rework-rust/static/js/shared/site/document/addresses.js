// The links, the pictures and the videos a page may show.
import { str } from './values.js';

export function sanitizeSiteHref(value) {
  const raw = str(value).trim();
  if (!raw)
    return null;
  if (raw.startsWith('#'))
    return /^#[\w-]{1,120}$/.test(raw) ? raw : null;
  if (raw.startsWith('/')) {
    if (raw.startsWith('//') || raw.includes('\\'))
      return null;
    return /^\/[\w\-./~%?=&#+:@]*$/.test(raw) ? raw : null;
  }
  try {
    const url = new URL(raw);
    if (url.protocol === 'http:' || url.protocol === 'https:' || url.protocol === 'mailto:')
      return url.toString();
  }
  catch {
    return null;
  }
  return null;
}
export const SITE_ASSET_PATH_PREFIX = '/s/_/a/';
export function sanitizeSiteImageSrc(value) {
  const raw = str(value).trim();
  if (!raw)
    return null;
  if (raw.startsWith('/'))
    return /^\/s\/_\/a\/[a-z0-9]{20,32}\.(png|jpe?g|gif|webp|avif)$/.test(raw) ? raw : null;
  try {
    const url = new URL(raw);
    return url.protocol === 'https:' ? url.toString() : null;
  }
  catch {
    return null;
  }
}
export function parseSiteVideo(input) {
  const raw = str(input).trim();
  if (!raw)
    return null;
  const youtube = raw.match(/(?:youtube\.com\/(?:watch\?v=|embed\/|shorts\/|live\/)|youtu\.be\/)([\w-]{11})/);
  if (youtube)
    return { provider: 'youtube', videoId: youtube[1] };
  const twitchVideo = raw.match(/twitch\.tv\/videos\/(\d{5,15})/);
  if (twitchVideo)
    return { provider: 'twitch', videoId: `v${twitchVideo[1]}` };
  const twitchChannel = raw.match(/twitch\.tv\/([A-Za-z0-9_]{3,25})\/?$/);
  if (twitchChannel)
    return { provider: 'twitch', videoId: twitchChannel[1].toLowerCase() };
  const vimeo = raw.match(/vimeo\.com\/(\d{5,12})/);
  if (vimeo)
    return { provider: 'vimeo', videoId: vimeo[1] };
  return null;
}
export function isValidVideoId(provider, id) {
  if (provider === 'youtube')
    return /^[\w-]{11}$/.test(id);
  if (provider === 'twitch')
    return /^(v\d{5,15}|[a-z0-9_]{3,25})$/.test(id);
  if (provider === 'vimeo')
    return /^\d{5,12}$/.test(id);
  return false;
}
