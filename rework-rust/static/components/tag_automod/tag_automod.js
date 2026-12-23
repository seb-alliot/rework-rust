// The tags' automod (`pages/dashboard/security/tag_automod.html`): what its
// forms send beyond their fields, and the scan of the server.
import { confirms, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const texts = JSON.parse(document.querySelector('[data-tag-texts]')?.textContent ?? '{}');
export const say = (name, values = {}) => (texts[name] ?? name).replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
/** As `normalizeTagList`: in capitals, a tag's length at most, once each. */
export const tagList = (entries) => [...new Set(entries.map((entry) => entry.trim().toUpperCase()).filter((entry) => entry && entry.length <= 4))];

const DEFAULT_PRESETS = ['HATE', 'ANTISEMITISM', 'EXTREMISM'];

// The lists kept by Kotbo: the switch only shows them. Turned off, none is
// followed; turned on with none ticked, the usual ones are.
const presets = document.querySelector('[name=presetOn]')?.form;
presets?.addEventListener('kotbo:write', ({ detail }) => {
  const [body] = detail.bodies;
  if (!presets.elements.presetOn.checked) {
    detail.bodies = [{ presetCategories: [] }];
    return;
  }
  if (!body.presetCategories?.length) body.presetCategories = [...DEFAULT_PRESETS];
  if (typeof body.presetExcluded === 'string') body.presetExcluded = tagList(body.presetExcluded.split(/[\s,;]+/));
});

// ── The scan of the server ──────────────────────────────
const dialog = document.getElementById('tag-scan');
const result = dialog?.querySelector('[data-scan-result]');
const applies = dialog?.querySelector('[data-scan-applies]');
const api = result?.dataset.api;

const element = (tag, className, content) => {
  const made = document.createElement(tag);
  if (className) made.className = className;
  if (content !== undefined) made.textContent = content;
  return made;
};
const callout = (text, level) => {
  const made = element('p', `tam-note tam-note--${level}`, text);
  return made;
};

/** Three counts, then the members touched: shared with the assistant. */
export function drawScan(place, scan, { describe, none, note }) {
  const tiles = element('div', 'tam-tiles');
  for (const [label, value] of [['tam_wiz_prev_scanned', scan.scanned], ['tam_wiz_prev_with_tag', scan.withTag], ['tam_wiz_prev_matching', scan.total]]) {
    const tile = element('div', 'tam-tile');
    tile.append(element('p', 'tam-hint', say(label)), element('p', 'tam-tile__value', String(value)));
    tiles.append(tile);
  }
  place.replaceChildren(tiles);
  if (!scan.total) {
    place.append(callout(say(none), 'info'));
    return;
  }
  if (note) place.append(element('p', 'tam-hint', note));
  const list = element('ul', 'tam-matches');
  for (const match of scan.matches) {
    const row = element('li', 'tam-match');
    const avatar = element('img', 'tam-match__avatar');
    avatar.src = match.avatarUrl;
    avatar.alt = '';
    avatar.loading = 'lazy';
    const who = element('span', 'tam-match__who');
    who.append(element('b', '', match.displayName), element('small', '', describe(match)));
    row.append(avatar, who);
    if (match.action && describe.withAction) row.append(element('span', 'tam-badge', say(`action_${match.action}`)));
    list.append(row);
  }
  place.append(list);
}

async function scanServer() {
  result.replaceChildren(element('p', 'tam-hint', say('tam_wiz_previewing')));
  applies.disabled = true;
  dialog.showModal();
  const scan = await send('POST', `${api}/scan`, {}).catch(() => null);
  if (!scan) {
    result.replaceChildren(callout(say('tam_wiz_prev_failed'), 'warning'));
    return;
  }
  const describe = (match) => `${match.tag} · ${match.ruleName ?? say(`trigger_${match.trigger}`)}`;
  describe.withAction = true;
  drawScan(result, scan, { describe, none: 'tam_scan_none' });
  if (scan.total && 'testing' in applies.dataset) result.append(callout(say('tam_scan_test_note'), 'info'));
  applies.disabled = !scan.total;
  applies.dataset.total = scan.total;
}

document.querySelector('[data-scan-opens]')?.addEventListener('click', scanServer);
applies?.addEventListener('click', async () => {
  if (!('testing' in applies.dataset) && !await confirms({
    title: say('tam_scan_confirm_title', { count: applies.dataset.total }),
    description: say('tam_scan_confirm_desc'),
    confirmLabel: applies.textContent.trim(),
    tone: 'warning',
  })) return;
  applies.disabled = true;
  try {
    const answer = await send('POST', `${api}/rescan`, {});
    notices.success(say('tam_scan_started', { count: answer?.count ?? 0 }));
    dialog.close();
  } catch ({ reason }) {
    notices.error(reason || document.body.dataset.saveFailed);
    applies.disabled = false;
  }
});
