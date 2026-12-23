// The assistant of a rule of the tags' automod (`components/tag_automod/wizard.html`):
// its steps, the servers searched, who the rule touches today, and what it sends.
import { send } from 'kotbo/send';
import { drawScan, say, tagList } from 'kotbo/tag-automod';

const form = document.getElementById('tag-wizard');
const dialog = form.closest('dialog');
const { api } = form.dataset;
const fields = form.elements;
const MAX_BULK = 20;
const LASTING = ['TIMEOUT', 'JAIL', 'BAN'];
const STEPS = ['target', 'response', 'preview', 'confirm'];
const value = (name) => {
  const field = fields[name];
  return field instanceof RadioNodeList ? field.value : field?.value ?? '';
};
const element = (tag, className, content) => {
  const made = document.createElement(tag);
  if (className) made.className = className;
  if (content !== undefined) made.textContent = content;
  return made;
};

// What it starts with: the server aimed at isn't a field of its own.
const start = JSON.parse(form.dataset.draft);
fields.targetGuildId.value = start.targetGuildId ?? '';
fields.targetName.value = start.targetName ?? '';
fields.targetIcon.value = start.targetIcon ?? '';
const isEdit = form.dataset.writes.startsWith('PATCH');

// ── What it says of the target ──────────────────────────
const isBulk = () => value('targetType') === 'TEXT' && !isEdit && value('bulk') === 'many';
function bulkTags() {
  const entries = fields.bulk ? form.querySelector('[data-bulk]').value.split(/[\s,;]+/).map((entry) => entry.trim()).filter(Boolean) : [];
  return { tags: tagList(entries), tooLong: entries.filter((entry) => entry.length > 4) };
}
const patternMax = () => (value('matchMode') === 'REGEX' ? 100 : 4);

function targetReady() {
  if (value('targetType') === 'SERVER') return Boolean(fields.targetGuildId.value);
  if (isBulk()) {
    const { tags, tooLong } = bulkTags();
    return tags.length > 0 && tags.length <= MAX_BULK && !tooLong.length;
  }
  const pattern = fields.pattern.value.trim();
  return Boolean(pattern) && pattern.length <= patternMax();
}

function targetLabel() {
  if (value('targetType') === 'SERVER') return fields.targetName.value || fields.targetGuildId.value;
  if (isBulk()) return bulkTags().tags.map((tag) => say('cns_bc_ok_quote', { text: tag })).join(', ');
  return say('cns_bc_ok_quote', { text: fields.pattern.value });
}

/** The rule as the bot takes it. */
function draft() {
  const action = value('action');
  const escalates = !['KICK', 'SOFTBAN', 'BAN'].includes(action) && fields.escalate.checked;
  const number = (name) => (fields[name].value ? Number(fields[name].value) : null);
  return {
    name: fields.name.value.trim(),
    effect: value('effect'),
    targetType: value('targetType'),
    targetGuildId: fields.targetGuildId.value || null,
    targetName: fields.targetName.value || null,
    targetIcon: fields.targetIcon.value || null,
    pattern: fields.pattern.value.trim(),
    matchMode: value('matchMode'),
    action,
    durationMin: LASTING.includes(action) ? number('durationMin') : null,
    roleId: fields.roleId.value || null,
    message: fields.message.value,
    escalateAfterMin: escalates ? number('escalateAfterMin') ?? 1440 : null,
    escalateAction: escalates ? value('escalateAction') || 'KICK' : null,
    escalateDurationMin: escalates ? start.escalateDurationMin ?? null : null,
    source: start.source,
  };
}

// ── The name, proposed until it is written ──────────────
const name = fields.name;
name.addEventListener('input', () => { name.dataset.touched = ''; });
function proposeName() {
  if ('touched' in name.dataset) return;
  const target = value('targetType') === 'SERVER' ? fields.targetName.value : fields.pattern.value;
  name.value = target ? say(value('effect') === 'ALLOW' ? 'tam_wiz_name_allow' : 'tam_wiz_name_block', { target }) : '';
}

// ── The servers ─────────────────────────────────────────
const search = document.getElementById('tag-search');
const results = form.querySelector('[data-search-results]');
const searchSaid = form.querySelector('[data-search-said]');
let found = [];
let timer;

