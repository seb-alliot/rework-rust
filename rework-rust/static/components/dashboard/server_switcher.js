// The window of the servers (`server_switcher.html`): a `[data-opens-servers]` opens it,
// or closes it, and the arrows move in it.
import { serverList } from 'kotbo/server-list';

const switcher = document.getElementById('server-switcher');
if (switcher) follow();

function follow() {
  const field = switcher.querySelector('[data-server-search]');
  let selected = 0;

  const shown = () => [...switcher.querySelectorAll('[data-server]')].filter((row) => !row.closest('[hidden]'));

  function select(at, { scrolls = true } = {}) {
    const rows = shown();
    selected = Math.max(0, Math.min(at, rows.length - 1));
    for (const row of switcher.querySelectorAll('[data-selected]')) row.removeAttribute('data-selected');
    rows[selected]?.setAttribute('data-selected', '');
    if (scrolls) rows[selected]?.scrollIntoView({ block: 'nearest' });
  }

  const draw = serverList(switcher, () => select(selected));

  field.addEventListener('input', () => select(0));
  field.addEventListener('keydown', (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) select(selected + step);
    else if (event.key === 'Enter') shown()[selected]?.click();
    else return;
    event.preventDefault();
  });
  // A pointer that rests where the window opens picks nothing.
  switcher.addEventListener('mousemove', ({ target, movementX, movementY }) => {
    if (!movementX && !movementY) return;
    const at = shown().indexOf(target.closest('[data-server]'));
    if (at >= 0 && at !== selected) select(at, { scrolls: false });
  });
  switcher.addEventListener('click', (event) => {
    const row = event.target.closest('[data-server]');
    if (row?.ariaCurrent) event.preventDefault();
    if (row || event.target === switcher) switcher.close();
  });
  document.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-opens-servers]')) return;
    if (switcher.open) {
      switcher.close();
      return;
    }
    field.value = '';
    selected = 0;
    draw();
    switcher.showModal();
    field.focus();
    select(0);
  });
}
