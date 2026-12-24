// The whole of a ranking, in its dialog (`data-detail-list`): narrowed by its
// search box, sorted by volume or by name, either way, and shown by pages of
// `data-per-page` lines. Each line says its name in `data-name` and its volume
// in `data-volume`, and shows its place in its `data-rank` element.
const filled = (pattern, values) => pattern.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

const dressed = new WeakSet();

function dress(list) {
  if (dressed.has(list)) return;
  dressed.add(list);
  const holder = list.querySelector('[data-detail-lines]');
  const lines = [...holder.children];
  const perPage = Number(list.dataset.perPage) || 50;
  const search = list.querySelector('[data-detail-search]');
  const sort = list.querySelector('[data-detail-sort]');
  const order = list.querySelector('[data-detail-order]');
  const count = list.querySelector('[data-detail-count]');
  const empty = list.querySelector('[data-detail-empty]');
  const pages = list.querySelector('[data-detail-pages]');
  const page = list.querySelector('[data-detail-page]');
  const previous = list.querySelector('[data-detail-previous]');
  const next = list.querySelector('[data-detail-next]');
  let descending = true;
  let current = 1;

  const show = () => {
    const asked = search.value.trim().toLowerCase();
    const kept = lines.filter((line) => !asked || line.dataset.name.includes(asked));
    const byName = sort.value === 'name';
    kept.sort((a, b) => {
      const [first, second] = byName ? [a.dataset.name, b.dataset.name] : [Number(a.dataset.volume), Number(b.dataset.volume)];
      if (first < second) return descending ? 1 : -1;
      if (first > second) return descending ? -1 : 1;
      return 0;
    });
    const total = Math.max(1, Math.ceil(kept.length / perPage));
    current = Math.min(current, total);
    const start = (current - 1) * perPage;
    for (const line of lines) line.hidden = true;
    kept.forEach((line, at) => {
      holder.append(line);
      line.hidden = at < start || at >= start + perPage;
      const rank = line.querySelector('[data-rank]');
      if (rank) rank.textContent = at + 1;
    });
    count.textContent = filled(count.dataset.pattern, { count: kept.length, total: lines.length });
    empty.hidden = kept.length > 0;
    pages.hidden = total <= 1;
    page.textContent = filled(page.dataset.pattern, { current, total });
    previous.disabled = current === 1;
    next.disabled = current === total;
  };

  const restart = () => {
    current = 1;
    show();
  };
  search.addEventListener('input', restart);
  sort.addEventListener('change', restart);
  order.addEventListener('click', () => {
    descending = !descending;
    for (const icon of order.querySelectorAll('[data-order-icon]')) icon.hidden = (icon.dataset.orderIcon === 'desc') !== descending;
    restart();
  });
  previous.addEventListener('click', () => {
    current = Math.max(1, current - 1);
    show();
  });
  next.addEventListener('click', () => {
    current += 1;
    show();
  });
  show();
}

const dressAll = (within) => within.querySelectorAll('[data-detail-list]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
