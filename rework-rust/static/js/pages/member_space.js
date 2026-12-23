// The member's own space: `pages/member_space.html`. Every list is read apart:
// one the bot doesn't give leaves the others usable.
import { filled, made } from 'kotbo/public-look';
import { send } from 'kotbo/send';

const MOST_PAGES = 12;
const GUILD_KEY = 'kotbo_guild_id';

const page = document.querySelector('.me');
const said = JSON.parse(page.dataset.said);
const siteReasons = JSON.parse(page.dataset.siteReasons);
const openGuilds = JSON.parse(page.dataset.openGuilds);
const language = document.documentElement.lang;
const one = (name, within = document) => within.querySelector(`[data-${name}]`);
const copyOf = (name) => document.querySelector(`template[data-${name}]`).content.cloneNode(true).firstElementChild;

// What the scripts shared with the dashboard read there.
document.body.dataset.saveFailed = said.save_failed;
if (page.dataset.guild) document.body.dataset.guild = page.dataset.guild;

// The bar names the server opened last, which only the browser knows.
if (page.dataset.guild) {
  const kept = localStorage.getItem(GUILD_KEY);
  const isAsked = new URLSearchParams(location.search).has('guild');
  if (!isAsked && kept !== page.dataset.guild && openGuilds.includes(kept)) location.replace(`/me?guild=${kept}`);
}

let fading;
function say(text, isError = false) {
  const line = one('notice');
  clearTimeout(fading);
  line.textContent = text;
  line.dataset.tone = isError ? 'error' : 'success';
  line.setAttribute('role', isError ? 'alert' : 'status');
  line.hidden = false;
  fading = setTimeout(() => { line.hidden = true; }, isError ? 7000 : 4000);
}

async function read(address) {
  const response = await fetch(address, { headers: { Accept: 'application/json' } });
  if (!response.ok) throw new Error(`${address}: ${response.status}`);
  return response.json();
}

// --- The public profile ------------------------------------------------------

const profile = one('profile');
const { bio, isPublic } = profile.elements;
let hasNoProfile = false;

/** What is saved is what the fields go back to. */
function fillProfile(savedBio, isShown) {
  bio.value = bio.defaultValue = savedBio ?? '';
  isPublic.checked = isPublic.defaultChecked = isShown;
  showProfile();
}

function showProfile() {
  one('bio-length').textContent = bio.value.length;
  const isEdited = bio.value.trim() !== bio.defaultValue.trim() || isPublic.checked !== isPublic.defaultChecked;
  one('profile-actions').hidden = !isEdited || hasNoProfile;
  one('no-profile').hidden = !hasNoProfile;
}

async function loadProfile() {
  try {
    const answer = await read(`/api/public/profile/${page.dataset.user}`);
    fillProfile(answer.bio, answer.isPrivate === false);
  } catch {
    say(said.me_load_error, true);
  }
  one('profile-loading').hidden = true;
  profile.hidden = false;
}

