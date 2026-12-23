// Silent members of Analytics: the statuses counted again, the search of the
// table sent as it is written, and the cleanup in two steps: who would be
// kicked, then their number written to confirm.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const SEARCH_WAIT = 350;
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

const root = document.querySelector('[data-ghosts]');
if (root) {
  const { api, failed } = root.dataset;
  const why = (error) => notices.error((typeof error.reason === 'string' && error.reason) || failed);

  /** Shows `button` at work while `task` runs. */
  async function busy(button, task) {
    const label = button.querySelector('span');
    const usual = label.textContent;
    button.disabled = true;
    label.textContent = button.dataset.busy;
    try {
      return await task();
    } catch (error) {
      why(error);
      return undefined;
    } finally {
      button.disabled = false;
      label.textContent = usual;
    }
  }

  const recompute = root.querySelector('[data-ghost-recomputes]');
  recompute?.addEventListener('click', async () => {
    const answer = await busy(recompute, () => send('POST', `${api}/recompute`));
    if (!answer) return;
    const total = Object.values(answer.counts ?? {}).reduce((sum, count) => sum + count, 0);
    notices.success(filled(root.dataset.recomputed, { n: total }));
    location.reload();
  });

  // The table is searched as its box is written in; the cursor goes back to
  // the end of what was asked.
  const search = root.querySelector('[data-ghost-search]');
  if (search) {
    const box = search.elements.q;
    if (box.value) box.setSelectionRange(box.value.length, box.value.length);
    let timer;
    box.addEventListener('input', () => {
      clearTimeout(timer);
      timer = setTimeout(() => search.requestSubmit(), SEARCH_WAIT);
    });
  }

  const prune = root.querySelector('[data-ghost-prune]');
  if (prune) {
    const dialog = prune.closest('dialog');
    const texts = prune.dataset;
    const previewButton = prune.querySelector('[data-ghost-previews]');
    const execute = dialog.querySelector('[data-ghost-prunes]');
    const confirmBox = prune.querySelector('[data-ghost-confirm]');
    const mismatch = prune.querySelector('[data-ghost-mismatch]');
    let preview = null;

    const targets = () => [...prune.querySelectorAll('[data-ghost-target][aria-pressed="true"]')].map((button) => button.dataset.ghostTarget);
    const isConfirmed = () => Boolean(preview) && preview.candidates.length > 0 && confirmBox.value.trim() === String(preview.candidates.length);
    const date = (iso) => (iso
      ? new Date(iso).toLocaleDateString(document.documentElement.lang || undefined, { day: '2-digit', month: 'short', year: 'numeric' })
      : texts.never);

    function show() {
      const found = preview?.candidates ?? [];
      prune.querySelector('[data-ghost-preview]').hidden = !preview;
      execute.querySelector('span').textContent = filled(execute.dataset.label, { n: found.length });
      execute.setAttribute('aria-disabled', String(!isConfirmed()));
      execute.title = isConfirmed() ? '' : execute.dataset.unconfirmed;
      mismatch.hidden = !confirmBox.value || isConfirmed();
      confirmBox.classList.toggle('ghosts__confirm--wrong', !mismatch.hidden);
      if (!preview) return;
      prune.querySelector('[data-ghost-summary]').textContent = filled(texts.summary, { n: found.length, p: preview.protectedCount });
      prune.querySelector('[data-ghost-truncated]').hidden = !preview.truncated;
      prune.querySelector('[data-ghost-safe]').hidden = found.length > 0;
      prune.querySelector('[data-ghost-found]').hidden = found.length === 0;
      prune.querySelector('[data-ghost-count]').textContent = found.length;
      prune.querySelector('[data-ghost-candidates]').replaceChildren(...found.map((candidate) => {
        const line = document.createElement('div');
        const name = document.createElement('span');
        name.textContent = candidate.displayName || candidate.username;
        const last = document.createElement('span');
        last.textContent = date(candidate.lastAnyActivityAt);
        line.append(name, last);
        return line;
      }));
    }

    /** Whatever changes the aim forgets the preview. */
    function forget() {
      preview = null;
      confirmBox.value = '';
      show();
    }

    // Opened anew each time: the inactive ones alone, nothing previewed.
    root.querySelector('[data-opens="ghost-prune"]').addEventListener('click', () => {
      for (const button of prune.querySelectorAll('[data-ghost-target]')) button.setAttribute('aria-pressed', String(button.dataset.ghostTarget === 'INACTIVE'));
      forget();
    });

    prune.addEventListener('click', ({ target }) => {
      const picked = target.closest('[data-ghost-target]');
      if (!picked) return;
      picked.setAttribute('aria-pressed', String(picked.getAttribute('aria-pressed') !== 'true'));
      forget();
    });

    previewButton.addEventListener('click', async () => {
      if (targets().length === 0) return notices.error(texts.pickOne);
      confirmBox.value = '';
      const answer = await busy(previewButton, () => send('POST', `${api}/prune/preview`, { statuses: targets() }));
      if (answer) preview = answer;
      show();
    });

    confirmBox.addEventListener('input', show);

    execute.addEventListener('click', async () => {
      if (!isConfirmed()) return notices.error(execute.dataset.unconfirmed);
      const result = await busy(execute, () => send('POST', `${api}/prune`, {
        statuses: targets(),
        userIds: preview.candidates.map((candidate) => candidate.userId),
        confirmCount: preview.candidates.length,
        reason: root.querySelector('[name="pruneReason"]')?.value || texts.reason || undefined,
      }));
      if (!result) return show();
      if (result.status === 'COMPLETED') notices.success(filled(texts.done, { n: result.successCount }));
      else if (result.status === 'PARTIAL') notices.warning(filled(texts.partial, { n: result.successCount, f: result.failureCount }));
      else notices.error(texts.noneDone);
      location.reload();
    });

    show();
  }
}
