// The levels of `economy/difficulties.html`: the server says first what one of them
// would change, then changes it.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const MOST_SHOWN = 3;
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

/** Some rows, from the first to the last: they don't all fit. */
function sample(rows) {
  const amountOf = (value) => (typeof value === 'object' ? value.health : value);
  const gap = Math.max((rows.length - 1) / (MOST_SHOWN - 1), 1);
  return Array.from({ length: Math.min(rows.length, MOST_SHOWN) }, (_, index) => rows[Math.round(index * gap)])
    .map(({ name, before, after }) => ({ name, before: amountOf(before), after: amountOf(after) }));
}

for (const levels of document.querySelectorAll('[data-difficulties]')) {
  const [method, address] = levels.dataset.difficulties.split(' ');
  const texts = JSON.parse(levels.dataset.texts);
  const sent = JSON.parse(levels.dataset.sent);
  const buttons = [...levels.querySelectorAll('button')];

  async function pick(button) {
    const difficulty = button.value;
    const { updated, preview = [], protectedItems, protectedDrops, catalogItems } = await send(method, address, { ...sent, difficulty, preview: true });
    const untouched = protectedItems ?? protectedDrops;
    if (updated > 0) {
      const details = [
        `${texts.explains} ${filled(texts.count, { count: updated })}`,
        sample(preview).map((row) => filled(texts.row, row)).join('\n'),
        untouched > 0 && filled(texts.protected, { count: untouched }),
      ];
      const question = [button.dataset.question, ...details].filter(Boolean).join('\n');
      if (!await asks(question, { confirmLabel: texts.apply, tone: 'warning' })) return;
    }
    await send(method, address, { ...sent, difficulty });
    if (updated === 0 && texts.untouched) notices.success(filled(texts.untouched, { count: catalogItems ?? 0 }));
    location.reload();
  }

  levels.addEventListener('click', async ({ target }) => {
    const button = target.closest('button');
    if (!button || button.getAttribute('aria-pressed') === 'true') return;
    for (const one of buttons) one.disabled = true;
    try {
      await pick(button);
    } catch ({ reason }) {
      notices.error(typeof reason === 'string' ? reason : document.body.dataset.saveFailed);
    }
    for (const one of buttons) one.disabled = false;
  });
}
