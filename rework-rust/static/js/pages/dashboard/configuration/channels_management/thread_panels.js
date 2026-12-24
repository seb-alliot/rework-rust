// The form of a panel: one of its buttons is shown at a time, and the message as it will
// be on Discord. What refuses it is what the bot checks (`packages/shared/src/threadPanel`).
import { bodyOf } from 'kotbo/actions';
import { markdownOf } from 'kotbo/markdown';
import { notices } from 'kotbo/notices';

// Its fields are around the forms of its buttons, in `part`. A button is a row: its own
// form is empty too, with its fields around the forms of its questions.
function ready(form) {
  const part = document.querySelector('[data-part-of="thread-panel"]');
  const find = (wanted) => part.querySelector(wanted);
  const refusals = JSON.parse(form.dataset.refusals);
  const isFrench = document.documentElement.lang.startsWith('fr');

  const rowsOf = (within) => [...(within?.children ?? [])].filter((child) => child.matches('[data-row]'));
  // Drawn again when a button is moved or removed.
  const buttonRows = () => rowsOf(find('[data-panel-buttons]'));
  const formOf = (row) => document.getElementById(row.dataset.partOf);
  const field = (row, name) => [...row.querySelectorAll(`[name="${name}"]`)].find((one) => one.closest('[data-row]') === row);

  let shown = buttonRows()[Number(/^#button-(\d+)$/.exec(location.hash)?.[1] ?? 1) - 1] ?? buttonRows()[0];

  /** Opens the settings of the button of `row`. The address keeps it: saving draws the form again. */
  function show(row) {
    shown = row;
    if (!row) return;
    const rows = buttonRows();
    for (const one of rows) one.hidden = one !== row;
    history.replaceState(history.state, '', `${location.pathname}${location.search}${rows.indexOf(row) ? `#button-${rows.indexOf(row) + 1}` : ''}`);
  }

  const MOST_IN_A_ROW = 5;

  function drawChips(buttons) {
    const chips = find('[data-chips]');
    const rows = buttonRows();
    chips?.replaceChildren(...buttons.map(({ label, emoji }, at) => {
      const chip = Object.assign(document.createElement('button'), { type: 'button', className: 'button-chip', textContent: `${emoji ? `${emoji} ` : ''}${label || chips.dataset.unnamed}` });
      chip.setAttribute('aria-pressed', String(rows[at] === shown));
      return chip;
    }));
  }

  function drawPreview({ title, description, color, imageUrl, buttons }) {
    const embed = find('[data-preview]');
    embed.style.setProperty('--embed-color', color);
    embed.querySelector('h3').replaceChildren(markdownOf(title));
    embed.querySelector('div').replaceChildren(markdownOf(description));
    const image = embed.querySelector('img');
    image.hidden = !imageUrl?.startsWith('https://');
    if (image.hidden) image.removeAttribute('src');
    else if (image.getAttribute('src') !== imageUrl) image.src = imageUrl;
    const rows = [];
    buttons.forEach(({ label, emoji, style }, at) => {
      if (at % MOST_IN_A_ROW === 0) rows.push(Object.assign(document.createElement('div'), { className: 'discord-button-message-preview__row' }));
      const button = Object.assign(document.createElement('span'), { className: `discord-button-message-preview__button discord-button-message-preview__button--${style}` });
      if (emoji) button.append(...markdownOf(emoji).firstChild.childNodes, ' ');
      button.append(label);
      rows.at(-1).append(button);
    });
    find('[data-preview-buttons]').replaceChildren(...rows);
  }

  const allowedQuestions = ({ target, forumChoiceTagIds }, most) => most - (target === 'forum' && forumChoiceTagIds.length ? 1 : 0);

  /** The code of the first thing the bot would refuse. Each button checks its own. */
  function refusalOf({ name, title, imageUrl }) {
    if (!name.trim()) return 'name_required';
    if (!title.trim()) return 'title_required';
    if (imageUrl && (!/^https:\/\/\S+$/i.test(imageUrl.trim()) || imageUrl.trim().length > 500)) return 'image_url_invalid';
    return '';
  }

  function threadName({ nameTemplate }) {
    const { exampleTitle, exampleUser, exampleUsername, count } = form.dataset;
    const values = { title: exampleTitle, user: exampleUser, username: exampleUsername, count, date: new Date().toLocaleDateString(isFrench ? 'fr-FR' : 'en-US', { timeZone: 'UTC' }) };
    const name = Object.entries(values).reduce((text, [mark, value]) => text.replaceAll(`{${mark}}`, value), nameTemplate);
    return (name.trim() || exampleTitle).replace(/\s+/g, ' ').trim().slice(0, 100);
  }

  function drawTags(row, isPicked) {
    const count = field(row, 'resolvedTagId').options.length - 1;
    const state = !isPicked ? 'unpicked' : count ? 'some' : 'empty';
    for (const part of row.querySelectorAll('[data-tags]')) part.hidden = part.dataset.tags !== state;
  }

  /** Offers the tags of the forum that was picked: those of another one mean nothing in it. */
  function changeTags(row, forum) {
    const tags = [...document.querySelectorAll('[data-tags-of]')].find(({ dataset }) => dataset.tagsOf === forum)?.content.children ?? [];
    for (const name of ['forumTagIds', 'forumChoiceTagIds', 'resolvedTagId']) {
      const select = field(row, name);
      const picked = new Set([...select.selectedOptions].map(({ value }) => value));
      select.replaceChildren(...[...select.options].filter(({ value }) => !value), ...[...tags].map((tag) => tag.cloneNode(true)));
      for (const option of select.options) option.selected = picked.has(option.value);
      // Its search reads its options again.
      select.dispatchEvent(new Event('change', { bubbles: true }));
    }
  }

  let refusal = '';

  function update() {
    const settings = bodyOf(form);
    const buttons = buttonRows().map((row) => bodyOf(formOf(row)));
    const code = refusalOf(settings);
    refusal = refusals[code] ?? code;
    const said = find('[data-refusal]');
    said.hidden = !refusal;
    said.querySelector('.callout__text').textContent = refusal;
    const name = find('[data-panel-name]');
    name.textContent = settings.name || name.dataset.none;
    drawChips(buttons);
    drawPreview({ ...settings, buttons });
    buttonRows().forEach((row, at) => {
      const button = buttons[at];
      row.querySelector('[data-thread-name]').textContent = threadName(button);
      drawTags(row, Boolean(button.targetChannelId));
      const questions = row.querySelector('[data-questions]');
      const left = Math.max(0, allowedQuestions(button, Number(questions.dataset.allowed)) - rowsOf(questions).length);
      const add = questions.querySelector('[data-left]');
      add.textContent = add.dataset.left.replace('{left}', left);
      add.closest('button').disabled = !left;
    });
  }

  part.addEventListener('click', ({ target }) => {
    const chip = target.closest('[data-chips] button');
    if (!chip) return;
    const at = [...chip.parentElement.children].indexOf(chip);
    show(buttonRows()[at]);
    update();
    find('[data-chips]').children[at].focus();
  });
  // One that was added or saved, or all of them once one is moved or removed.
  part.addEventListener('kotbo:added', ({ target }) => {
    const rows = buttonRows();
    if (rows.includes(target)) show(target);
    else if (!rows.includes(shown)) show(rows[Math.min(place, rows.length - 1)]);
    update();
  });
  // `kept_rows.js` couldn't keep it: why is written in it.
  part.addEventListener('kotbo:refused', ({ target }) => {
    show(buttonRows().find((row) => row.contains(target)));
    update();
  });
  // Its place, for when the list is drawn again.
  let place = 0;
  part.addEventListener('click', ({ target }) => {
    const at = buttonRows().indexOf(shown);
    const moves = target.closest('[data-panel-buttons] > [data-row] > .line [data-moves]')?.dataset.moves;
    place = Math.max(0, at + (moves === 'up' ? -1 : Number(moves === 'down')));
  }, true);
  part.addEventListener('input', update);
  part.addEventListener('change', ({ target }) => {
    if (target.name === 'targetChannelId' && target.closest('[data-is="forum"]')) changeTags(target.closest('[data-row]'), target.value);
    update();
  });
  // Before htmx sends the form.
  form.addEventListener('submit', (event) => {
    update();
    if (!refusal || !form.elements.channelId.value) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    notices.error(refusal);
  }, true);

  show(shown);
  update();
}

// Drawn again after each change, or once its tab is opened.
const started = new WeakSet();
function start() {
  const form = document.querySelector('#thread-panel');
  if (!form || started.has(form)) return;
  started.add(form);
  ready(form);
}
start();
document.addEventListener('kotbo:added', start);
