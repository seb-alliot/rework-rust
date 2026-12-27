// Where the announcements go: the source in each language, whose list of channels
// follows the server picked, then the channel of each server. A server that follows
// the source gets what is published there from Discord itself.
import { show } from 'kotbo/live-parts';
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { send } from 'kotbo/send';

const API = '/api/admin/broadcast';
onPage('[data-broadcast]', (page, signal) => {
  const said = JSON.parse(page.dataset.said);
  const summary = document.querySelector('[data-followed]');

  const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');
  const refusal = ({ reason }) => notices.error((typeof reason === 'string' && reason) || said.cns_bc_config_error);
  const again = () => show(location.href, { isAsked: false });

  /** Runs `write` while the buttons and lists around `element` wait. */
  async function busily(element, write) {
    const around = [...(element.closest('form') ?? element.closest('td')).querySelectorAll('button, select')];
    const wereOff = new Map(around.map((each) => [each, each.disabled]));
    const { textContent: usual, dataset: { busy } } = element;
    for (const each of around) each.disabled = true;
    if (busy) element.textContent = busy;
    try {
      await write();
    } catch (cause) {
      refusal(cause);
    } finally {
      if (busy) element.textContent = usual;
      for (const [each, wasOff] of wereOff) each.disabled = wasOff;
    }
  }

  // ── The sources ─────────────────────────────────────────────────────────────
  function drawSummary(result) {
    summary.hidden = !result;
    if (!result) return;
    const { total, subscribed, alreadySubscribed: already, skipped, failed, results = [] } = result;
    summary.querySelector('[data-followed-title]').textContent = filled(said.cns_bc_sum_title, { n: total });
    summary.querySelector('[data-followed-counts]').textContent = filled(said.cns_bc_sum_counts, { subscribed, already, skipped, failed });
    const left = results.filter(({ status }) => status === 'SKIPPED' || status === 'FAILED');
    const missing = summary.querySelector('[data-unfollowed]');
    missing.hidden = !left.length;
    missing.querySelector('[data-unfollowed-title]').textContent = filled(said.cns_bc_sum_missing, { n: left.length });
    missing.querySelector('ul').replaceChildren(...left.map(({ guildName, reason }) => {
      const [before, after] = said.cns_bc_sum_line.split('{server}');
      const line = document.createElement('li');
      line.append(before, Object.assign(document.createElement('b'), { textContent: guildName }), filled(after, { reason: reason ?? said.cns_bc_sum_impossible }));
      return line;
    }));
  }

  const saysAllDone = ({ subscribed, alreadySubscribed: already, skipped, failed }) =>
    notices.success(filled(said.cns_bc_subscribe_all_done, { subscribed, already, skipped, failed }));

  const mayBeSaved = ({ elements: { guildId, channelId } }) => Boolean(guildId.value && channelId.value);

  function listChannels(form) {
    const { guildId, channelId } = form.elements;
    const { followable } = JSON.parse(document.querySelector('[data-known]').dataset.known);
    const channels = followable[guildId.value] ?? [];
    channelId.replaceChildren(channelId.options[0], ...channels.map(({ id, name }) => new Option(name, id)));
    channelId.value = '';
    channelId.disabled = !guildId.value;
  }

  const drawSaves = (form) => { form.querySelector('[data-saves-source]').disabled = !mayBeSaved(form); };

  /** `clear`: takes the source off. */
  async function writeSource(form, { clear = false } = {}) {
    const { guildId, channelId } = form.elements;
    const lang = form.dataset.source;
    const { sourceChannel, subscribeSummary } = await send('PUT', `${API}/source`, {
      guildId: clear ? null : guildId.value, channelId: clear ? null : channelId.value, lang,
    });
    if (subscribeSummary) drawSummary(subscribeSummary);
    else if (!sourceChannel && lang === 'fr') drawSummary(null);
    await again();
    if (!sourceChannel) notices.success(said.cns_bc_source_removed);
    else if (lang === 'fr' && subscribeSummary?.total > 0) saysAllDone(subscribeSummary);
    else notices.success(said.cns_bc_source_saved);
  }

  async function followAll() {
    const result = await send('POST', `${API}/source/subscribe-all`);
    drawSummary(result);
    await again();
    saysAllDone(result);
  }

  // ── Each server ─────────────────────────────────────────────────────────────
  async function follow({ dataset: { follows, serverName: guild } }) {
    const { status, channelName, channelId, reason } = await send('POST', `${API}/channels/${follows}/subscribe`);
    const channel = channelName ?? channelId;
    if (status === 'SUBSCRIBED') {
      notices.success(filled(said.cns_bc_subscribed, { guild, channel }));
      await again();
    } else if (status === 'ALREADY_SUBSCRIBED') notices.info(filled(said.cns_bc_already_subscribed, { guild, channel }));
    else if (status === 'SKIPPED') notices.warning(filled(said.cns_bc_subscribe_skipped, { guild, reason: reason ?? said.cns_bc_no_compatible_channel }));
    else notices.error(filled(said.cns_bc_subscribe_failed, { guild, reason: reason ?? said.cns_bc_subscribe_failed_default }));
  }

  /** The name alone, without its `#` nor its category. */
  const nameOf = (select) => select.selectedOptions[0].textContent.trim().replace(/^#/, '').split(' · ')[0];

  async function choose(select) {
    const { channelOf, serverName: guild } = select.dataset;
    const channelId = select.value || null;
    const label = channelId && filled(said.cns_bc_channel_set, { channel: nameOf(select), guild });
    const { subscription } = await send('PUT', `${API}/channels/${channelOf}`, { channelId });
    if (subscription?.status === 'SUBSCRIBED') notices.success(filled(said.cns_bc_channel_set_subscribed, { label }));
    else if (subscription?.status === 'FAILED') notices.warning(filled(said.cns_bc_channel_set_not_subscribed, { label, reason: subscription.reason }));
    else notices.success(label ?? filled(said.cns_bc_channel_removed, { guild }));
    await again();
  }

  document.addEventListener('change', ({ target }) => {
    const form = target.closest('[data-source]');
    if (form) {
      if (target.name === 'guildId') listChannels(form);
      drawSaves(form);
    } else if (target.matches('[data-channel-of]')) {
      busily(target, async () => {
        try {
          await choose(target);
        } catch (cause) {
          // It keeps the one the server has.
          const saved = [...target.options].find(({ defaultSelected }) => defaultSelected) ?? target.options[0];
          saved.selected = true;
          throw cause;
        }
      });
    }
  }, { signal });
  document.addEventListener('submit', (event) => {
    const form = event.target.closest('[data-source]');
    if (!form) return;
    event.preventDefault();
    if (mayBeSaved(form)) busily(form.querySelector('[data-saves-source]'), () => writeSource(form));
  }, { signal });
  document.addEventListener('click', ({ target }) => {
    const button = target.closest('button');
    if (!button) return;
    if ('clearsSource' in button.dataset) busily(button, () => writeSource(button.form, { clear: true }));
    else if ('followsAll' in button.dataset) busily(button, followAll);
    else if ('follows' in button.dataset) busily(button, () => follow(button));
  }, { signal });

  const drawForms = (within) => within.querySelectorAll('[data-source]').forEach(drawSaves);
  document.addEventListener('kotbo:replaced', ({ target }) => drawForms(target), { signal });
  drawForms(document);
});
