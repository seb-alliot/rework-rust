// The replay of a run and the trial of a draft, as `Workflows.svelte` shows
// them. Nothing is run again: the trace is read step by step on the graph. A
// run opens on `kotbo:workflow-replay` (`list.js`) or from the address
// (`?execution=&workflow=`, the link of the failure alerts); `editor.js` calls
// `openTest` for a dry run of its draft.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { send } from 'kotbo/send';
import { el, fill, icon, text } from './dom.js';
import { graphEditor } from './graph_editor.js';
import { goTo } from './kept_filters.js';
import { memberSearch } from './replay_member_search.js';
import { failedNodeId, testReplayStatus } from './replay_reading.js';
import { stepPanel } from './replay_step_panel.js';

/** Those of the page shown. */
let app;
let list;

function reasonOf(error) {
  return error?.explained || error?.reason || text.wf_error;
}

/** Where the page's buttons go, made when the header has none. */
function headerActions() {
  const header = document.querySelector('.page-header');
  let actions = header?.querySelector('.page-header__actions');
  if (header && !actions) {
    actions = el('div', { class: 'page-header__actions' });
    header.append(actions);
  }
  return actions ?? null;
}

function banner(tone, iconName, ...words) {
  return el('div', { class: `wf-replay-banner wf-replay-banner--${tone}` }, icon(iconName, 14), el('span', {}, ...words));
}

/**
 * Draws a trace in `container`: the transport, the graph stopped at the step
 * chosen and the panel that reads it. `trial` is `null` for a past run, or
 * `{source, member, api, onMember(member | null)}` for a dry run. Gives back
 * what stops the graph listening.
 */
function drawTrace(container, { graph, steps, status, error, startAt = 0, trial = null, mayFix, onFix }) {
  let index = Math.min(Math.max(startAt, 0), steps.length - 1);
  const last = steps.length - 1;

  const previous = el('button', { type: 'button', class: 'wf-replay-move', 'aria-label': text.wf_replay_previous, onclick: () => seek(index - 1) }, icon('chevron-left', 14));
  const next = el('button', { type: 'button', class: 'wf-replay-move', 'aria-label': text.wf_replay_next, onclick: () => seek(index + 1) }, icon('chevron-right', 14));
  const position = el('span', { class: 'wf-replay-position' });
  const cursor = el('input', { type: 'range', class: 'wf-replay-cursor', min: 0, max: last, step: 1 });
  cursor.addEventListener('input', () => seek(Number(cursor.value)));

  const canvas = el('div', { class: 'wf-replay-canvas' });
  const panel = stepPanel({ steps, graph, isTest: trial !== null, mayFix, onSeek: seek, onFix });

  let member = null;
  const pieces = [];
  if (trial) {
    const playedBy = trial.member ? fill(text.wf_test_banner_sample_member, { name: trial.member.displayName || trial.member.username }) : text.wf_test_banner_sample;
    pieces.push(banner('trial', 'flask-conical', trial.source === 'last' ? text.wf_test_banner_last : playedBy));
    member = memberSearch({ api: trial.api, id: 'wf-test-member', chosen: trial.member, onSelect: trial.onMember });
    pieces.push(
      el(
        'div',
        { class: 'wf-replay-played-by' },
        el('label', { for: 'wf-test-member' }, text.wf_test_member_label),
        member.node,
        trial.member ? el('button', { type: 'button', class: 'wf-replay-me', onclick: () => trial.onMember(null) }, text.wf_test_member_me) : null,
      ),
    );
    if (status === 'WAITING') pieces.push(banner('warning', 'alert-triangle', text.wf_test_suspended));
  }
  pieces.push(
    el(
      'div',
      { class: 'wf-replay-transport' },
      el('div', { class: 'wf-replay-moves' }, previous, next),
      position,
      cursor,
      error ? el('span', { class: 'wf-replay-error', title: error }, error) : null,
    ),
    el('div', { class: 'wf-replay-body' }, canvas, panel.node),
  );
  container.replaceChildren(el('div', { class: 'wf-replay' }, pieces));

  const drawn = graphEditor(canvas, {
    graph,
    readonly: true,
    replaySteps: steps,
    replayIndex: index,
    // Picking a node replays up to its last passage: the natural reading when
    // a loop went through it several times.
    onSelectNode: (nodeId) => {
      const passage = steps.findLastIndex((step) => step.nodeId === nodeId);
      if (passage >= 0) seek(passage);
    },
  });

  function show() {
    const where = fill(text.wf_replay_position, { n: index + 1, total: steps.length });
    position.textContent = where;
    cursor.value = String(index);
    cursor.setAttribute('aria-label', where);
    previous.disabled = index === 0;
    next.disabled = index >= last;
    panel.show(index);
  }

  function seek(to) {
    const wanted = Math.min(last, Math.max(0, to));
    if (wanted === index) return;
    index = wanted;
    drawn.showStep(index);
    show();
  }

  show();
  return {
    /** While another trial runs, the member can't be changed. */
    wait(isWaiting) {
      member?.disable(isWaiting);
      container.querySelector('.wf-replay-me')?.toggleAttribute('disabled', isWaiting);
    },
    destroy() {
      drawn.destroy();
    },
  };
}

