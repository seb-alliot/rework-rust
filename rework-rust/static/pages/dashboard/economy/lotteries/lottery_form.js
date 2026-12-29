// The window that writes a lottery: the quick dates of its draw, what the bot would
// refuse, its look on the side, and its announcement on Discord, following the form as it
// is written. Its parts are read again each time it opens.
import { instantIn, writtenIn } from 'kotbo/zoned-time';

let preview;
let form;
let rules;
const part = (name) => preview.querySelector(`[data-part="${name}"]`);
const MINUTE = 60 * 1000;
const DAY = 24 * 60 * MINUTE;
const BUTTON = 'discord-button-message-preview__button';
const LONGEST_BUTTON = 80;

// What the bot reads of an offer or of a prize of each kind, in its order, and the rule
// each field breaks.
const FIELDS = { COINS: ['tickets', 'coins'], ITEM: ['tickets', 'itemId', 'quantity'], FREE: ['tickets'], CUSTOM: ['tickets', 'label'], ROLE: ['roleId'] };
const OFFER_RULES = { tickets: 'offer_tickets', coins: 'offer_coins', itemId: 'offer_item', quantity: 'quantity', label: 'offer_label' };
const PRIZE_RULES = { coins: 'prize_coins', itemId: 'prize_item', quantity: 'quantity', label: 'prize_label', roleId: 'prize_role' };

const lang = document.documentElement.lang;
const written = (field) => (field.localName === 'select' ? field.selectedOptions[0].text : field.type === 'number' && field.value ? Number(field.value).toLocaleString(lang) : field.value.trim());
const fieldOf = (row, name) => row.querySelector(`[name$="_${name}"]`);
const lineOf = (row) => row.dataset.reads.replace(/\{(\w+)\}/g, (whole, name) => {
  const field = fieldOf(row, name);
  return field ? written(field) : whole;
});
const rowsOf = (list) => [...form.querySelectorAll(`[${list}] [data-row]`)];
const isLocked = () => Boolean(form.elements.shownEnd);

function show(place, text) {
  if (place.textContent !== text) place.textContent = text;
  place.hidden = !text;
}

/** Writes `text` under a field, in place of its hint. */
function sayUnder(field, text) {
  const place = field.closest('.field');
  let said = place.querySelector(':scope > [data-refusal]');
  if (!text) return said?.remove();
  if (!said) {
    said = Object.assign(document.createElement('p'), { className: 'field__error', role: 'alert' });
    said.dataset.refusal = '';
    place.append(said);
  }
  if (said.textContent !== text) said.textContent = text;
}

/** What the bot refuses of the date, unless an open lottery keeps its own. */
function refusalOfDate({ value }) {
  if (form.elements.shownEnd?.value === value) return '';
  if (!value) return rules.bad_date;
  const minutes = (instantIn(preview.dataset.zone, value) - Date.now()) / MINUTE;
  return minutes < rules.shortest ? rules.too_soon : minutes > rules.longest ? rules.too_far : '';
}

/** The first thing wrong in a line of the offers or of the prizes. */
function refusalOfRow(row, names) {
  const wrong = FIELDS[row.dataset.kind].find((name) => {
    const field = names[name] && fieldOf(row, name);
    return field && (!field.value.trim() || !field.validity.valid);
  });
  return wrong ? rules[names[wrong]] : '';
}

function refusalOfOffers(rows) {
  if (isLocked()) return '';
  for (const row of rows) {
    const refusal = refusalOfRow(row, OFFER_RULES);
    if (refusal) return refusal;
  }
  // Two that sell the same, whatever their buttons.
  const sold = rows.map((row) => [row.dataset.kind, ...FIELDS[row.dataset.kind].map((name) => fieldOf(row, name).value.trim())].join('\n'));
  if (new Set(sold).size < sold.length) return rules.twice;
  return rows.filter((row) => row.dataset.kind === 'FREE').length > 1 ? rules.two_free : '';
}

const refusalOfPrizes = (rows) => (isLocked() ? '' : rows.map((row) => refusalOfRow(row, PRIZE_RULES)).find(Boolean) ?? '');