function drawServers() {
  results.replaceChildren();
  if (!found.length) {
    results.append(element('p', 'tam-hint', say(search.value.trim() ? 'tam_wiz_search_empty' : 'tam_wiz_search_none_here')));
    return;
  }
  for (const server of found) {
    const picked = fields.targetGuildId.value === server.guildId;
    const option = element('button', 'tam-server');
    option.type = 'button';
    option.setAttribute('role', 'option');
    option.setAttribute('aria-selected', String(picked));
    if (server.iconUrl) {
      const icon = element('img', 'tam-server__icon');
      icon.src = server.iconUrl;
      icon.alt = '';
      icon.loading = 'lazy';
      option.append(icon);
    } else option.append(element('span', 'tam-server__icon', server.unlisted ? 'ID' : server.name.slice(0, 2)));
    const about = element('span', 'tam-server__about');
    const title = element('b', '', server.unlisted ? say('tam_wiz_unlisted_name') : server.name);
    if (server.tag) {
      const tag = element('span', 'tam-own-tag');
      if (server.badgeUrl) {
        const badge = element('img');
        badge.src = server.badgeUrl;
        badge.alt = '';
        tag.append(badge);
      }
      tag.append(server.tag);
      title.append(' ', tag);
    }
    const line = server.unlisted ? say('tam_wiz_unlisted_hint', { id: server.guildId })
      : server.holders > 0 ? say('tam_wiz_holders', { count: server.holders }) : say('tam_wiz_no_holders');
    const small = element('small', '', line);
    if (server.fleetBlocks > 0) small.append(` · ${say('tam_fleet_blocks', { count: server.fleetBlocks })}`);
    about.append(title, small);
    option.append(about);
    option.addEventListener('click', () => {
      fields.targetGuildId.value = server.guildId;
      fields.targetName.value = server.name;
      fields.targetIcon.value = server.iconUrl ?? '';
      drawServers();
      follow();
    });
    results.append(option);
  }
}

async function searchServers() {
  const asked = search.value.trim();
  searchSaid.textContent = say(asked ? 'tam_wiz_search_results' : 'tam_wiz_search_default');
  if (!found.length) results.replaceChildren(element('p', 'tam-hint', say('tam_wiz_searching')));
  const answer = await fetch(`${api}/search?q=${encodeURIComponent(asked)}`).then((response) => (response.ok ? response.json() : null)).catch(() => null);
  found = answer?.servers ?? [];
  drawServers();
}
search.addEventListener('input', () => {
  clearTimeout(timer);
  timer = setTimeout(searchServers, 250);
});

// ── Who it touches today ────────────────────────────────
const preview = form.querySelector('[data-preview]');
let previewed = null;

/** The scans of several tags as one: a member aimed at twice counts once. */
function merged(scans) {
  const seen = new Set();
  const listed = scans.flatMap((scan) => scan.matches);
  const matches = listed.filter((match) => !seen.has(match.userId) && seen.add(match.userId));
  return {
    scanned: Math.max(0, ...scans.map((scan) => scan.scanned)),
    withTag: Math.max(0, ...scans.map((scan) => scan.withTag)),
    total: scans.reduce((sum, scan) => sum + scan.total, 0) - (listed.length - matches.length),
    matches,
  };
}

async function loadPreview() {
  const shown = JSON.stringify(draft()) + (isBulk() ? form.querySelector('[data-bulk]').value : '');
  if (previewed === shown) return;
  previewed = shown;
  preview.replaceChildren(element('p', 'tam-hint', say('tam_wiz_previewing')));
  const rule = { ...draft(), name: name.value.trim() || 'draft' };
  const scan = async (pattern) => send('POST', `${api}/scan`, { draft: { ...rule, pattern } });
  try {
    const scans = isBulk() ? await Promise.all(bulkTags().tags.map(scan)) : [await scan(rule.pattern)];
    const result = scans.length === 1 ? scans[0] : merged(scans);
    drawScan(preview, result, {
      describe: (match) => `@${match.username} · ${match.tag}`,
      none: 'tam_wiz_prev_none',
      note: say(value('effect') === 'ALLOW' ? 'tam_wiz_prev_allow_note' : 'tam_wiz_prev_block_note'),
    });
    if (result.total > result.matches.length) preview.append(element('p', 'tam-hint', say('tam_wiz_prev_more', { count: result.total - result.matches.length })));
  } catch {
    previewed = null;
    preview.replaceChildren(element('p', 'tam-note tam-note--warning', say('tam_wiz_prev_failed')));
  }
}

// ── The steps ───────────────────────────────────────────
let step = form.dataset.step;
const steps = () => (value('effect') === 'ALLOW' ? ['target', 'preview', 'confirm'] : STEPS);
const back = dialog.querySelector('[data-wizard-back]');
const cancel = dialog.querySelector('[data-wizard-cancel]');
const next = dialog.querySelector('[data-wizard-next]');
const save = dialog.querySelector('[data-wizard-save]');

