// The resources the cell sends to who needs help, saved all at once, and the
// message it leaves in a channel for members to write to it. The server gives the
// lines added, and the list as it was kept.
import { onPage } from 'kotbo/page';

const linesOf = (help) => [...help.querySelectorAll('[data-line]')];

/** `fr` as the member's language names it. */
function nameLanguages(root) {
  let names;
  try {
    names = new Intl.DisplayNames([document.documentElement.lang || 'fr'], { type: 'language' });
  } catch { return; }
  for (const language of root.querySelectorAll('option[data-language]')) language.textContent = names.of(language.value) ?? language.value;
}

function count(help) {
  const counted = linesOf(help).length;
  help.querySelector('[data-when-none]').hidden = counted > 0;
  document.getElementById('wb-resources-lines').hidden = counted === 0;
  for (const adds of help.querySelectorAll('[data-adds]')) adds.disabled = counted >= Number(help.dataset.most);
}

/** The tab says how many resources the cell keeps. */
function countOnTab(counted) {
  const tab = document.getElementById('tab-resources');
  if (!tab) return;
  let badge = tab.querySelector('.tabs__count');
  if (!counted) return void badge?.remove();
  badge ??= tab.appendChild(Object.assign(document.createElement('span'), { className: 'tabs__count' }));
  badge.textContent = counted;
}

const helpAround = (target) => target.closest?.('#wb-resources');

onPage('#wb-resources', (shownFirst, signal) => {
  document.addEventListener('kotbo:added', ({ target }) => {
    const help = helpAround(target);
    if (!help) return;
    nameLanguages(target);
    count(help);
    if (target === help) countOnTab(linesOf(help).length);
    else target.querySelector('[data-names-line]')?.focus();
  }, { signal });
  document.addEventListener('click', ({ target }) => {
    const help = helpAround(target);
    if (!help || !target.closest('[data-does="line-remove"]')) return;
    target.closest('[data-line]').remove();
    count(help);
  }, { signal });
  document.addEventListener('input', ({ target }) => {
    const help = helpAround(target);
    if (help && target.matches('[data-names-line]')) target.closest('[data-line]').querySelector('[data-does="line-remove"]').setAttribute('aria-label', help.dataset.removes.replace('{name}', target.value));
  }, { signal });
  nameLanguages(shownFirst);
  count(shownFirst);

  // The message left in a channel.
  const panel = document.getElementById('wb-panel');
  const posts = panel?.querySelector('[type="submit"]');
  if (posts) {
    const channel = panel.querySelector('[name="channelId"]');
    const template = panel.querySelector('[name="template"]');
    const own = panel.querySelector('[name="text"]');
    const texts = [...panel.querySelectorAll('[data-panel-text]')];
    const OWN = 'custom';
    let picked = texts[0]?.dataset.panelText ?? '';

    const ready = () => {
      posts.disabled = !channel.value || (picked === OWN && !own.value.trim());
    };

    panel.addEventListener('click', ({ target }) => {
      const text = target.closest('[data-panel-text]');
      if (!text) return;
      const id = text.dataset.panelText;
      // The cell's own text starts from the one it was looking at.
      if (id === OWN && picked !== OWN) own.value = texts.find((written) => written.dataset.panelText === picked)?.dataset.text ?? '';
      picked = id;
      for (const written of texts) written.setAttribute('aria-pressed', String(written === text));
      for (const part of panel.querySelectorAll('[data-when]')) part.hidden = (part.dataset.when === 'own') !== (id === OWN);
      if (id !== OWN) panel.querySelector('[data-panel-shown]').textContent = text.dataset.shown;
      // One or the other is sent.
      template.value = id === OWN ? '' : id;
      own.disabled = id !== OWN;
      ready();
    });
    channel.addEventListener('change', ready);
    own?.addEventListener('input', ready);
  }
});
