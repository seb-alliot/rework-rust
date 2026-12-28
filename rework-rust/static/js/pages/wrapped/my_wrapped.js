// `/wrapped` (`pages/my_wrapped.html`): the member's card, the covers of the other
// Wrapped, and what plays them. A Wrapped is computed when it is read: only the
// member's, for their card, and the staff's, for its cover, are read before.
import { notices } from 'kotbo/notices';
import { every, onPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { openPage } from 'kotbo/show';
import { drawLogoIn, shineUnderPointer, stick } from 'kotbo/wrapped-art';
import { openCompare } from 'kotbo/wrapped-compare';
import { openExperience, showCredits } from 'kotbo/wrapped-experience';
import { throughPortal } from 'kotbo/wrapped-portal';
import { Reactions } from 'kotbo/wrapped-reactions';
import { memberRecap } from 'kotbo/wrapped-recap';
import { shareRecap } from 'kotbo/wrapped-share';
import { recapBlob } from 'kotbo/wrapped-share-images';
import { Sharing } from 'kotbo/wrapped-sharing';
import { YEAR, memberStory, staffStory } from 'kotbo/wrapped-stories';
import { archetypeLabel, number, told } from 'kotbo/wrapped-texts';

const GUILD_KEY = 'kotbo_guild_id';
const PORTAL_KEY = 'kotbo_wrapped_portal';
const MOST_FACES = 3;
const COUNTS_EVERY = 30_000;

onPage('.wr-hub', (root, signal) => {
  const { state, guild, user, publicFrom } = root.dataset;
  const part = (name) => root.querySelector(`[data-wrapped-${name}]`);
  const hub = part('hub');
  const servers = part('servers');
  const sharing = new Sharing(guild);

  // ---- The address ----
  const asked = new URLSearchParams(location.search);
  const kept = localStorage.getItem(GUILD_KEY);
  const isElsewhere = !asked.has('guild') && kept !== guild && [...root.querySelectorAll('[data-server]')].some(({ dataset }) => dataset.server === kept);
  // The server opened last, which only the browser knows.
  if (isElsewhere) {
    asked.set('guild', kept);
    openPage(`/wrapped?${asked}`, { replaces: true });
  } else if (guild && root.querySelector(`[data-server="${guild}"]`)) localStorage.setItem(GUILD_KEY, guild);

  /** Back from Discord, which was asked to post on a server. */
  function sayWhatWasSent() {
    const sent = asked.get('sent');
    if (sent === '1') notices.success(told('wr_dc_sent'));
    else if (sent === '0') notices.error(told(`wr_dc_reason_${asked.get('reason')}`) ?? told('wr_dc_reason_failed'));
    else return;
    asked.delete('sent');
    asked.delete('reason');
    history.replaceState(history.state, '', `${location.pathname}${asked.size ? `?${asked}` : ''}`);
  }

  // ---- What is read ----
  const readWrapped = (path) => read(`/api/user/wrapped/${path}`);

  const reading = new Map();
  /** Once a visit; again after a failure. */
  function readOnce(path) {
    if (!reading.has(path)) {
      const answer = readWrapped(path);
      reading.set(path, answer);
      answer.catch(() => reading.delete(path));
    }
    return reading.get(path);
  }

  const loadGlobal = async () => (await readWrapped('global')).snapshot;
  const LOADS = {
    async member() {
      const { snapshot, share } = await readOnce(`guilds/${guild}/me`);
      sharing.share ??= share;
      return snapshot;
    },
    async server() {
      const { snapshot, visibility, canManageVisibility } = await readOnce(`guilds/${guild}/server`);
      sharing.visibility ??= visibility;
      sharing.canManageVisibility = canManageVisibility;
      return snapshot;
    },
    global: loadGlobal,
    staff: async () => (await readWrapped(`guilds/${guild}/staff`)).snapshot,
    trailer: async () => null,
  };

  // ---- What is played ----
  function play(kind, snapshot, button) {
    // The page was left under the portal.
    if (signal.aborted) return;
    hub.hidden = true;
    if (servers) servers.hidden = true;
    openExperience(part('stage'), {
      kind,
      snapshot,
      sourceOf: (played) => sharing.source(played),
      own: {
        viewerId: user,
        sharing,
        loadGlobal,
        compare: openCompare,
        reactions: kind === 'server' && !snapshot.small ? new Reactions(guild) : null,
      },
      onExit() {
        hub.hidden = false;
        if (servers) servers.hidden = false;
        button.focus({ preventScroll: true });
      },
    });
  }

  let isLaunching = false;
  async function launch(button) {
    if (isLaunching) return;
    isLaunching = true;
    button.setAttribute('aria-busy', 'true');
    part('launching').hidden = false;
    const { launches: kind, title, tone } = button.dataset;
    try {
      await throughPortal(kind === 'member' ? button.parentElement : button, async () => {
        const snapshot = await LOADS[kind]();
        return () => play(kind, snapshot, button);
      }, { tone, title });
    } catch ({ code }) {
      if (signal.aborted) return;
      notices.error(told(code === 'wrapped_locked' ? 'wr_locked_title' : 'wr_error_title'));
    } finally {
      button.removeAttribute('aria-busy');
      part('launching').hidden = true;
      isLaunching = false;
    }
  }

  root.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-launches]');
    if (button) launch(button);
  });
  // Their music is the one of the member's.
  part('credits').addEventListener('click', () => showCredits('member'));

  // ---- The hub ----
  function showFigure(name, value) {
    if (value === null) return;
    const figure = hub.querySelector(`[data-figure="${name}"]`);
    figure.querySelector('dd').textContent = value;
    figure.hidden = part('figures').hidden = false;
  }

  async function showMember() {
    const snapshot = await LOADS.member();
    const { subject, archetype, slides } = snapshot;
    const dataOf = (id) => slides?.find((slide) => slide.id === id)?.data;
    const [messages, voice, streak] = ['messages', 'voice', 'streak'].map(dataOf);
    if (subject?.displayName) part('name').textContent = subject.displayName;
    if (subject?.avatarUrl) part('face').src = subject.avatarUrl;
    part('face').hidden = !part('face').hasAttribute('src');
    part('archetype').hidden = !archetype;
    if (archetype) part('archetype').textContent = archetypeLabel(archetype.id);
    showFigure('messages', messages ? number(messages.total) : null);
    showFigure('voice', voice ? `${number(Math.round(voice.hours))} h` : null);
    showFigure('streak', streak ? `${streak.longestDays} ${told('wr_hub_fig_days')}` : null);

    // A server too small has no card to show.
    if (root.dataset.small === 'true' || memberStory(snapshot).route === 'small') return;
    part('share').hidden = false;
    part('share').addEventListener('click', () => {
      const { name } = snapshot.guild;
      const card = {
        kicker: `${name} · ${YEAR}`,
        title: told('wr_recap_member_title', { guild: name }),
        hero: archetype ? archetypeLabel(archetype.id) : String(YEAR),
        tiles: memberRecap(snapshot, false),
      };
      shareRecap((shape) => recapBlob(sharing.source('member'), card, shape), sharing.offer('member'));
    });
  }

  /** By their id: the cover says nothing of the ranking the Wrapped reveals. */
  function facesOf({ sheets, slides }) {
    const dataOf = (id) => slides.find((slide) => slide.id === id)?.data;
    const people = [
      ...Object.values(sheets ?? {}).map(({ person }) => person),
      ...(dataOf('arrivals')?.people ?? []),
      ...(dataOf('promotions')?.items ?? []),
    ];
    const faces = new Map(people.filter(({ avatarUrl }) => avatarUrl).map(({ userId, avatarUrl }) => [userId, avatarUrl]));
    return [...faces].sort(([a], [b]) => a.localeCompare(b)).slice(0, MOST_FACES).map(([, src]) => src);
  }

  async function showStaff() {
    const waiting = part('waiting');
    if (!waiting) return;
    const { viewer, snapshot } = await readWrapped(`guilds/${guild}/staff`);
    // Kotbo's own administrators read every server: without a sheet, they aren't in this team.
    if (viewer === 'botAdmin' && !snapshot.sheets[user]) return;
    if (!staffStory(snapshot, user).items.length) return;
    const cover = waiting.content.firstElementChild.cloneNode(true);
    cover.style.cssText = cover.dataset.style;
    const faces = facesOf(snapshot);
    if (faces.length) {
      cover.querySelector('.wr-cover-art').replaceChildren(...faces.map((src) => {
        const face = Object.assign(new Image(), { className: 'face', alt: '', crossOrigin: 'anonymous' });
        face.src = src;
        return face;
      }));
    }
    waiting.replaceWith(cover);
  }

  /** How long until it opens. */
  function showCountdown() {
    const left = Math.floor((Date.parse(publicFrom) - Date.now()) / 60_000);
    if (!(left > 0)) return;
    const [d, h, min] = [Math.floor(left / 1440), Math.floor((left % 1440) / 60), left % 60];
    const when = d > 0 ? told('wr_hub_in_days', { d, h }) : told('wr_hub_in_hours', { h, min });
    part('locked').querySelector('.callout__text').textContent = told('wr_hub_locked_desc', { when });
  }

  if (!isElsewhere) {
    drawLogoIn(part('logo'), 48);
    if (part('seal')) stick(part('seal'), 232);
    shineUnderPointer();
    sayWhatWasSent();
    if (guild) localStorage.setItem(`kotbo_wrapped_seen_${guild}`, '1');
    // The dashboard may have left under the portal (`components/dashboard/wrapped_invite.js`).
    const isUnderWay = sessionStorage.getItem(PORTAL_KEY) !== null;
    sessionStorage.removeItem(PORTAL_KEY);
    // The entrances wait for the portal to open.
    throughPortal(null, () => () => hub.classList.remove('wr-held'), { isUnderWay });
    if (state === 'locked') {
      showCountdown();
      every(COUNTS_EVERY, showCountdown, signal);
    } else if (state === 'open') {
      // Without them the card stays bare, and each is asked again when it is played.
      showMember().catch(() => null);
      showStaff().catch(() => null);
    }
  }
});