/** Says what is wrong; whether nothing is. */
function check(offers, prizes) {
  const { title, endsAt, maxTickets, maxTicketsPerMember, requiredRoleIds } = form.elements;
  const image = form.elements['appearance.imageUrl'];
  const refused = (field, rule) => (!field.disabled && !field.validity.valid ? rule : '');
  const ofFields = [
    [title, refused(title, rules.title)],
    [endsAt, refusalOfDate(endsAt)],
    [maxTickets, refused(maxTickets, rules.in_total)],
    [maxTicketsPerMember, refused(maxTicketsPerMember, rules.per_member)],
    [requiredRoleIds, requiredRoleIds.selectedOptions.length > rules.most_roles ? rules.too_many_roles : ''],
    [image, refused(image, rules.image_url)],
  ];
  // Nothing is said of a title that isn't written yet.
  for (const [field, refusal] of ofFields) sayUnder(field, field === title && !title.value ? '' : refusal);
  for (const role of form.querySelectorAll('[data-prizes] select[name$="_roleId"]')) sayUnder(role, rules.refused_roles[role.value] ?? '');
  for (const place of form.querySelectorAll('[data-offers-refusal]')) show(place, offers);
  show(form.querySelector('[data-prizes-refusal]'), prizes);
  // The side is closed: what is wrong there is said here.
  show(form.querySelector('[data-look-refusal]'), side().hidden ? ofFields.at(-1)[1] : '');
  return !offers && !prizes && ofFields.every(([, refusal]) => !refusal);
}

const side = () => form.querySelector('.lottery-window__side');
const read = (look, name) => (look.querySelector(`[name$=".${name}"]:checked`) ?? look.querySelector(`[name$=".${name}"]`)).value.trim();
const isOwn = (look) => ['label', 'emoji', 'style'].some((name) => read(look, name));

function openSide(isOpen) {
  side().hidden = !isOpen;
  form.querySelector('.lottery-window__tab').setAttribute('aria-expanded', String(isOpen));
}

/** Puts the look of the button of each offer on the side, in their order. */
function placeLooks(rows) {
  const looks = form.querySelector('[data-offer-looks]');
  const kept = rows.map((row, at) => {
    const place = row.querySelector('[name="offers"]').value;
    const fresh = row.querySelector('[data-look]');
    // Drawn again with another kind, the offer keeps the look it had.
    const known = looks.querySelector(`:scope > [data-look="${place}"]`);
    if (known) fresh?.remove();
    const look = known ?? fresh;
    const usual = isLocked() || !refusalOfRow(row, OFFER_RULES) ? lineOf(row) : rules.unnamed_button;
    look.querySelector('[data-look-place]').textContent = at + 1;
    look.querySelector('[data-look-of]').textContent = usual;
    look.querySelector('[name$=".label"]').placeholder = usual;
    return look;
  });
  // Moved only when they changed: a field being written in would lose the focus.
  if (kept.length !== looks.children.length || kept.some((look, at) => look !== looks.children[at])) looks.replaceChildren(...kept);
  return kept;
}

const buttonOf = (textContent, style) => Object.assign(document.createElement('span'), { className: `${BUTTON} ${BUTTON}--${style}`, textContent });

function dressedButton(look, usual, usualStyle) {
  // A server's emoji is written `<:name:id>`: only its name fits here.
  const emoji = read(look, 'emoji').replace(/^<a?:(\w+):\d+>$/, ':$1:');
  return buttonOf(`${emoji} ${(read(look, 'label') || usual).slice(0, LONGEST_BUTTON)}`.trim(), read(look, 'style') || usualStyle);
}

/** Two buttons at the most, as the bot does: what doesn't fit goes in the menu or in its answer. */
function drawButtons(offers, looks) {
  const { usualMine, pick: usualPick } = preview.dataset;
  const ofOffers = looks.map((look, at) => dressedButton(look, look.querySelector('[data-look-of]').textContent, offers[at].dataset.usualStyle));
  const mine = dressedButton(form.querySelector('[data-mine-button]'), usualMine, 'secondary');
  const areTooMany = offers.length > 2;
  const shown = areTooMany ? [buttonOf(usualPick, 'primary'), mine] : [...ofOffers, offers.length === 2 ? buttonOf('...', 'secondary') : mine];
  part('buttons').replaceChildren(...shown);
  part('picked').hidden = !areTooMany;
  part('offers-to-pick').replaceChildren(...(areTooMany ? ofOffers : []));
}

