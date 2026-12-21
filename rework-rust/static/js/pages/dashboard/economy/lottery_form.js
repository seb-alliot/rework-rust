// The form of a lottery: the quick dates of its draw, what the bot would refuse,
// and its announcement on Discord, following the form as it is written.
const preview = document.querySelector('[data-lottery-preview]');
const form = preview.closest('form');
const embed = preview.querySelector('.discord-embed-preview');
const part = (name) => preview.querySelector(`[data-part="${name}"]`);
const { usualTitle, usualColor, usualMine } = preview.dataset;
const rules = JSON.parse(form.dataset.rules);
const MINUTE = 60 * 1000;
const DAY = 24 * 60 * MINUTE;
const BUTTON = 'discord-button-message-preview__button';

// A `<select>` reads as the picked name, without the mark of a role the bot
// can't give.
const written = (field) => (field.localName === 'select' ? field.selectedOptions[0].text.replace(/^⚠ /, '') : field.type === 'number' && field.value ? Number(field.value).toLocaleString(document.documentElement.lang) : field.value);
const fieldOf = (row, name) => row.querySelector(`[name="${name}"]`);
const lineOf = (row) => row.dataset.reads.replace(/\{(\w+)\}/g, (whole, name) => {
  const field = fieldOf(row, name);
  return field ? written(field) : whole;
});
const linesOf = (list) => [...form.querySelectorAll(`[${list}] [data-reads]`)].map(lineOf);

function drawButton(button, look, usual, usualStyle) {
  const read = (name) => look.querySelector(`[name$=".${name}"]`).value.trim();
  // A server's emoji is written `<:name:id>`: only its name fits here.
  const emoji = read('emoji').replace(/^<a?:(\w+):\d+>$/, ':$1:');
  button.className = `${BUTTON} ${BUTTON}--${read('style') || usualStyle}`;
  button.textContent = `${emoji} ${read('label') || usual}`.trim();
  return button;
}

function drawImage(address) {
  const image = part('image');
  const isShown = address.startsWith('https://');
  if (isShown && image.src !== address) image.src = address;
  image.hidden = !isShown;
}

/** What the bot refuses of the date, unless an open lottery keeps its own. */
function whatIsWrongWith(date) {
  const minutes = (new Date(date.value) - Date.now()) / MINUTE;
  if (('ifChanged' in date.dataset && date.value === date.defaultValue) || Number.isNaN(minutes)) return '';
  return minutes < rules.shortest ? rules.too_soon : minutes > rules.longest ? rules.too_far : '';
}

/** Two offers that sell the same, whatever their buttons, or two free ones. */
function checkOffers() {
  const known = new Set();
  for (const kind of form.querySelectorAll('[data-offers] select[name="kind"]')) {
    const terms = [...kind.closest('[data-row]').querySelectorAll('[name]:not([name^="button."])')].map(({ value }) => value.trim());
    const sold = kind.value === 'FREE' ? 'FREE' : terms.join('\n');
    const isTwice = terms.every(Boolean) && known.has(sold);
    kind.setCustomValidity(isTwice ? (kind.value === 'FREE' ? rules.two_free : rules.twice) : '');
    known.add(sold);
  }
}

function check() {
  const { endsAt, requiredRoleIds } = form.elements;
  endsAt.setCustomValidity(whatIsWrongWith(endsAt));
  requiredRoleIds.setCustomValidity(requiredRoleIds.selectedOptions.length > rules.most_roles ? rules.too_many_roles : '');
  checkOffers();
}

function draw() {
  check();
  const value = (name) => form.elements[name].value.trim();
  part('title').textContent = value('title') || usualTitle;
  part('description').textContent = value('description');
  part('prizes').textContent = linesOf('data-prizes').map((line, at) => `${at + 1}. ${line}`).join('\n');
  part('offers').textContent = linesOf('data-offers').join('\n');
  const date = new Date(value('endsAt'));
  part('date').textContent = Number.isNaN(date.getTime()) ? '' : date.toLocaleString(document.documentElement.lang, { dateStyle: 'full', timeStyle: 'short' });
  for (const field of embed.querySelectorAll('dl > div')) field.hidden = !field.querySelector('dd').textContent;
  embed.style.setProperty('--embed-color', value('appearance.embedColor') || usualColor);
  drawImage(value('appearance.imageUrl'));
  const offers = [...form.querySelectorAll('[data-offers] [data-reads]')];
  part('offer-buttons').replaceChildren(...offers.map((row) => drawButton(document.createElement('span'), row, lineOf(row), row.dataset.usualStyle)));
  drawButton(part('mine-button'), form.querySelector('[data-mine-button]'), usualMine, 'secondary');
}

part('image').addEventListener('error', ({ target }) => { target.hidden = true; });
form.addEventListener('click', ({ target }) => {
  const days = target.closest('[data-ends-in-days]')?.dataset.endsInDays;
  if (!days) return;
  const date = new Date(Date.now() + days * DAY);
  // The field holds the browser's own time, with no zone.
  form.elements.endsAt.value = new Date(date - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
  form.elements.endsAt.dispatchEvent(new Event('input', { bubbles: true }));
});
form.addEventListener('input', draw);
form.addEventListener('change', draw);
draw();