function follow() {
  const shown = steps();
  if (!shown.includes(step)) step = 'target';
  const at = shown.indexOf(step);
  for (const part of form.querySelectorAll('[data-wizard-step]')) part.hidden = part.dataset.wizardStep !== step;
  form.querySelectorAll('[data-step-mark]').forEach((mark) => {
    const index = shown.indexOf(mark.dataset.stepMark);
    mark.hidden = index < 0;
    mark.querySelector('span').textContent = index < at ? '✓' : String(index + 1);
    mark.classList.toggle('tam-steps__done', index >= 0 && index < at);
    if (index === at) mark.setAttribute('aria-current', 'step');
    else mark.removeAttribute('aria-current');
  });
  back.hidden = at === 0;
  cancel.hidden = at !== 0;
  next.hidden = step === 'confirm';
  save.hidden = step !== 'confirm';

  // The target: a regex isn't offered for several tags at once.
  form.querySelector('[data-regex]').hidden = isBulk();
  if (isBulk() && value('matchMode') === 'REGEX') fields.matchMode.value = 'EXACT';
  const tooLong = value('targetType') === 'TEXT' && !isBulk() && fields.pattern.value.trim().length > patternMax();
  fields.pattern.maxLength = patternMax();
  const patternSaid = form.querySelector('[data-pattern-said]');
  patternSaid.hidden = !tooLong;
  patternSaid.textContent = say('tam_wiz_pattern_too_long', { max: patternMax() });
  if (fields.bulk && !isEdit) {
    const { tags, tooLong: long } = bulkTags();
    form.querySelector('[data-bulk-said]').textContent = long.length ? say('tam_wiz_bulk_too_long', { tags: long.join(', ') })
      : tags.length > MAX_BULK ? say('tam_wiz_bulk_too_many', { max: MAX_BULK })
        : say('tam_wiz_bulk_hint', { count: tags.length, max: MAX_BULK });
  }

  const question = form.querySelector('[data-response-question]');
  question.textContent = question.dataset.question.replace('{target}', targetLabel());
  const placeholders = JSON.parse(fields.message.dataset.placeholders);
  fields.message.placeholder = placeholders[value('action')] ?? '';
  proposeName();
  const rule = draft();
  const summary = rule.effect === 'ALLOW' ? say('tam_wiz_summary_allow', { target: targetLabel() })
    : say('tam_wiz_summary_block', { target: targetLabel(), action: say(`action_${rule.action}`) })
      + (rule.escalateAction ? ` ${say('tam_wiz_summary_escalate', { action: say(`action_${rule.escalateAction}`) })}` : '');
  form.querySelector('[data-summary]').textContent = summary;

  const missing = step === 'target' && !targetReady() ? 'tam_wiz_need_target'
    : step === 'response' && value('action') === 'ROLE' && !fields.roleId.value ? 'tam_wiz_need_role' : '';
  next.disabled = Boolean(missing);
  next.title = missing ? say(missing) : '';
  save.disabled = !name.value.trim();
}

function go(delta) {
  const shown = steps();
  const target = shown[shown.indexOf(step) + delta];
  if (!target) return;
  step = target;
  follow();
  if (step === 'preview') loadPreview();
}

back.addEventListener('click', () => go(-1));
next.addEventListener('click', () => go(1));
form.addEventListener('input', follow);
form.addEventListener('change', follow);
for (const button of form.querySelectorAll('[data-variable]')) {
  button.addEventListener('click', () => {
    fields.message.value += button.dataset.variable;
  });
}

// ── What it sends ───────────────────────────────────────
form.addEventListener('kotbo:write', ({ detail }) => {
  const rule = draft();
  if (!isBulk()) {
    detail.bodies = [rule];
    return;
  }
  // One rule by tag: named after it, or after the name written followed by it.
  const touched = 'touched' in name.dataset && rule.name;
  const tags = bulkTags().tags;
  detail.bodies = tags.map((tag) => ({
    ...rule,
    pattern: tag,
    name: touched ? `${rule.name} · ${tag}`.slice(0, 80) : say(rule.effect === 'ALLOW' ? 'tam_wiz_name_allow' : 'tam_wiz_name_block', { target: tag }),
  }));
  form.dataset.says = say('tam_wiz_bulk_created', { count: tags.length });
  form.dataset.stopped = say('tam_wiz_bulk_partial', { count: '{done}', total: tags.length });
});

searchServers();
follow();
if (step === 'preview') loadPreview();
