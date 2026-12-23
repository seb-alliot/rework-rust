// What the list of the automations does in the browser, as `Workflows.svelte`:
// copy or duplicate an automation (both need its graph), read a shared code,
// show more of the journal. Opening the editor or a replay is asked of
// `editor.js` and `replay.js` by the events `kotbo:workflow-edit` and
// `kotbo:workflow-replay`; the address opens them too.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { read } from './read.js';
import { decodeWorkflowShare, encodeWorkflowShare, moderationActions } from '../../../../shared/workflow/share.js';
import { getAction } from '../../../../shared/workflow/library.js';
import { getNodeDef } from '../../../../shared/workflow/catalog.js';
import { SAID_BY_BOT } from '../../../../shared/workflow/said_by_bot.js';

const app = document.querySelector('[data-workflow-app]');
const api = app?.dataset.api;
const failure = (reason, fallback) => (typeof reason === 'string' && reason ? reason : fallback);
const fetchWorkflow = async (id) => (await read(`${api}/workflows/${id}`))?.workflow;

// ── Copy, duplicate ──
const cards = document.querySelector('[data-shares-texts]');
cards?.addEventListener('click', async ({ target }) => {
  const words = cards.dataset;
  const sharing = target.closest('[data-shares]');
  const duplicating = target.closest('[data-duplicates]');
  const button = sharing ?? duplicating;
  if (!button) return;
  button.disabled = true;
  try {
    const workflow = await fetchWorkflow(sharing?.dataset.shares ?? duplicating.dataset.duplicates);
    if (!workflow) return;
    if (sharing) {
      await navigator.clipboard.writeText(encodeWorkflowShare({ name: workflow.name, description: workflow.description, graph: workflow.graph }));
      notices.success(words.copied);
    } else {
      await send('POST', `${api}/workflows`, {
        name: words.copyName.replaceAll('{name}', workflow.name),
        description: workflow.description,
        enabled: false,
        graph: workflow.graph,
      });
      notices.success(words.duplicated);
      location.reload();
    }
  } catch ({ reason }) {
    notices.error(failure(reason, words.failed));
  } finally {
    button.disabled = false;
  }
});

// ── A shared code: it opens in the editor, switched off ──
const importing = document.querySelector('[data-imports]');
importing?.addEventListener('submit', async (event) => {
  event.preventDefault();
  const words = importing.dataset;
  const result = decodeWorkflowShare(importing.elements.code.value);
  if ('error' in result) return notices.error(result.error === 'version' ? words.version : words.invalid);
  const names = { BanMember: words.ban, KickMember: words.kick, TimeoutMember: words.timeout, DeleteMessage: words.delete };
  const moderation = moderationActions(result.workflow.graph);
  const question = [words.moderation, ...moderation.map((action) => `• ${names[action]}`)].join('\n');
  if (moderation.length && !await asks(question, { confirmLabel: words.confirmsLabel, tone: 'warning' })) return;
  importing.reset();
  const { name, description, graph } = result.workflow;
  dispatchEvent(new CustomEvent('kotbo:workflow-edit', { detail: { name, description: description ?? '', graph, notice: words.imported } }));
});

// ── The journal: more of it, and a run to replay ──
const runs = document.querySelector('[data-runs]');
const statuses = JSON.parse(document.getElementById('wf-run-statuses')?.textContent ?? '{}');
const names = JSON.parse(document.getElementById('wf-names')?.textContent ?? '{}');

// `21/12 18:30` or `Dec 21, 18:30`, where the server is, as `day_and_time`.
function dayAndTime(value) {
  const zone = runs.dataset.zone || undefined;
  const french = document.documentElement.lang.startsWith('fr');
  const parts = Object.fromEntries(new Intl.DateTimeFormat(french ? 'fr-FR' : 'en-US', { day: '2-digit', month: french ? '2-digit' : 'short', hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZone: zone })
    .formatToParts(new Date(value)).map(({ type, value: part }) => [type, part]));
  return french ? `${parts.day}/${parts.month} ${parts.hour}:${parts.minute}` : `${parts.month} ${Number(parts.day)}, ${parts.hour}:${parts.minute}`;
}

// As `failedStepLabel`: unless the error already starts with it, in the bot's
// words and not in the visitor's.
function failedStep(run) {
  if (!run.failedStep) return null;
  const label = getAction(run.failedStep)?.label ?? getNodeDef(run.failedStep)?.label ?? run.failedStep;
  const said = SAID_BY_BOT[run.failedStep] ?? run.failedStep;
  return run.error?.startsWith(said) ? null : label;
}

function rowOf(run) {
  const words = runs.dataset;
  const row = document.querySelector('[data-run-row]').content.firstElementChild.cloneNode(true);
  const button = row.querySelector('button');
  Object.assign(button.dataset, { replays: run.id, workflow: run.workflowId });
  const [label, tone] = statuses[run.status] ?? statuses.CANCELLED;
  const pill = row.querySelector('.wf-pill');
  pill.textContent = label;
  pill.classList.add(`wf-pill--${tone}`);
  row.querySelector('.wf-run__name').textContent = names[run.workflowId] ?? run.workflowId;
  row.querySelector('.wf-run__date').textContent = dayAndTime(run.startedAt);
  if (run.resumeAt && run.status === 'WAITING') {
    const resume = Object.assign(document.createElement('span'), { className: 'wf-run__resume', textContent: words.resume.replace('{date}', dayAndTime(run.resumeAt)) });
    row.querySelector('.wf-run__name').after(resume);
  }
  if (run.error) {
    const error = Object.assign(document.createElement('span'), { className: 'wf-run__error' });
    const step = failedStep(run);
    if (step) error.append(Object.assign(document.createElement('strong'), { textContent: words.failedStep.replace('{step}', step) }), ' ');
    error.append(run.error);
    button.append(error);
  }
  return row;
}

const more = document.querySelector('[data-more-runs]');
more?.addEventListener('click', async () => {
  const { api: path, status, workflow, before, page } = runs.dataset;
  const query = new URLSearchParams({ take: page, before });
  if (status) query.set('status', status);
  if (workflow) query.set('workflowId', workflow);
  more.disabled = true;
  try {
    const found = (await read(`${path}?${query}`))?.executions ?? [];
    runs.append(...found.map(rowOf));
    if (found.length) runs.dataset.before = found[found.length - 1].startedAt;
    more.hidden = found.length < Number(page);
  } catch ({ reason }) {
    notices.error(failure(reason, runs.dataset.failed));
  } finally {
    more.disabled = false;
  }
});

runs?.addEventListener('click', ({ target }) => {
  const run = target.closest('[data-replays]');
  if (!run) return;
  dispatchEvent(new CustomEvent('kotbo:workflow-replay', { detail: { id: run.dataset.replays, workflowId: run.dataset.workflow } }));
});