// ── A past run ──────────────────────────────────────────────────────────────

let isOpening = false;

/**
 * The graph comes from the automation and not from the run: only the trace is
 * kept step by step. One changed since shows steps of nodes that are gone,
 * which the graph leaves out.
 */
async function openRun({ id, workflowId }) {
  if (isOpening || !app || !id || !workflowId) return;
  isOpening = true;
  const asking = app;
  try {
    const { api, here } = app.dataset;
    const [detail, workflow] = await Promise.all([
      read(`${api}/workflows/executions/${encodeURIComponent(id)}`),
      read(`${api}/workflows/${encodeURIComponent(workflowId)}`),
    ]);
    if (!detail?.execution || !workflow?.workflow || !asking.isConnected) return;
    const run = detail.execution;
    if (run.steps.length === 0) {
      notices.error(text.wf_replay_empty);
      return;
    }

    /** The saved automation opens in the editor, on the step to correct. */
    const fix = (nodeId) => {
      const address = new URL(here, location.href);
      address.searchParams.set('edit', workflowId);
      if (nodeId) address.searchParams.set('focus', nodeId);
      goTo(address);
    };
    const mayFix = app.dataset.mayConfigure === 'true';
    const failed = failedNodeId(run.steps);

    if (list) list.hidden = true;
    for (const other of app.children) other.hidden = true;
    const container = el('div', { class: 'wf-replay-view' });
    app.append(container);
    app.hidden = false;
    // A replay changes nothing: it stays open to who may not configure.
    headerActions()?.replaceChildren(
      ...[
        el('button', { type: 'button', class: 'btn btn-secondary btn-sm', onclick: () => goTo() }, text.wf_back),
        mayFix && failed ? el('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: () => fix(failed) }, icon('pen', 14), text.wf_fix_in_editor) : null,
      ].filter(Boolean),
    );
    drawTrace(container, { graph: workflow.workflow.graph, steps: run.steps, status: run.status, error: run.error, mayFix, onFix: fix });
  } catch (error) {
    notices.error(reasonOf(error));
  } finally {
    isOpening = false;
  }
}

addEventListener('kotbo:workflow-replay', ({ detail }) => {
  openRun(detail ?? {});
});

onPage('[data-workflow-app]', (found) => {
  app = found;
  list = document.querySelector('[data-workflow-list]');
  const address = new URL(location.href);
  const linked = { id: address.searchParams.get('execution'), workflowId: address.searchParams.get('workflow') };
  if (linked.id && linked.workflowId) {
    // Taken out at once: reloading the page must not open the replay again.
    address.searchParams.delete('execution');
    address.searchParams.delete('workflow');
    history.replaceState(history.state, '', address);
    openRun(linked);
  }
});

// ── The trial of a draft ────────────────────────────────────────────────────

/**
 * A dry run of the draft, saved or not: its trace is read as a real run is,
 * from the step that failed if any. `show()` is called once there is a trace
 * to show; `back(nodeId | null)` returns to the draft. Throws what the server
 * refuses on the first run, for `editor.js` to say.
 */
export async function openTest(container, { api, graph, workflowId, actions, show, back }) {
  let member = null;
  let shown = null;
  let isRunning = false;

  async function run() {
    const answer = await send('POST', `${api}/workflows/test`, {
      graph,
      workflowId,
      memberId: member?.id ?? null,
      source: workflowId ? 'last' : 'sample',
    });
    const test = answer?.test;
    if (!test || test.steps.length === 0) {
      notices.error(text.wf_test_nothing);
      return false;
    }
    const steps = test.steps.map((step) => ({ ...step, error: step.error ?? null }));
    if (!shown) show();
    // Back from a trial: to the draft, on the step that failed if any.
    actions?.replaceChildren(
      el('button', { type: 'button', class: 'btn btn-secondary btn-sm', onclick: () => leaveFor(failedNodeId(steps)) }, text.wf_back_to_editor),
    );
    shown?.destroy();
    shown = drawTrace(container, {
      graph,
      steps,
      status: testReplayStatus(test.status),
      error: test.error,
      startAt: Math.max(0, steps.findIndex((step) => step.status === 'ERROR')),
      trial: { source: test.source, member, api, onMember: playWith },
      mayFix: true,
      onFix: leaveFor,
    });
    return true;
  }

  function leaveFor(nodeId) {
    shown?.destroy();
    shown = null;
    back(nodeId ?? null);
  }

  /** Runs the trial again with another member, or with oneself when `null`. */
  async function playWith(chosen) {
    if (isRunning) return;
    isRunning = true;
    const before = member;
    member = chosen;
    shown?.wait(true);
    try {
      // A trial that shows nothing leaves the trace on screen, with the
      // member it was played with.
      if (!(await run())) member = before;
    } catch (error) {
      member = before;
      notices.error(reasonOf(error));
    } finally {
      isRunning = false;
      shown?.wait(false);
    }
  }

  await run();
}
