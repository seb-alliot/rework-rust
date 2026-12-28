// A Wrapped from end to end: its slides, then the recap, with what is shared
// of them and the detour through the trailer of Kotbo's year.
import { notices } from 'kotbo/notices';
import { visitSignal } from 'kotbo/page';
import { stick } from 'kotbo/wrapped-art';
import { throughPortal } from 'kotbo/wrapped-portal';
import { globalRecap, memberRecap, serverRecap, showTiles, staffRecap, trailerRecap } from 'kotbo/wrapped-recap';
import { shareRecap, shareSlide } from 'kotbo/wrapped-share';
import { readSlideText, recapBlob, renderCard, serverImage, shareSlideIndex } from 'kotbo/wrapped-share-images';
import { showSlide } from 'kotbo/wrapped-slides';
import { WrappedAudio, controlSound, creditsOf } from 'kotbo/wrapped-sound';
import { YEAR, globalStory, memberStory, serverStory, staffStory, trailerStory } from 'kotbo/wrapped-stories';
import { archetypeLabel, copyOf, html, isCalm, putHtml, told } from 'kotbo/wrapped-texts';
import { playStory } from 'kotbo/wrapped-player';

const RECAP_CLOSES_IN = 420;
const MOODS = { intro: 'wr_mood_intro', chill: 'wr_mood_chill', douce: 'wr_mood_douce', epique: 'wr_mood_epique', fete: 'wr_mood_fete', relais: 'wr_mood_relais' };

/** What is told of `kind` besides its slides. */
const KINDS = {
  member: { story: memberStory, recap: memberRecap, title: 'wr_recap_member_title', sub: 'wr_recap_member_sub' },
  server: { story: serverStory, recap: serverRecap, title: 'wr_recap_server_title', sub: 'wr_recap_server_sub' },
  global: { story: globalStory, recap: globalRecap, title: 'wr_recap_global_title', sub: 'wr_recap_global_sub', who: 'wr_pick_global' },
  staff: { story: staffStory, recap: staffRecap, title: 'wr_recap_staff_title', sub: 'wr_recap_staff_sub' },
  trailer: { story: trailerStory, recap: trailerRecap, title: 'wr_recap_trailer_title', sub: 'wr_recap_trailer_sub', who: 'wr_pick_trailer' },
};

export function showCredits(route) {
  const dialog = document.getElementById('wrapped-credits');
  const credits = creditsOf(route);
  dialog.querySelector('.modal__description').textContent = told(credits.length ? 'wr_credits_desc' : 'wr_credits_none');
  putHtml(dialog.querySelector('[data-credits]'), html`${credits.map(({ mood, track }) => html`<div class="list-row">
    <span class="list-row__text">
      <span class="list-row__label">${told('wr_credits_track', { title: track.title })}</span>
      <span class="list-row__description">${track.artist}${track.album === 'incompetech.com' ? '' : `, ${track.album}`} ·
        <a href="${track.licenseUrl}" target="_blank" rel="noopener noreferrer">${track.license}</a> ·
        <a href="${track.sourceUrl}" target="_blank" rel="noopener noreferrer">${told('wr_credits_source')}</a></span>
    </span>
    <span class="wr-credits__mood">${told(MOODS[mood])}</span>
  </div>`)}`);
  dialog.showModal();
}

/**
 * Opens the Wrapped `snapshot` in `holder`. `kind`: one of `KINDS`. `sourceOf(kind)`:
 * where the server draws its pictures (`token` or `guildId`), if it does.
 * `own`: what `/wrapped` gives to the member themself: their id as `viewerId`, their
 * `sharing`, the `reactions` of the server, `loadGlobal()` and
 * `compare(snapshot)`, if they can.
 */
