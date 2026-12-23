// `/{guild_id}/leveling/classement` (`pages/public_server/leveling.html`): reads
// the ranking, which the bot only gives to a page open in a browser.
import { filled, made, openShell } from 'kotbo/public-look';

const root = document.querySelector('[data-leveling]');
const said = JSON.parse(root.dataset.said);
const { serverId } = root.dataset;
const lang = document.documentElement.lang;
const page = `/${serverId}/leveling/classement`;
const COPIED_FOR = 2000;
const HIGHEST_LEVEL = 1000;
const COLORS = ['#7c3aed', '#2563eb', '#0891b2', '#059669', '#ca8a04', '#ea580c', '#dc2626', '#db2777', '#4f46e5', '#475569'];

const part = (name, within = root) => within.querySelector(`[data-${name}]`);
const field = root.querySelector('#leaderboard-search');
const plain = (text) => (text ?? '').toLowerCase().normalize('NFD').replace(/\p{Diacritic}/gu, '');

// ── The curve of the server, as `packages/shared/src/leveling/curve.ts` ──
function curveOf(raw) {
  const within = (value, usual, least, most) => {
    const number = Number(value ?? NaN);
    return Number.isFinite(number) ? Math.min(most, Math.max(least, number)) : usual;
  };
  return {
    base: Math.round(within(raw?.baseXp, 100, 1, 10_000)),
    linear: Math.round(within(raw?.linearXp, 200, 0, 10_000)),
    exponent: within(raw?.exponent, 2, 1, 4),
    most: Math.round(within(raw?.maxLevel, 0, 0, HIGHEST_LEVEL)),
  };
}

function xpFor(level, curve) {
  if (level < 0) return 0;
  const capped = curve.most > 0 ? Math.min(level, curve.most) : level;
  return Math.round(curve.base * capped ** curve.exponent + curve.linear * capped);
}

function levelOf(xp, curve) {
  if (!Number.isFinite(xp) || xp < 0) return 0;
  const ceiling = curve.most || HIGHEST_LEVEL;
  let level = 0;
  while (level < ceiling && xp >= xpFor(level, curve)) level += 1;
  return level;
}

// ── What is written ──
function shortXp(xp) {
  if (xp >= 1_000_000) return `${(xp / 1_000_000).toFixed(1)}M`;
  if (xp >= 1000) return `${(xp / 1000).toFixed(1)}k`;
  return xp.toLocaleString(lang);
}

const nameOf = (member) => member.displayName || member.username || said.leveling_public_unknown_member;

function face(member, size) {
  const { avatarUrl: url, userId } = member;
  if (url && !/cdn\.discordapp\.com\/embed\/avatars\//i.test(url)) {
    return made('img', { class: `pub-face pub-face--${size}`, crossOrigin: 'anonymous', loading: 'lazy', alt: '', src: url });
  }
  let hash = 0x811c9dc5;
  for (let at = 0; at < userId.length; at += 1) hash = Math.imul(hash ^ userId.charCodeAt(at), 0x01000193);
  const initial = made('span', { class: `pub-face pub-face--${size}`, ariaHidden: 'true' }, ([...nameOf(member).trim()][0] ?? '?').toUpperCase());
  initial.style.background = COLORS[(hash >>> 0) % COLORS.length];
  return initial;
}

const copyOf = (name) => part(name).content.firstElementChild.cloneNode(true);
const put = (within, name, text) => { part(name, within).textContent = text; };

let members = [];
let curve;
let picked = root.dataset.userId;

function rowOf(member, at) {
  const row = copyOf('row');
  const least = xpFor(member.level - 1, curve);
  const next = xpFor(member.level, curve);
  const progress = next > least ? Math.min(100, Math.max(0, ((member.xp - least) / (next - least)) * 100)) : 0;
  row.id = `member-row-${member.userId}`;
  row.dataset.at = at;
  put(row, 'rank', at + 1);
  part('face', row).replaceWith(face(member, 'md'));
  put(row, 'name', nameOf(member));
  put(row, 'username', member.username && member.username !== member.displayName ? `@${member.username}` : '');
  put(row, 'level', member.level);
  put(row, 'xp', shortXp(member.xp));
  row.querySelector('.pub-bar i').style.width = `${progress}%`;
  row.querySelector('.lvl-progress small').textContent = `${Math.round(progress)}%`;
  row.addEventListener('click', () => pick(member.userId));
  return row;
}

