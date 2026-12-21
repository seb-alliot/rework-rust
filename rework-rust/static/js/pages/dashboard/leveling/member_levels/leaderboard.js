// Looks for a member as their name is written, and turns the pages, without
// opening the page again.
import { applyComputedStyles } from 'kotbo/styles';

const PATIENCE = 300;
const search = document.querySelector('.level-search');
let timer;
let turn = 0;

async function open(address) {
  const now = ++turn;
  const ranking = document.getElementById('ranking');
  ranking.setAttribute('aria-busy', 'true');
  const content = await fetch(address).then((response) => (response.ok ? response.text() : '')).catch(() => '');
  if (now !== turn) return;
  const fresh = new DOMParser().parseFromString(content, 'text/html').getElementById('ranking');
  if (!fresh) return location.assign(address);
  ranking.replaceWith(fresh);
  applyComputedStyles(fresh);
  history.replaceState(null, '', address);
}

function look() {
  clearTimeout(timer);
  const name = search.elements.q.value.trim();
  open(name ? `${search.action}?${new URLSearchParams({ q: name })}` : search.action);
}

search.addEventListener('input', () => {
  clearTimeout(timer);
  timer = setTimeout(look, PATIENCE);
});
search.addEventListener('submit', (event) => {
  event.preventDefault();
  look();
});
document.addEventListener('click', (event) => {
  const link = event.target.closest('#ranking :is(.level-pages, .empty-state) a');
  if (!link || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  if (!new URL(link.href).searchParams.has('q')) search.elements.q.value = '';
  open(link.href);
});