profile.addEventListener('input', showProfile);
// The fields change after the event.
profile.addEventListener('reset', () => setTimeout(showProfile));
profile.addEventListener('submit', async (event) => {
  event.preventDefault();
  const button = profile.querySelector('[type="submit"]');
  if (button.disabled) return;
  button.disabled = true;
  try {
    // Not `send`: a 404 is told apart. Without a message ever written before
    // the bot, there is no profile to write in.
    const response = await fetch(`/api/public/profile/${page.dataset.user}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': document.querySelector('input[name="csrf_token"]')?.value ?? '' },
      body: JSON.stringify({ bio: bio.value.trim() || null, isProfilePrivate: !isPublic.checked }),
    });
    if (response.status === 404) {
      hasNoProfile = true;
      showProfile();
    } else if (response.ok) {
      const answer = await response.json();
      fillProfile(answer.profile?.bio, answer.profile?.isProfilePrivate === false);
      say(said.me_saved);
    } else throw new Error(String(response.status));
  } catch {
    say(said.me_save_error, true);
  } finally {
    button.disabled = false;
  }
});

// --- The birthdays -----------------------------------------------------------

const BIRTHDAYS = '/api/user/me/birthdays';
const monthName = new Intl.DateTimeFormat(language, { month: 'long', timeZone: 'UTC' });
/** 2000 has a February 29. */
const daysIn = (month) => (month ? new Date(Date.UTC(2000, Number(month), 0)).getUTCDate() : 31);
const optionsOf = (select, labels) => select.replaceChildren(
  select.options[0],
  ...labels.map((label, place) => made('option', { value: String(place + 1) }, String(label))),
);

function birthdayRow(entry) {
  const row = copyOf('birthday');
  const { day, month, show } = row.elements;
  const remove = one('birthday-remove', row);
  const save = row.querySelector('[type="submit"]');
  const address = `${BIRTHDAYS}/${entry.guildId}`;
  let saved = entry.birthday;
  let isBusy = false;

  one('server-name', row).textContent = entry.guildName;
  day.setAttribute('aria-label', filled(said.me_bday_day, { server: entry.guildName }));
  month.setAttribute('aria-label', filled(said.me_bday_month, { server: entry.guildName }));
  optionsOf(month, Array.from({ length: 12 }, (_, place) => monthName.format(new Date(Date.UTC(2000, place, 1)))));

  function draw() {
    const picked = day.value;
    const count = daysIn(month.value);
    if (day.options.length !== count + 1) {
      optionsOf(day, Array.from({ length: count }, (_, place) => place + 1));
      // The 31st of a month that has none has to be picked again.
      day.value = Number(picked) <= count ? picked : '';
    }
    const isEdited = day.value !== String(saved?.day ?? '') || month.value !== String(saved?.month ?? '') || show.checked !== (saved?.showInCalendar ?? false);
    one('birthday-actions', row).hidden = !saved && !isEdited;
    remove.hidden = !saved;
    remove.disabled = isBusy;
    save.hidden = !isEdited;
    save.disabled = isBusy || !day.value || !month.value;
  }

  function fill() {
    month.value = String(saved?.month ?? '');
    draw();
    day.value = String(saved?.day ?? '');
    show.checked = saved?.showInCalendar ?? false;
    draw();
  }

  async function write(change) {
    isBusy = true;
    draw();
    await change();
    isBusy = false;
    draw();
  }

  row.addEventListener('input', draw);
  row.addEventListener('submit', (event) => {
    event.preventDefault();
    if (save.disabled) return;
    write(async () => {
      try {
        const answer = await send('PUT', address, { day: Number(day.value), month: Number(month.value), showInCalendar: show.checked });
        saved = answer.birthday;
        say(said.me_saved);
      } catch ({ reason }) {
        say(reason || said.me_save_error, true);
      }
    });
  });
  remove.addEventListener('click', () => write(async () => {
    try {
      await send('DELETE', address);
      saved = null;
      fill();
      say(said.me_bday_removed);
    } catch {
      say(said.me_save_error, true);
    }
  }));
  fill();
  return row;
}

async function loadBirthdays() {
  const { guilds } = await read(BIRTHDAYS);
  if (!guilds.length) return;
  one('birthdays').querySelector('.list-group__rows').replaceChildren(...guilds.map(birthdayRow));
  one('birthdays').hidden = false;
}

// --- The tournaments ---------------------------------------------------------

const mediumDate = new Intl.DateTimeFormat(language, { dateStyle: 'medium' });

function resultOf(entry) {
  const isWaiting = entry.status === 'REGISTRATION';
  const standing = isWaiting ? said.me_trn_registered
    : entry.placement === null ? said.me_trn_in_play : filled(said.me_trn_placement, { place: entry.placement });
  const record = isWaiting ? '' : filled(said.me_trn_record, { wins: entry.wins, losses: entry.losses });
  const date = entry.date ? mediumDate.format(new Date(entry.date)) : '';
  return [standing, record, date].filter(Boolean).join(' · ');
}

async function loadTournaments() {
  const { guilds } = await read('/api/user/me/tournaments');
  one('tournaments').replaceChildren(...guilds.map((guild) => {
    const group = copyOf('tournament-group');
    const title = filled(said.me_trn_title, { server: guild.guildName });
    group.setAttribute('aria-label', title);
    group.querySelector('.list-group__title').textContent = title;
    group.querySelector('.list-group__footer').textContent = filled(said.me_trn_totals, guild.totals);
    group.querySelector('.list-group__rows').append(...guild.tournaments.map((entry) => {
      const row = copyOf('tournament');
      row.href = entry.path;
      one('won', row).hidden = entry.placement !== 1;
      one('played', row).hidden = entry.placement === 1;
      row.querySelector('.list-row__label').textContent = entry.title;
      row.querySelector('.list-row__description').textContent = resultOf(entry);
      return row;
    }));
    return group;
  }));
  one('tournaments').hidden = !guilds.length;
}

// --- The tickets -------------------------------------------------------------

const TICKETS = '/api/user/me/tickets';
const statusOf = (status) => said[`e1_tickets_status_${String(status).toLowerCase()}`] ?? status;
/** The id of the ticket shown under the list, and the one last asked. */
let shownTicket = null;
let askedTicket = null;

function markTicket(id) {
  shownTicket = id;
  one('ticket').hidden = id === null;
  for (const button of one('tickets-list').children) button.setAttribute('aria-expanded', String(button.dataset.id === id));
}

const messageOf = ({ isStaff, authorName, createdAt, content }) => made(
  'div',
  { class: `me-ticket__message${isStaff ? ' me-ticket__message--staff' : ''}` },
  made('div', {}, made('b', {}, authorName), made('span', {}, new Date(createdAt).toLocaleString(language))),
  made('p', {}, content),
);

async function openTicket(id) {
  // A second click on the open one closes it.
  if (shownTicket === id) {
    askedTicket = null;
    markTicket(null);
    return;
  }
  askedTicket = id;
  one('ticket-reply').reset();
  try {
    const { ticket } = await read(`${TICKETS}/${encodeURIComponent(id)}`);
    // Another one was asked meanwhile.
    if (askedTicket !== id) return;
    one('ticket-reason').textContent = ticket.reason;
    one('ticket-messages').replaceChildren(...(ticket.messages ?? []).map(messageOf));
    markTicket(id);
  } catch {
    say(said.common_error, true);
  }
}

async function loadTickets() {
  let tickets = [];
  try {
    tickets = (await read(TICKETS)).tickets ?? [];
  } catch {
    // Shown as none, as before.
  }
  one('tickets-loading').hidden = true;
  one('tickets-empty').hidden = tickets.length > 0;
  one('tickets-list').hidden = !tickets.length;
  one('tickets-list').replaceChildren(...tickets.map((ticket) => made(
    'button',
    { type: 'button', data: { id: ticket.id }, 'aria-expanded': 'false', onclick: () => openTicket(ticket.id) },
    made(
      'span',
      { class: 'me-tickets__what' },
      made('b', {}, ticket.reason),
      made('small', {}, `${ticket.guildName} · ${new Date(ticket.createdAt).toLocaleDateString(language)}`),
    ),
    made('span', { class: 'me-tickets__status' }, statusOf(ticket.status)),
  )));
}

one('ticket-close').addEventListener('click', () => {
  askedTicket = null;
  markTicket(null);
});
one('ticket-reply').addEventListener('submit', async (event) => {
  event.preventDefault();
  const form = event.currentTarget;
  const id = shownTicket;
  const content = form.elements.content.value.trim();
  const button = form.querySelector('button');
  if (!id || !content || button.disabled) return;
  button.disabled = true;
  try {
    const answer = await send('POST', `${TICKETS}/${encodeURIComponent(id)}/reply`, { content });
    if (shownTicket === id) {
      one('ticket-messages').append(messageOf(answer.message));
      form.reset();
    }
    say(said.toast_reply_sent);
  } catch {
    say(said.common_error, true);
  } finally {
    button.disabled = false;
  }
});

// --- The sites the member writes for -----------------------------------------

/** Who has no dashboard there edits from the former address. */
const editorOf = (guildId, pageId) => (openGuilds.includes(guildId)
  ? `/dashboard/${guildId}/site/edit/${encodeURIComponent(pageId)}`
  : `/site/edit/${encodeURIComponent(pageId)}?guild=${guildId}`);

function siteOf({ guildId, guildName, guildIcon, site, kinds, pages }) {
  const block = copyOf('site');
  const icon = block.querySelector('img');
  icon.hidden = !guildIcon;
  if (guildIcon) icon.src = guildIcon;
  const name = block.querySelector('.me-site__name');
  name.href = site.url;
  name.textContent = site.name || guildName;
  for (const button of block.querySelectorAll('[data-writes-for]')) {
    const kind = button.dataset.writesFor;
    button.hidden = !kinds.includes(kind);
    button.addEventListener('click', async () => {
      button.disabled = true;
      try {
        const title = kind === 'WIKI' ? said.ste_untitled_wiki : said.ste_untitled_article;
        const answer = await send('POST', `/api/site-admin/${guildId}/pages`, { kind, title });
        location.assign(editorOf(guildId, answer.page.id));
      } catch ({ reason, code, params }) {
        const known = siteReasons[reason] ?? siteReasons[code];
        say(known ? filled(known, { detail: params?.detail ?? '?' }) : reason || said.ste_err_generic, true);
        button.disabled = false;
      }
    });
  }
  block.querySelector('ul').append(...pages.slice(0, MOST_PAGES).map((entry) => {
    const row = copyOf('site-page');
    row.querySelector('a').href = editorOf(guildId, entry.id);
    row.querySelector(entry.kind === 'WIKI' ? '[data-kind="BLOG"]' : '[data-kind="WIKI"]').remove();
    one('page-title', row).textContent = entry.title;
    row.querySelector('.me-site__status').textContent = !entry.publishedAt ? said.ste_status_draft
      : entry.hasUnpublishedChanges ? said.ste_status_changes : said.ste_status_published;
    return row;
  }));
  return block;
}

async function loadSites() {
  const { sites } = await read('/api/site-editor/mine');
  one('sites-list').replaceChildren(...sites.map(siteOf));
  one('sites').hidden = !sites.length;
}

loadProfile();
loadTickets();
// A section the bot doesn't give stays hidden: the rest is still usable.
for (const load of [loadBirthdays, loadTournaments, loadSites]) load().catch(() => {});
