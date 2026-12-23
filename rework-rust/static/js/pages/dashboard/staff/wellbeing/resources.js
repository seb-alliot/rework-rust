// The resources the cell sends to who needs help, saved all at once, and the
// message it leaves in a channel for members to write to it.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const help = document.getElementById('wb-resources');
const kept = help.querySelector('[data-resources]');
const none = help.querySelector('[data-when-none]');
const blank = help.querySelector('template[data-blank]');
const most = Number(help.dataset.most);
const FIELDS = ['label', 'phone', 'url', 'description', 'locale'];

const resources = () => [...kept.querySelectorAll('[data-resource]')];

/** `fr` as the member's language names it. */
function nameLanguages(root) {
  let names;
  try {
    names = new Intl.DisplayNames([document.documentElement.lang || 'fr'], { type: 'language' });
  } catch { return; }
  for (const language of root.querySelectorAll('option[data-language]')) language.textContent = names.of(language.value) ?? language.value;
}

function nameRemoval(resource) {
  resource.querySelector('[data-does="resource-remove"]').setAttribute('aria-label', help.dataset.removes.replace('{name}', resource.querySelector('[name="label"]').value));
}

function count() {
  const counted = resources().length;
  none.hidden = counted > 0;
  kept.hidden = counted === 0;
  for (const adds of help.querySelectorAll('[data-does="resource-add"]')) adds.disabled = counted >= most;
}

function add(saved) {
  const resource = blank.content.firstElementChild.cloneNode(true);
  if (saved) for (const field of FIELDS) resource.querySelector(`[name="${field}"]`).value = saved[field] ?? '';
  nameLanguages(resource);
  nameRemoval(resource);
  kept.append(resource);
  return resource;
}

/** The tab says how many resources the cell keeps. */
function countOnTab(counted) {
  const tab = document.getElementById('tab-resources');
  if (!tab) return;
  let badge = tab.querySelector('.tabs__count');
  if (!counted) return void badge?.remove();
  if (!badge) {
    badge = document.createElement('span');
    badge.className = 'tabs__count';
    tab.append(badge);
  }
  badge.textContent = counted;
}

async function save(saves) {
  saves.disabled = true;
  try {
    const written = resources().map((resource) => Object.fromEntries(FIELDS.map((field) => [field, resource.querySelector(`[name="${field}"]`).value || (field === 'label' ? '' : null)])));
    const answer = await send('PUT', help.dataset.api, { resources: written });
    // The bot answers what it kept: trimmed, without the nameless ones.
    const savedNow = answer.resources ?? [];
    kept.replaceChildren();
    for (const saved of savedNow) add(saved);
    count();
    countOnTab(savedNow.length);
    notices.success(help.dataset.saved);
  } catch (error) {
    notices.error((typeof error.reason === 'string' && error.reason) || help.dataset.failed);
  } finally {
    saves.disabled = false;
  }
}

help.addEventListener('click', ({ target }) => {
  const does = target.closest('[data-does]')?.dataset.does;
  if (does === 'resource-add' && resources().length < most) {
    add().querySelector('[name="label"]').focus();
    count();
  } else if (does === 'resource-remove') {
    target.closest('[data-resource]').remove();
    count();
  } else if (does === 'resources-save') {
    save(target.closest('[data-does]'));
  }
});
help.addEventListener('input', ({ target }) => {
  if (target.name === 'label') nameRemoval(target.closest('[data-resource]'));
});
nameLanguages(help);
resources().forEach(nameRemoval);
count();

// The message left in a channel.
const panel = document.getElementById('wb-panel');
const posts = panel?.querySelector('[data-does="panel-post"]');
if (posts) {
  const channel = panel.querySelector('[name="channel"]');
  const own = panel.querySelector('[name="text"]');
  const texts = [...panel.querySelectorAll('[data-panel-text]')];
  const OWN = 'custom';
  let picked = texts[0]?.dataset.panelText ?? '';

  const ready = () => {
    posts.disabled = !channel.value || (picked === OWN && !own.value.trim());
  };

  panel.addEventListener('click', async ({ target }) => {
    const text = target.closest('[data-panel-text]');
    if (text) {
      const id = text.dataset.panelText;
      // The cell's own text starts from the one it was looking at.
      if (id === OWN && picked !== OWN) own.value = texts.find((written) => written.dataset.panelText === picked)?.dataset.text ?? '';
      picked = id;
      for (const written of texts) written.setAttribute('aria-pressed', String(written === text));
      for (const part of panel.querySelectorAll('[data-when]')) part.hidden = (part.dataset.when === 'own') !== (id === OWN);
      if (id !== OWN) panel.querySelector('[data-panel-shown]').textContent = text.dataset.shown;
      ready();
      return;
    }
    if (!target.closest('[data-does="panel-post"]') || posts.disabled) return;
    posts.disabled = true;
    try {
      await send('POST', panel.dataset.api, picked === OWN ? { channelId: channel.value, text: own.value } : { channelId: channel.value, template: picked || undefined });
      notices.success(panel.dataset.posted);
    } catch (error) {
      notices.error((typeof error.reason === 'string' && error.reason) || panel.dataset.failed);
    } finally {
      ready();
    }
  });
  channel.addEventListener('change', ready);
  own?.addEventListener('input', ready);
}