function drawImage(address) {
  const image = part('image');
  const isShown = address.startsWith('https://');
  if (isShown && image.src !== address) image.src = address;
  image.hidden = !isShown;
}

function draw() {
  const offers = rowsOf('data-offers');
  const prizes = rowsOf('data-prizes');
  const looks = placeLooks(offers);
  const refusals = [refusalOfOffers(offers), refusalOfPrizes(prizes)];
  form.querySelector('[type="submit"]').disabled = !check(...refusals);
  form.querySelector('[data-side-mark]').hidden = !side().hidden || !(form.elements['appearance.embedColor'].value || form.elements['appearance.imageUrl'].value.trim() || [form.querySelector('[data-mine-button]'), ...looks].some(isOwn));
  for (const [list, rule] of [['data-offers', rules.too_many_offers], ['data-prizes', rules.too_many_prizes]]) {
    const adds = form.querySelector(`[${list}] [data-adds]`);
    if (adds) adds.title = adds.disabled ? rule : '';
  }
  const kinds = [...offers, ...prizes].map((row) => row.dataset.kind);
  const advice = form.querySelector('[data-advice]');
  if (advice) advice.hidden = !advice.dataset.advice.split(' ').some((kind) => kinds.includes(kind));

  const { usualTitle, usualColor, zone } = preview.dataset;
  const value = (name) => form.elements[name].value.trim();
  part('title').textContent = value('title') || usualTitle;
  part('description').textContent = value('description');
  part('prizes').textContent = refusals[1] ? '' : prizes.map((row, at) => `${at + 1}. ${lineOf(row)}`).join('\n');
  part('offers').textContent = refusals[0] ? '' : offers.map(lineOf).join('\n');
  const date = value('endsAt') && instantIn(zone, value('endsAt'));
  part('date').textContent = date ? date.toLocaleString(lang, { dateStyle: 'full', timeStyle: 'short', timeZone: zone }) : '';
  const embed = preview.querySelector('.discord-embed-preview');
  for (const field of embed.querySelectorAll('dl > div')) field.hidden = !field.querySelector('dd').textContent;
  embed.style.setProperty('--embed-color', value('appearance.embedColor') || usualColor);
  drawImage(value('appearance.imageUrl'));
  drawButtons(offers, looks);
}

function pick({ target }) {
  if (target.closest('[data-side]')) {
    openSide(side().hidden);
    draw();
    return;
  }
  // The emoji picked takes the place of the one written, which `emojis.js` would keep.
  target.closest('.emoji-field__button')?.parentElement.querySelector('input').select();
  const days = target.closest('[data-ends-in-days]')?.dataset.endsInDays;
  if (!days) return;
  form.elements.endsAt.value = writtenIn(preview.dataset.zone, new Date(Date.now() + days * DAY));
  form.elements.endsAt.dispatchEvent(new Event('input', { bubbles: true }));
}

function dress() {
  const shown = document.querySelector('[data-lottery-preview]');
  if (!shown) return;
  if (shown !== preview) {
    preview = shown;
    form = preview.closest('form');
    rules = JSON.parse(preview.dataset.rules);
    part('image').addEventListener('error', ({ target }) => { target.hidden = true; });
    form.addEventListener('click', pick);
    form.addEventListener('input', draw);
    form.addEventListener('change', draw);
    // Escape closes the side first.
    form.closest('dialog').addEventListener('cancel', (event) => {
      if (event.target !== event.currentTarget || side().hidden) return;
      event.preventDefault();
      openSide(false);
      draw();
    });
  }
  // A line of its lists was added, or changed of kind.
  draw();
}
dress();
document.addEventListener('kotbo:added', dress);
