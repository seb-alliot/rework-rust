// `/admin/wrapped` (`pages/administration/wrapped.html`): makes the Wrapped picked
// in the form, reads it as it was made, plays it as its member would, and has the
// bot announce it.
import { show } from 'kotbo/live-parts';
import { confirms, notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { send } from 'kotbo/send';
import { openExperience } from 'kotbo/wrapped-experience';

const API = '/api/admin/wrapped';
const ANNOUNCE = '/api/admin/wrapped-announce';
const MOST_NOTED = 30;
const KILOBYTE = 1024;
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const KINDS = { member: 'cns_wrp_member', server: 'cns_col_server', global: 'cns_wrp_global', staff: 'cns_wrp_staff' };
const STATUSES = {
  SENT: 'adm_announce_sent',
  ALREADY: 'adm_announce_already',
  PENDING: 'adm_announce_pending',
  BUSY: 'adm_announce_pending',
  SKIPPED: 'adm_announce_skipped',
  FAILED: 'adm_announce_failed',
};

onPage('[data-wrapped]', (root, signal) => {
  const words = JSON.parse(root.dataset.words);
  const form = document.getElementById('wrapped-target');
  const channel = document.getElementById('announcement-channel');
  const raw = root.querySelector('[data-raw]');
  const announces = root.querySelector('[data-announces]');
  const journal = root.querySelector('[data-announced]');
  /** The button at work. */
  let busy = null;

  const told = (key, values = {}) => words[key].replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');
  const isId = (value) => /^\d{17,20}$/.test(value);
  const guildId = () => form.elements.guild.value;
  const why = ({ reason }) => (typeof reason === 'string' && reason) || document.body.dataset.saveFailed;

  /** The Wrapped picked: only what its kind is made of. */
  function target() {
    const { kind, user } = form.elements;
    return {
      kind: kind.value,
      guildId: kind.value === 'global' ? undefined : guildId(),
      userId: ['member', 'global'].includes(kind.value) ? user.value : undefined,
    };
  }

  const isTarget = () => Object.entries(target()).every(([name, value]) => name === 'kind' || value === undefined || isId(value));

  function draw() {
    const { does } = busy?.dataset ?? {};
    const isAnnouncing = ['test', 'send', 'run', 'clear'].includes(does);
    for (const button of root.querySelectorAll('[data-does]')) {
      const { does: action } = button.dataset;
      button.disabled = button === busy
        || ('needsTarget' in button.dataset ? !isTarget()
          : isAnnouncing || (action !== 'run' && !isId(guildId())) || (action === 'test' && !isId(channel.value)));
      if (button === busy) button.setAttribute('aria-busy', 'true');
      else button.removeAttribute('aria-busy');
    }
    announces.hidden = !isId(guildId());
  }

  // ---- A Wrapped as it was made ----
  function readMade() {
    const asked = new URLSearchParams(Object.entries(target()).filter(([, value]) => value !== undefined));
    return read(`${API}/snapshot?${asked}`);
  }

  const generate = (more = {}) => send('POST', `${API}/generate`, { ...target(), ...more });

  function sizeOf(bytes) {
    const written = (value) => value.toLocaleString(LANGUAGE, { maximumFractionDigits: 1 });
    return bytes > KILOBYTE ? told('cns_wrp_kilobytes', { n: written(bytes / KILOBYTE) }) : told('cns_wrp_bytes', { n: written(bytes) });
  }

  const line = (text) => Object.assign(document.createElement('p'), { textContent: text });

  function showRaw({ state, snapshot }) {
    const part = (name) => raw.querySelector(`[data-raw-part="${name}"]`);
    const gaps = Object.entries(state.since ?? {});
    const dropped = snapshot?.dropped ?? [];
    part('kind').textContent = `${told(KINDS[state.kind])} · ${told(state.route === 'small' ? 'cns_wrp_small' : 'cns_wrp_full').toLowerCase()}`;
    part('made').textContent = told('cns_wrp_made', {
      date: new Date(state.computedAt).toLocaleString(LANGUAGE, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }),
      ms: state.durationMs ?? '?',
      size: sizeOf(state.sizeBytes),
      version: state.schemaVersion,
    });
    part('title').textContent = told('cns_wrp_gaps', { n: gaps.length });
    part('gaps').replaceChildren(...gaps.map(([key, since]) => line(told('cns_wrp_gap', { key, since }))));
    part('none').hidden = gaps.length > 0;
    part('dropped').textContent = told('cns_wrp_dropped', { slides: dropped.join(', ') });
    part('dropped').hidden = !dropped.length;
    part('json').textContent = JSON.stringify(snapshot, null, 2);
    raw.hidden = false;
  }

  function play({ snapshot }, kind, viewerId, button) {
    openExperience(root.querySelector('[data-wrapped-stage]'), {
      kind,
      snapshot,
      // Its pictures are drawn here: nothing of it is shared.
      sourceOf: () => null,
      own: {
        viewerId,
        sharing: { offer: () => null },
        loadGlobal: async () => (await send('POST', `${API}/generate`, { kind: 'global', userId: viewerId })).snapshot,
      },
      onExit: () => button.focus({ preventScroll: true }),
    });
  }

  const WORKS = {
    async generate() {
      const { asOf } = form.elements;
      const { kind } = target();
      const made = await generate(asOf.value ? { asOf: new Date(asOf.value).toISOString() } : {});
      showRaw(made);
      notices.success(told('wr_admin_generated', { kind: told(KINDS[kind]).toLowerCase(), ms: made.state.durationMs ?? '?' }));
      if (!signal.aborted) await show(location.href, { isAsked: false });
    },
    async raw() {
      showRaw(await readMade());
    },
    async preview(button) {
      const { kind } = target();
      const viewerId = form.elements.user.value;
      // Made first when it never was.
      const made = await readMade().catch(() => generate());
      // The page was left meanwhile.
      if (signal.aborted) return;
      showRaw(made);
      play(made, kind, viewerId, button);
    },
  };

  // ---- The announcement ----
  function described({ status, reason }) {
    const label = STATUSES[status] ? told(STATUSES[status]) : status;
    return reason ? told('cns_wrp_did', { what: label, how: reason }) : label;
  }

  const summed = (summary) => told(summary.due ? 'adm_announce_summary' : 'adm_announce_outside_window', summary);

  const ANNOUNCES = {
    test: {
      tone: 'warning',
      ask: () => send('POST', `${ANNOUNCE}/test`, { guildId: guildId(), channelId: channel.value }),
      said: ({ outcome }) => ({ text: described(outcome), isDone: outcome.status === 'SENT' }),
    },
    send: {
      tone: 'danger',
      ask: () => send('POST', `${ANNOUNCE}/send`, { guildId: guildId() }),
      said: ({ outcome }) => ({ text: described(outcome), isDone: ['SENT', 'ALREADY'].includes(outcome.status) }),
    },
    run: {
      tone: 'danger',
      ask: () => send('POST', `${ANNOUNCE}/run`),
      said: ({ summary }) => ({ text: summed(summary), isDone: summary.failed === 0 }),
    },
    clear: {
      tone: 'danger',
      ask: () => send('DELETE', `${ANNOUNCE}/guilds/${guildId()}`),
      said: ({ deleted }) => ({ text: told('cns_wrp_entries', { n: deleted }), isDone: true }),
    },
  };

  /** What happened since the page opened, the latest first. */
  function note(text, isDone) {
    const now = new Date();
    const said = document.createElement('li');
    said.classList.toggle('has-failed', !isDone);
    said.append(Object.assign(document.createElement('time'), { dateTime: now.toISOString(), textContent: now.toLocaleString(LANGUAGE) }), ` ${text}`);
    const list = journal.querySelector('ul');
    list.prepend(said);
    for (const older of [...list.children].slice(MOST_NOTED)) older.remove();
    journal.hidden = false;
  }

  function confirmed(does, tone) {
    const { name } = form.elements.guild.selectedOptions?.[0]?.dataset ?? {};
    const values = { server: name ? `${name} (${guildId()})` : guildId(), channel: channel.value };
    return confirms({
      title: told(`cns_wrp_ask_${does}`),
      description: told(`cns_wrp_ask_${does}_about`, values),
      confirmLabel: told(`cns_wrp_ask_${does}_confirm`),
      tone,
    });
  }

  async function announce({ ask, said }, does) {
    const what = told(`cns_wrp_did_${does}`);
    let how;
    try {
      how = said(await ask());
    } catch (failure) {
      note(told('cns_wrp_did', { what, how: why(failure) }), false);
      throw failure;
    }
    const text = told('cns_wrp_did', { what, how: how.text });
    note(text, how.isDone);
    if (how.isDone) notices.success(text);
    else notices.error(text);
    if (!signal.aborted) await show(location.href, { isAsked: false });
  }

  root.addEventListener('click', async ({ target: clicked }) => {
    const button = clicked.closest('[data-does]');
    if (!button || busy) return;
    const { does } = button.dataset;
    const announced = ANNOUNCES[does];
    if (announced && !await confirmed(does, announced.tone)) return;
    busy = button;
    draw();
    try {
      await (announced ? announce(announced, does) : WORKS[does](button));
    } catch (failure) {
      // What was only to be seen here is of no use elsewhere.
      if (!signal.aborted || !['raw', 'preview'].includes(does)) notices.error(why(failure));
    } finally {
      busy = null;
      draw();
    }
  });

  form.addEventListener('submit', (event) => event.preventDefault());
  form.addEventListener('input', draw);
  channel.addEventListener('input', draw);
  form.elements.guild.addEventListener('change', () => show(`${location.pathname}?${new URLSearchParams({ guild: guildId() })}`));
  // Purged, what is shown of it is no more.
  root.addEventListener('kotbo:written', ({ target: written }) => {
    if (written.matches('[data-purges]')) raw.hidden = true;
  });

  draw();
});
