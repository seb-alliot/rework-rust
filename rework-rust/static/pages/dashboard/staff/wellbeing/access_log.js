// The journal of the cell, taken away as a file for an audit: the accesses,
// the decisions and the settings of the last twelve months, nothing a case
// holds. The bot writes down that it was taken.
import { notices } from 'kotbo/notices';
import { read } from 'kotbo/read';
import { saveFile } from 'kotbo/save-file';

let isTaking = false;

document.addEventListener('click', async ({ target }) => {
  const takes = target.closest('[data-takes-journal]');
  if (!takes || isTaking) return;
  isTaking = true;
  takes.disabled = true;
  try {
    const journal = await read(takes.dataset.takesJournal, { as: 'file' });
    saveFile(`journal-cellule-bien-etre-${new Date().toISOString().slice(0, 10)}.csv`, journal);
  } catch ({ reason }) {
    notices.error(reason || takes.dataset.failed);
  } finally {
    isTaking = false;
    takes.disabled = false;
  }
});

// Asked for, the access waits for someone else: the window is done.
document.addEventListener('kotbo:says', ({ target }) => {
  if (target.id !== 'wb-emergency-form') return;
  target.closest('dialog').close();
  target.reset();
  target.querySelector('[data-member-search]').dispatchEvent(new Event('kotbo:clear'));
});

// The tab says how many accesses wait.
document.addEventListener('kotbo:added', ({ target }) => {
  if (target.id !== 'wb-access') return;
  const tab = document.getElementById('tab-access');
  const { waiting } = target.dataset;
  let badge = tab?.querySelector('.tabs__count');
  if (!waiting) return void badge?.remove();
  badge ??= tab?.appendChild(Object.assign(document.createElement('span'), { className: 'tabs__count' }));
  if (badge) badge.textContent = waiting;
});