function placeOf(member, at) {
  const place = copyOf('place');
  place.dataset.at = at + 1;
  place.querySelector('.lvl-podium__rank span').textContent = said[`leveling_public_rank_${at + 1}`];
  part('face', place).replaceWith(face(member, 'lg'));
  put(place, 'name', nameOf(member));
  part('name', place).title = nameOf(member);
  put(place, 'level', filled(said.leveling_public_level_n, { n: member.level }));
  put(place, 'xp', shortXp(member.xp));
  return place;
}

function showPicked() {
  const at = members.findIndex(({ userId }) => userId === picked);
  const card = part('picked');
  for (const row of root.querySelectorAll('tbody tr')) row.toggleAttribute('data-picked', row.id === `member-row-${picked}`);
  card.hidden = at < 0;
  if (at < 0) return;
  const member = members[at];
  const ahead = members[at - 1];
  const drawn = face(member, 'lg');
  drawn.dataset.face = '';
  part('face', card).replaceWith(drawn);
  put(card, 'rank', `#${at + 1} / ${members.length}`);
  put(card, 'name', nameOf(member));
  put(card, 'level', `· ${filled(said.leveling_public_level_n, { n: member.level })} (${shortXp(member.xp)} XP)`);
  put(card, 'gap', ahead
    ? filled(said.lpx_gap, { xp: shortXp(Math.max(1, ahead.xp - member.xp)), rank: at, name: nameOf(ahead) })
    : said.lpx_leading);
}

function pick(userId) {
  picked = picked === userId ? '' : userId;
  history.replaceState(null, '', picked ? `${page}/${picked}` : page);
  showPicked();
}

function look() {
  const asked = field.value;
  const words = plain(asked);
  let kept = 0;
  const rows = root.querySelectorAll('tbody tr');
  members.forEach((member, at) => {
    const isKept = plain(member.displayName).includes(words) || plain(member.username).includes(words) || member.userId.includes(asked);
    rows[at].hidden = !isKept;
    if (isKept) kept += 1;
  });
  part('podium').hidden = Boolean(asked) || !members.length;
  part('none').hidden = kept > 0;
  part('none').querySelector('p').textContent = asked ? filled(said.leveling_public_no_member_found, { query: asked }) : said.leveling_public_leaderboard_empty;
  part('clear').hidden = !asked;
}

function open(state) {
  part('waiting').hidden = true;
  part('waiting').parentElement.removeAttribute('aria-busy');
  root.querySelector(`[data-state="${state}"]`).hidden = false;
}

field.addEventListener('input', look);
part('clear').addEventListener('click', () => {
  field.value = '';
  look();
  field.focus();
});
part('share').addEventListener('click', async ({ currentTarget }) => {
  const label = currentTarget.querySelector('span');
  await navigator.clipboard.writeText(`${location.origin}${page}/${picked}`).then(() => {
    label.textContent = said.lpx_copied;
    setTimeout(() => { label.textContent = said.lpx_share; }, COPIED_FOR);
  }).catch(() => null);
});

async function start() {
  const response = await fetch(`/api/public/guilds/${serverId}/leveling`, { headers: { Accept: 'application/json' } });
  const answer = await response.json().catch(() => null);
  if (!response.ok || !answer) throw Object.assign(new Error(String(response.status)), { reason: answer?.error });
  const guildName = answer.guildName ?? 'Kotbo Server';
  document.title = filled(said.leveling_public_page_title, { guildName });
  openShell(root.querySelector('[data-public-shell]'), { serverId, guildName, guildIcon: answer.guildIcon });
  if (!answer.enabled) return open('closed');

  curve = curveOf(answer.curve);
  // The level always comes from the XP: a row imported from another bot may lie.
  members = (answer.levels ?? []).map((member) => ({ ...member, level: levelOf(member.xp, curve) }));
  const sum = (of) => members.reduce((total, member) => total + of(member), 0);
  const numbers = {
    members: members.length,
    highest: members[0]?.level ?? 0,
    average: members.length ? Math.round(sum(({ level }) => level) / members.length) : 0,
    xp: shortXp(sum(({ xp }) => xp)),
  };
  for (const [name, number] of Object.entries(numbers)) root.querySelector(`[data-number="${name}"]`).textContent = number;
  part('numbers').hidden = !members.length;
  root.querySelector('.lvl-podium').append(...members.slice(0, 3).map(placeOf));
  root.querySelector('tbody').append(...members.map(rowOf));
  look();
  showPicked();
  open('open');
  if (picked) document.getElementById(`member-row-${picked}`)?.scrollIntoView({ behavior: 'smooth', block: 'center' });
}

start().catch((error) => {
  openShell(root.querySelector('[data-public-shell]'), { serverId });
  // The bot's own words are French.
  if (error.reason && lang === 'fr') part('why').textContent = error.reason;
  open('failed');
});