export function openExperience(holder, { kind, snapshot, sourceOf, own = null, onExit }) {
  // The music belongs to the whole, not to the player: it goes on in the recap.
  const audio = new WrappedAudio();
  const visit = visitSignal();
  /** The `kind` and `snapshot` played in place of the first ones, until back. */
  let detour = null;
  let player = null;
  let recap = null;
  let playing = null;

  function clear() {
    player?.remove();
    recap?.remove();
    player = recap = null;
  }
  function stop() {
    clear();
    audio.dispose();
  }
  function exit() {
    visit.removeEventListener('abort', stop);
    stop();
    onExit();
  }

  /** What is played: the Wrapped itself, or a detour. */
  function current() {
    const { kind: active, snapshot: shown } = detour ?? { kind, snapshot };
    const { story, recap: tilesOf, title, sub, who } = KINDS[active];
    return {
      kind: active,
      snapshot: shown,
      about: { guild: shown?.guild, subject: shown?.subject, since: shown?.meta?.since ?? {}, small: shown?.small, isPublic: !own },
      story: story(shown, own?.viewerId),
      tiles: () => (active === 'staff' ? tilesOf(shown, own?.viewerId) : tilesOf(shown, !own)),
      who: who ? told(who) : `${shown.guild?.name ?? 'Kotbo'} · ${YEAR}`,
      title: told(title, { guild: shown?.guild?.name ?? '' }),
      sub: told(sub),
    };
  }
  const source = () => (detour ? null : sourceOf(kind));
  /** What the member decides of it besides its pictures. */
  const offer = () => (own && !detour ? own.sharing.offer(kind) : null);
  /** A server's slides get reactions, from its members. */
  const canReact = () => own?.reactions && kind === 'server' && !detour && playing.story.route !== 'small';

  function takeDetour(other, shown) {
    detour = { kind: other, snapshot: shown };
    play();
  }

  // ---- Pictures ----
  function shareTheRecap() {
    const { who, title, tiles, snapshot: shown } = playing;
    const archetype = shown?.archetype;
    const card = { kicker: who, title, hero: archetype ? archetypeLabel(archetype.id) : String(YEAR), tiles: tiles() };
    shareRecap((shape) => recapBlob(source(), card, shape), offer());
  }
  function shareTheSlide(index) {
    const { story, who, kind: active, snapshot: shown } = playing;
    const item = story.items[index];
    shareSlide(async () => {
      const place = shareSlideIndex(active, shown, item.id);
      const blob = (place === null ? null : await serverImage(source(), place))
        ?? await renderCard({ accent: item.accent, kicker: who, ...readSlideText(holder.querySelector('.wr-scene .sc:not(.out)')), footer: 'Kotbo Wrapped 2026' });
      return { blob, name: `wrapped-${YEAR}-${index + 1}.png` };
    }, offer());
  }

  // ---- Slides ----
  function act(action) {
    if (action === 'recap') finish();
    else if (action === 'trailer') {
      throughPortal(holder.querySelector('.wr-stage'), () => () => takeDetour('trailer', null), { tone: 'violet', title: told('wr_pick_trailer') });
    } else if (action === 'share') shareTheRecap();
    else if (action === 'home') exit();
    else if (action === 'add') window.open('/servers', '_blank', 'noopener');
    else if (action === 'news') window.open('/news', '_blank', 'noopener');
  }

  function play() {
    // The page was left under the portal.
    if (visit.aborted) return;
    clear();
    playing = current();
    const { story, about, who, kind: kindPlayed } = playing;
    const isSmall = story.route === 'small';
    player = playStory(holder, {
      story,
      audio,
      who,
      logo: null,
      render(slide, item, unlock) {
        showSlide(slide, { route: story.route, item, about, act, unlock });
        if (canReact()) slide.append(own.reactions.bar(item.id));
      },
      isHeld: () => Boolean(document.querySelector('dialog[open]')),
      onFinish: isSmall ? exit : finish,
      onClose: () => (detour && !isSmall ? backToMine() : exit()),
      onShare: isSmall || kindPlayed === 'staff' ? null : shareTheSlide,
    });
  }

  function finish() {
    player?.finishAudio();
    showRecap();
  }
  function backToMine() {
    detour = null;
    playing = current();
    showRecap();
  }

  // ---- Recap ----
  async function playBonus({ currentTarget }) {
    try {
      await throughPortal(currentTarget, async () => {
        const all = await own.loadGlobal();
        return () => takeDetour('global', all);
      }, { tone: 'blue', title: told('wr_pick_global') });
    } catch {
      notices.error(told('wr_error_title'));
    }
  }
  function showRecap() {
    clear();
    const { who, title, sub, tiles, story, about, kind: active } = playing;
    recap = copyOf('recap');
    const part = (name) => recap.querySelector(`[data-recap="${name}"]`);
    const face = about.subject?.avatarUrl ?? about.guild?.iconUrl ?? null;
    for (const line of recap.querySelectorAll('[data-recap="who"]')) line.textContent = who;
    controlSound(part('sound'), audio);
    stick(part('sticker'), 200);
    part('face').hidden = !face;
    if (face) part('face').src = face;
    part('title').textContent = title;
    part('sub').textContent = sub ?? '';
    part('sub').hidden = !sub;
    part('back').hidden = !detour;
    part('home').hidden = Boolean(detour);
    showTiles(part('tiles'), tiles());
    part('share').addEventListener('click', shareTheRecap);
    part('replay').addEventListener('click', ({ currentTarget }) => throughPortal(currentTarget, () => play));
    part('back').addEventListener('click', backToMine);
    part('home').addEventListener('click', exit);
    part('credits').addEventListener('click', () => showCredits(story.route));
    if (own && active === 'member') {
      part('compare').hidden = !own.compare;
      part('compare').addEventListener('click', () => own.compare(snapshot));
      part('bonus').hidden = false;
      part('bonus').addEventListener('click', playBonus);
    }
    if (canReact()) part('reactions').append(own.reactions.bar('recap', { isInline: true }));
    part('close').addEventListener('click', () => {
      recap.classList.add('wr-closing');
      setTimeout(exit, isCalm() ? 0 : RECAP_CLOSES_IN);
    }, { once: true });
    holder.append(recap);
    part('share').focus({ preventScroll: true });
  }

  visit.addEventListener('abort', stop, { once: true });
  play();
}
