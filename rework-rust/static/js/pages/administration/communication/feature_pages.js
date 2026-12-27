// `/admin/feature-pages` (`components/admin/feature_page_editor.html`): how long
// the texts are and what keeps the page from being published, as it is written.
import { onPage } from 'kotbo/page';

const PANEL = 'feature-panel';
onPage('#feature-panel', (_, signal) => {
  let language = 'fr';

  const formNow = () => document.getElementById('feature-form');

  /** What is missing in `panel`, by the names `data-lacks` gives. */
  function lacksIn(panel) {
    const { language: id } = panel.dataset;
    const isEmpty = (field) => !field.value.trim();
    const rows = (part, ...names) => [...panel.querySelectorAll(`[data-part="${part}"]`)].map((row) => names.map((name) => isEmpty(row.querySelector(`[name="${name}"]`))));
    const lacks = ['name', 'title', 'description', 'h1', 'lead'].filter((name) => isEmpty(panel.querySelector(`[name="content.${id}.${name}"]`)));
    const sections = rows('sections', 'h2', 'body');
    if (!sections.some((row) => !row.includes(true))) lacks.push('section');
    if (sections.some((row) => row.includes(true))) lacks.push('sections');
    if (rows('faq', 'q', 'a').some((row) => row.includes(true))) lacks.push('faq');
    return lacks.map((name) => [id, name]);
  }

  function draw() {
    const form = formNow();
    if (!form) return;
    for (const count of form.querySelectorAll('[data-counts-of]')) {
      const { length } = count.closest('label').querySelector('.input').value;
      count.textContent = `${length}/${count.dataset.countsOf}`;
      count.classList.toggle('is-bad', length > Number(count.dataset.countsOf));
    }
    const said = JSON.parse(form.dataset.lacks);
    const lacks = [...form.querySelectorAll('[data-language]')].flatMap(lacksIn);
    const list = form.querySelector('[data-lacking]');
    list.hidden = !lacks.length;
    list.querySelector('ul').replaceChildren(...lacks.map(([id, name]) => Object.assign(document.createElement('li'), { textContent: said[id][name] })));
    const publish = form.querySelector('[data-publishes]');
    publish.disabled = lacks.length > 0;
    publish.title = publish.disabled ? publish.dataset.why : '';
  }

  document.addEventListener('input', ({ target }) => {
    if (target.closest('#feature-form')) draw();
  }, { signal });
  document.addEventListener('click', ({ target }) => {
    const tab = target.closest('#feature-form [role="tab"]');
    if (tab) language = tab.id.replace('tab-', '');
  }, { signal });
  document.addEventListener('kotbo:write', ({ target, detail }) => {
    if (!target.matches('#feature-form [data-sends-form]')) return;
    for (const body of detail.bodies) body.modules = body.modules.split(',').map((name) => name.trim()).filter(Boolean);
  }, { capture: true, signal });
  // A page just made is the one opened from now on.
  document.addEventListener('kotbo:written', ({ target, detail }) => {
    const id = target.closest?.('#feature-form') && detail.answer?.page?.id;
    if (!id) return;
    const address = new URL(location.href);
    address.searchParams.set('open', id);
    history.replaceState(null, '', address);
  }, { capture: true, signal });
  document.addEventListener('kotbo:replaced', ({ target }) => {
    if (target.id !== PANEL) return;
    draw();
    // The language written stays shown after it is saved.
    if (!formNow()) language = 'fr';
    else if (language !== 'fr') document.getElementById(`tab-${language}`).click();
  }, { signal });
  draw();
});
