// The bot's API of a site, as `lib/api/site.ts`: what the page editor reads
// and writes under `/api/site-admin/{guild_id}`, and its two WebSockets.
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { send } from 'kotbo/send';

let api;
onPage('[data-editor]', ({ dataset }) => ({ api } = dataset));

export const fetchSiteState = () => read(api);
export const fetchSiteCatalog = () => read(`${api}/catalog`);
export const fetchSitePage = (pageId) => read(`${api}/pages/${pageId}`);
export const updateSitePage = (pageId, patch) => send('PATCH', `${api}/pages/${pageId}`, patch);
export const deleteSitePage = (pageId) => send('DELETE', `${api}/pages/${pageId}`);
export const publishSitePage = (pageId, note) => send('POST', `${api}/pages/${pageId}/publish`, { note });
export const unpublishSitePage = (pageId) => send('POST', `${api}/pages/${pageId}/unpublish`);
export const scheduleSitePage = (pageId, at) => send('POST', `${api}/pages/${pageId}/schedule`, { at });
export const createSitePreviewLink = (pageId) => send('POST', `${api}/pages/${pageId}/preview`);
export const fetchSiteRevisions = (pageId) => read(`${api}/pages/${pageId}/revisions`);
export const restoreSiteRevision = (pageId, revisionId) => send('POST', `${api}/pages/${pageId}/revisions/${revisionId}/restore`);
export const fetchSiteAssets = () => read(`${api}/assets`);
export const deleteSiteAsset = (assetId) => send('DELETE', `${api}/assets/${assetId}`);
export const generateSiteVisuals = () => send('POST', `${api}/visuals`);
export const searchStockImages = (query, page = 1) => read(`${api}/stock?q=${encodeURIComponent(query)}&page=${page}`);
export const importStockImage = (id) => send('POST', `${api}/stock/import`, { id });
export const fetchSiteAgent = () => read(`${api}/agent`);
export const interruptSiteAgent = () => send('POST', `${api}/agent/interrupt`);
export const allowSiteAgent = () => send('POST', `${api}/agent/allow`);

export async function uploadSiteAsset(file) {
  const body = new FormData();
  body.append('file', file);
  const { asset } = await send('POST', `${api}/assets`, body);
  return asset;
}

const socketOrigin = () => location.origin.replace(/^http/i, 'ws');

/** Where a page is edited by several: the room is named after the page. */
export const siteCollabUrl = (guildId) => `${socketOrigin()}/api/site/collab/${guildId}`;

/**
 * The live signals of a site ("this changed"), by the WebSocket of the
 * published site. It connects again, later each time; `close()` ends it. What
 * changed is always read again by the API.
 */
export function subscribeSiteSignals(siteId, channels, onSignal, onStatus) {
  const url = `${socketOrigin()}/api/site/live/${encodeURIComponent(siteId)}`;
  let socket = null;
  let closed = false;
  let retry = 0;
  let timer = null;

  const connect = () => {
    if (closed || typeof WebSocket === 'undefined') return;
    socket = new WebSocket(url);
    socket.addEventListener('message', (event) => {
      let data;
      try {
        data = JSON.parse(String(event.data));
      } catch {
        return;
      }
      if (data.type === 'site_live_ready') {
        retry = 0;
        socket?.send(JSON.stringify({ type: 'subscribe', channels }));
        onStatus?.(true);
      } else if (data.type === 'site_signal' && typeof data.channel === 'string') {
        onSignal(data.channel);
      }
    });
    socket.addEventListener('close', () => {
      onStatus?.(false);
      socket = null;
      if (closed) return;
      timer = setTimeout(connect, Math.min(60_000, 2000 * 2 ** retry));
      retry += 1;
    });
  };
  connect();

  return {
    close: () => {
      closed = true;
      if (timer) clearTimeout(timer);
      socket?.close();
    },
  };
}
