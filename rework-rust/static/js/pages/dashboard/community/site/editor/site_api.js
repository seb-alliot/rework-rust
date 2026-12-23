// The bot's API of a site, as `lib/api/site.ts`: what the page editor reads
// and writes under `/api/site-admin/{guild_id}`, and its two WebSockets.
import { send } from 'kotbo/send';

const { api } = document.querySelector('[data-editor]').dataset;
const csrf = () => document.querySelector('input[name="csrf_token"]')?.value ?? '';

const refusal = (response, answer) => Object.assign(new Error(`${response.url}: ${response.status}`), {
  status: response.status,
  reason: answer?.error,
  explained: answer?.message,
  code: answer?.code,
  params: answer?.params ?? (answer?.detail === undefined ? undefined : { detail: answer.detail }),
});

async function read(path) {
  const response = await fetch(`${api}${path}`, { headers: { Accept: 'application/json' } });
  const answer = await response.json().catch(() => null);
  if (!response.ok) throw refusal(response, answer);
  return answer;
}

export const fetchSiteState = () => read('');
export const fetchSiteCatalog = () => read('/catalog');
export const fetchSitePage = (pageId) => read(`/pages/${pageId}`);
export const updateSitePage = (pageId, patch) => send('PATCH', `${api}/pages/${pageId}`, patch);
export const deleteSitePage = (pageId) => send('DELETE', `${api}/pages/${pageId}`);
export const publishSitePage = (pageId, note) => send('POST', `${api}/pages/${pageId}/publish`, { note });
export const unpublishSitePage = (pageId) => send('POST', `${api}/pages/${pageId}/unpublish`);
export const scheduleSitePage = (pageId, at) => send('POST', `${api}/pages/${pageId}/schedule`, { at });
export const createSitePreviewLink = (pageId) => send('POST', `${api}/pages/${pageId}/preview`);
export const fetchSiteRevisions = (pageId) => read(`/pages/${pageId}/revisions`);
export const restoreSiteRevision = (pageId, revisionId) => send('POST', `${api}/pages/${pageId}/revisions/${revisionId}/restore`);
export const fetchSiteAssets = () => read('/assets');
export const deleteSiteAsset = (assetId) => send('DELETE', `${api}/assets/${assetId}`);
export const generateSiteVisuals = () => send('POST', `${api}/visuals`);
export const searchStockImages = (query, page = 1) => read(`/stock?q=${encodeURIComponent(query)}&page=${page}`);
export const importStockImage = (id) => send('POST', `${api}/stock/import`, { id });
export const fetchSiteAgent = () => read('/agent');
export const interruptSiteAgent = () => send('POST', `${api}/agent/interrupt`);
export const allowSiteAgent = () => send('POST', `${api}/agent/allow`);

/** A multipart upload: the browser sets the boundary itself. */
export async function uploadSiteAsset(file) {
  const body = new FormData();
  body.append('file', file);
  const response = await fetch(`${api}/assets`, { method: 'POST', headers: { 'X-CSRF-Token': csrf() }, body });
  const answer = await response.json().catch(() => ({}));
  if (!response.ok || !answer.asset) throw refusal(response, answer);
  return answer.asset;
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
