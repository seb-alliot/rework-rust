// Silent members of Analytics: the search of the table sent as it is written, and
// the cleanup in two steps: who would be kicked, then their number written to
// confirm.
import { notices } from 'kotbo/notices';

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
    const execute = dialog.querySelector('[data-ghost-prunes]');
    const asks = prune.querySelector('[data-ghost-asks]');
    const preview = prune.querySelector('[data-ghost-preview]');
    const cleanup = prune.querySelector('[data-ghost-cleanup]');
    let usual;
    cleanup.addEventListener('htmx:beforeRequest', () => {
      usual = atWork(execute);
    });
    cleanup.addEventListener('htmx:afterRequest', () => {
      usual?.();
      show();
    });

    const targets = () => [...prune.querySelectorAll('[data-ghost-target][aria-pressed="true"]')].map((button) => button.dataset.ghostTarget);
    const found = () => [...preview.querySelectorAll('[data-ghost-candidate]')].map((line) => line.dataset.ghostCandidate);
    const confirmBox = () => preview.querySelector('[data-ghost-confirm]');
    const isConfirmed = () => confirmBox()?.value.trim() === String(found().length);

    function show() {
      preview.hidden = !preview.childElementCount;
      execute.querySelector('span').textContent = filled(execute.dataset.label, { n: found().length });
      execute.setAttribute('aria-disabled', String(!isConfirmed()));
      execute.title = isConfirmed() ? '' : execute.dataset.unconfirmed;
      const box = confirmBox();
      if (!box) return;
      const isWrong = Boolean(box.value) && !isConfirmed();
      preview.querySelector('[data-ghost-mismatch]').hidden = !isWrong;
      box.classList.toggle('ghosts__confirm--wrong', isWrong);
    }

    /** Whatever changes the aim forgets the preview, even one on its way. */
    function forget() {
      window.htmx.trigger(asks, 'htmx:abort');
      preview.replaceChildren();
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

    // Before the form is sent.
    asks.querySelector('[type="submit"]').addEventListener('click', (event) => {
      asks.elements.statuses.value = targets().join(',');
      if (asks.elements.statuses.value) return;
      event.preventDefault();
      notices.error(prune.dataset.pickOne);
    });
    preview.addEventListener('htmx:afterSwap', show);
    preview.addEventListener('input', show);

    execute.addEventListener('click', () => {
      if (!isConfirmed()) {
        notices.error(execute.dataset.unconfirmed);
        return;
      }
      // The bot kicks them: the answer draws the view again.
      const { statuses, userIds, confirmCount, reason } = cleanup.elements;
      statuses.value = targets().join(',');
      userIds.value = found().join(',');
      confirmCount.value = found().length;
      reason.value = root.querySelector('[name="pruneReason"]')?.value || prune.dataset.reason || '';
      cleanup.requestSubmit();
    });

    show();
  }
}

const dressAll = (within) => within.querySelectorAll('[data-ghosts]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
