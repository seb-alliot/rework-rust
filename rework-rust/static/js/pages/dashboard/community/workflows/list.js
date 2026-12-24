// What the list of the automations does in the browser, as `Workflows.svelte`:
// copy an automation as a code, read such a code. Opening the editor or a replay is
// asked of `editor.js` and `replay.js` by the events `kotbo:workflow-edit` and
// `kotbo:workflow-replay`; the address opens them too. The list is drawn again by
// htmx: the listeners are on the document.
import { asks, notices } from 'kotbo/notices';
import { read } from './read.js';
import { decodeWorkflowShare, encodeWorkflowShare, moderationActions } from '../../../../shared/workflow/share.js';

const app = document.querySelector('[data-workflow-app]');
const api = app?.dataset.api;
const failure = (reason, fallback) => (typeof reason === 'string' && reason ? reason : fallback);
const fetchWorkflow = async (id) => (await read(`${api}/workflows/${id}`))?.workflow;

// ── Copy ──
document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-shares]');
  if (!button) return;
  const words = button.closest('[data-shares-texts]').dataset;
  button.disabled = true;
  try {
    const workflow = await fetchWorkflow(button.dataset.shares);
    if (!workflow) return;
    await navigator.clipboard.writeText(encodeWorkflowShare({ name: workflow.name, description: workflow.description, graph: workflow.graph }));
    notices.success(words.copied);
  } catch ({ reason }) {
    notices.error(failure(reason, words.failed));
  } finally {
    button.disabled = false;
  }
});

// ── A shared code: it opens in the editor, switched off ──
document.addEventListener('submit', async (event) => {
  const importing = event.target.closest('[data-imports]');
  if (!importing) return;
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

// ── A run to replay ──
document.addEventListener('click', ({ target }) => {
  const run = target.closest('[data-replays]');
  if (!run) return;
  dispatchEvent(new CustomEvent('kotbo:workflow-replay', { detail: { id: run.dataset.replays, workflowId: run.dataset.workflow } }));
});
