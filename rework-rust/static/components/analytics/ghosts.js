// Silent members of Analytics: the search of the table sent as it is written, and
// the cleanup in two steps: who would be kicked, then their number written to
// confirm.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const SEARCH_WAIT = 350;
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

/** Shows `button` at work; what is returned puts it back. */
function atWork(button) {
  const label = button.querySelector('span');
  const usual = label.textContent;
  button.disabled = true;
  label.textContent = button.dataset.busy;
  return () => {
    button.disabled = false;
    label.textContent = usual;
  };
}

// A button that sends a form of the page says so too, until its answer is there.
const sending = new WeakMap();
document.addEventListener('htmx:beforeRequest', ({ detail: { xhr, requestConfig } }) => {
  const button = requestConfig.triggeringEvent?.submitter;
  if (button?.closest('[data-ghosts]') && button.dataset.busy) sending.set(xhr, atWork(button));
});
document.addEventListener('htmx:afterRequest', ({ detail: { xhr } }) => sending.get(xhr)?.());

const dressed = new WeakSet();

function dress(root) {
  if (dressed.has(root)) return;
  dressed.add(root);
  const { api, failed } = root.dataset;
  const why = (error) => notices.error((typeof error.reason === 'string' && error.reason) || failed);

  /** Shows `button` at work while `task` runs. */
  async function busy(button, task) {
    const usual = atWork(button);
    try {
      return await task();
    } catch (error) {
      why(error);
      return undefined;
    } finally {
      usual();
    }
  }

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
    const cleanup = prune.querySelector('[data-ghost-cleanup]');
    let usual;
    cleanup.addEventListener('htmx:beforeRequest', () => {
      usual = atWork(execute);
    });
    cleanup.addEventListener('htmx:afterRequest', () => {
      usual?.();
      show();
    });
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

    execute.addEventListener('click', () => {
      if (!isConfirmed()) {
        notices.error(execute.dataset.unconfirmed);
        return;
      }
      // The bot kicks them: the answer draws the view again.
      const { statuses, userIds, confirmCount, reason } = cleanup.elements;
      statuses.value = targets().join(',');
      userIds.value = preview.candidates.map((candidate) => candidate.userId).join(',');
      confirmCount.value = preview.candidates.length;
      reason.value = root.querySelector('[name="pruneReason"]')?.value || texts.reason || '';
      cleanup.requestSubmit();
    });

    show();
  }
}

const dressAll = (within) => within.querySelectorAll('[data-ghosts]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
