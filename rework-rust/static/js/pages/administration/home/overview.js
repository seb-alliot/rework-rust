// `/admin` (`pages/administration/overview.html`): finds a server by its name or
// its id among all of them.
import { onPage } from 'kotbo/page';

const MOST_FOUND = 6;
onPage('#overview', (_, signal) => {
  /** What is searched for stays when the page is read again. */
  let asked = '';

  function drawn(template, { id, name, initial, icon, members }) {
    const line = template.content.cloneNode(true);
    line.querySelector('a').href = `/admin/servers/${id}`;
    const face = line.querySelector('.server-line__icon');
    if (icon) face.append(Object.assign(document.createElement('img'), { crossOrigin: 'anonymous', loading: 'lazy', alt: '', src: icon }));
    else face.textContent = initial;
    line.querySelector('.server-line__name').textContent = name;
    line.querySelector('.server-line__count').textContent = members;
    return line;
  }

  function find() {
    const template = document.querySelector('[data-finder] template');
    if (!template) return;
    const searched = asked.trim().toLowerCase();
    const found = JSON.parse(template.dataset.servers)
      .filter(({ id, name }) => !searched || name.toLowerCase().includes(searched) || id.includes(searched))
      .slice(0, MOST_FOUND);
    document.querySelector('[data-found]').replaceChildren(...found.map((server) => drawn(template, server)));
    const none = document.querySelector('[data-found-none]');
    none.textContent = none.dataset.foundNone.replace('{query}', () => asked);
    none.hidden = found.length > 0;
  }

  document.addEventListener('input', ({ target }) => {
    if (target.id !== 'finder-search') return;
    asked = target.value;
    find();
  }, { signal });
  document.addEventListener('kotbo:replaced', () => {
    if (!asked) return;
    document.getElementById('finder-search').value = asked;
    find();
  }, { signal });
});
