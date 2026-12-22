// The side of a replay: the steps gone through, then the current one read in
// plain words — what it did on Discord (or would have, for a trial), its
// values, and what to do when it failed. `ReplayStepPanel.svelte`.
import { getNodeDef } from '../../../../shared/workflow/catalog.js';
import { el, fill, icon, text } from './dom.js';
import { messagePreviewOf, permissionHint, portLabel, readValue, roleChangeOf } from './replay_reading.js';

/** Past this many characters a text is folded: the panel reads at a glance. */
const LONG_TEXT = 120;

const STATUS = {
  OK: { label: () => text.wf_replay_status_ok, tone: 'ok' },
  ERROR: { label: () => text.wf_replay_status_error, tone: 'error' },
  SKIPPED: { label: () => text.wf_replay_status_skipped, tone: 'skipped' },
};

function statusOf(step) {
  return STATUS[step.status] ?? STATUS.SKIPPED;
}

function nodeLabel(nodeType) {
  return getNodeDef(nodeType)?.label ?? nodeType;
}

/** The message as Discord shows it: the page's model, filled. */
function discordMessage(message) {
  const model = document.querySelector('template[data-message-preview]');
  if (!model) return null;
  const preview = model.content.firstElementChild.cloneNode(true);
  preview.querySelector('.discord-message-preview__channel').textContent = `#${message.channel}`;
  const content = preview.querySelector('.discord-message-preview__content');
  content.textContent = message.content ?? '';
  content.hidden = !message.content;
  const embed = preview.querySelector('.discord-embed-preview');
  if (!message.embed) {
    embed?.remove();
    return preview;
  }
  if (!embed) return preview;
  embed.style.setProperty('--embed-color', message.embed.color);
  const title = embed.querySelector('.discord-embed-preview__title');
  title.textContent = message.embed.title;
  title.hidden = !message.embed.title;
  const body = embed.querySelector('.discord-embed-preview__body');
  body.textContent = message.embed.description;
  body.hidden = !message.embed.description;
  return preview;
}

function roleSentence(change, isTest) {
  const names = { member: change.member, role: change.role };
  if (change.added) return fill(isTest ? text.wf_replay_role_added_test : text.wf_replay_role_added, names);
  return fill(isTest ? text.wf_replay_role_removed_test : text.wf_replay_role_removed, names);
}

/** A value of the step: a badge for a mention, a long text is folded. */
function value(raw) {
  const read = readValue(raw);
  if (read.kind === 'mention') return el('span', { class: 'wf-replay-mention' }, read.text);
  if (read.kind === 'empty') return el('span', { class: 'wf-replay-quiet' }, read.text);
  const words = el('span', { class: 'wf-replay-value' }, read.text);
  if (words.textContent.length <= LONG_TEXT) return words;
  words.classList.add('is-folded');
  const toggle = el('button', { type: 'button', class: 'wf-replay-link' }, text.wf_replay_show_more);
  toggle.addEventListener('click', () => {
    const isFolded = words.classList.toggle('is-folded');
    toggle.textContent = isFolded ? text.wf_replay_show_more : text.wf_replay_show_less;
  });
  return [words, toggle];
}

function values(step, side, title) {
  const entries = Object.entries(step[side] ?? {});
  // An empty section teaches nothing: it is left out.
  if (entries.length === 0) return null;
  return el(
    'section',
    { class: 'wf-replay-card' },
    el('h3', { class: 'wf-replay-card__title' }, title),
    el(
      'dl',
      { class: 'wf-replay-values' },
      entries.map(([key, raw]) => el('div', {}, el('dt', {}, portLabel(step.nodeType, key, side)), el('dd', {}, value(raw)))),
    ),
  );
}

/**
 * `{node, show(index)}`. `onSeek(index)` is called when a step of the list is
 * picked, `onFix(nodeId)` when the failed step is to be corrected.
 */
export function stepPanel({ steps, graph, isTest, mayFix, onSeek, onFix }) {
  const rows = steps.map((step, position) =>
    el(
      'button',
      { type: 'button', class: 'wf-replay-step', onclick: () => onSeek(position) },
      el('span', { class: 'wf-replay-step__rank' }, position + 1),
      el('span', { class: `wf-replay-dot wf-replay-dot--${statusOf(step).tone}` }),
      el('span', { class: 'wf-replay-step__name' }, nodeLabel(step.nodeType)),
    ),
  );
  const current = el('div', { class: 'wf-replay-panel__current' });
  const node = el(
    'aside',
    { class: 'wf-replay-panel' },
    el(
      'nav',
      { class: 'wf-replay-card', 'aria-label': text.wf_replay_steps },
      el('h3', { class: 'wf-replay-card__title' }, text.wf_replay_steps),
      el('ol', { class: 'wf-replay-steps' }, rows.map((row) => el('li', {}, row))),
    ),
    current,
  );

  function failure(step) {
    if (!step.error) return null;
    const hint = permissionHint(step.error);
    const permissions = hint?.permissions.join(', ');
    return el(
      'div',
      { class: 'wf-replay-failure' },
      el('p', {}, step.error),
      hint
        ? el(
            'p',
            { class: 'wf-replay-failure__hint' },
            hint.channel === null
              ? fill(text.wf_replay_permission_hint_server, { permissions })
              : fill(text.wf_replay_permission_hint_channel, { permissions, channel: hint.channel }),
          )
        : null,
      mayFix
        ? el('button', { type: 'button', class: 'wf-replay-link wf-replay-link--error', onclick: () => onFix(step.nodeId) }, icon('pen', 11), text.wf_replay_fix_step)
        : null,
    );
  }

  /** What the step did on Discord, when it writes a message or changes a role. */
  function effect(step) {
    if (step.status === 'SKIPPED') return null;
    const inputs = step.inputs ?? {};
    const config = graph.nodes.find((each) => each.id === step.nodeId)?.config ?? {};
    const message = messagePreviewOf(step.nodeType, inputs, config);
    const change = message ? null : roleChangeOf(step.nodeType, inputs);
    const shown = message ? discordMessage(message) : change ? el('p', { class: 'wf-replay-effect' }, roleSentence(change, isTest)) : null;
    if (!shown) return null;
    return el('section', { class: 'wf-replay-card' }, el('h3', { class: 'wf-replay-card__title' }, isTest ? text.wf_replay_effect_test : text.wf_replay_effect), shown);
  }

  return {
    node,
    show(index) {
      rows.forEach((row, position) => {
        row.classList.toggle('is-on', position === index);
        if (position === index) row.setAttribute('aria-current', 'step');
        else row.removeAttribute('aria-current');
      });
      const step = steps[index];
      if (!step) {
        current.replaceChildren();
        return;
      }
      const status = statusOf(step);
      current.replaceChildren(
        ...[
          el(
            'section',
            { class: 'wf-replay-card' },
            el(
              'div',
              { class: 'wf-replay-card__head' },
              el('span', { class: 'wf-replay-card__name' }, nodeLabel(step.nodeType)),
              el('span', { class: `wf-replay-status wf-replay-status--${status.tone}` }, status.label()),
            ),
            el('p', { class: 'wf-replay-quiet' }, fill(text.wf_replay_duration, { n: step.durationMs })),
            failure(step),
          ),
          effect(step),
          values(step, 'inputs', text.wf_replay_inputs),
          values(step, 'outputs', text.wf_replay_outputs),
        ].filter(Boolean),
      );
    },
  };
}
