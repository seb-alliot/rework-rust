// The report of a sanction, written in its dossier: the articles it names,
// its proofs (links, files sent, transcripts, messages taken from Discord), and
// what the bot asks before it keeps it, as the form of `Sanctions.svelte`. Sent by
// htmx in the sanctions page, by `data-writes` in the other ones.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { markdownOf } from 'kotbo/markdown';

const isWeb = (link) => /^https?:\/\//i.test(link.trim());
const plural = (element, key, count, values = {}) =>
  Object.entries({ count, ...values }).reduce((text, [name, value]) => text.replaceAll(`{${name}}`, value), element.dataset[`${key}${count > 1 ? 'Other' : 'One'}`] ?? '');
const when = (instant) => new Date(instant).toLocaleString(document.documentElement.lang, { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });

function run(form) {
  // ── The articles ──
  const rules = () => [...form.querySelectorAll('input[data-rule]')];
  const picked = () => rules().filter((rule) => rule.checked);
  const chips = form.querySelector('[data-rule-chips]');
  const summary = form.querySelector('[data-rules-summary]');
  const details = form.querySelector('[data-rules]');
  const icon = (name) => {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('width', '12');
    svg.setAttribute('height', '12');
    svg.setAttribute('aria-hidden', 'true');
    const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
    use.setAttribute('href', `${document.querySelector('svg.icon use')?.getAttribute('href')?.split('#')[0] ?? ''}#${name}`);
    svg.classList.add('icon');
    svg.append(use);
    return svg;
  };
  const followRules = () => {
    const chosen = picked();
    summary.textContent = chosen.length ? details.dataset.some.replace('{count}', chosen.length) : details.dataset.none;
    chips.replaceChildren(...chosen.map((rule) => {
      const chip = Object.assign(document.createElement('span'), { className: 'selected-rule-chips__chip' });
      chip.append(icon(rule.dataset.ruleIcon), Object.assign(document.createElement('span'), { textContent: rule.dataset.ruleLabel }));
      return chip;
    }));
    const first = rules().find((rule) => !rule.hidden);
    first?.setCustomValidity(chosen.length ? '' : form.dataset.selectRule);
  };
  form.addEventListener('change', ({ target }) => target.matches('input[data-rule]') && followRules());
  followRules();

  // ── The proofs ──
  const box = form.querySelector('[data-evidence]');
  const list = box.querySelector('[data-evidence-list]');
  const row = box.querySelector('template[data-evidence-row]');
  const links = () => [...list.querySelectorAll('input[name="evidenceLinks"]')];
  const followLinks = () => {
    const [first] = links();
    first?.setCustomValidity(links().some((input) => isWeb(input.value)) ? '' : form.dataset.addProof);
  };
  const addLink = (value = '') => {
    const added = row.content.firstElementChild.cloneNode(true);
    added.querySelector('input').value = value;
    list.append(added);
    followLinks();
    return added.querySelector('input');
  };
  /** Adds `urls` after the links already written, the empty ones left out. */
  const addLinks = (urls) => {
    for (const input of links()) if (!input.value.trim()) input.closest('.sc-links__row').remove();
    for (const url of urls) addLink(url);
    if (!links().length) addLink();
    followLinks();
  };
  box.querySelector('[data-adds-link]').addEventListener('click', () => addLink().focus());
  list.addEventListener('input', followLinks);
  list.addEventListener('click', async ({ target }) => {
    const drops = target.closest('[data-drops-link]');
    if (!drops) return;
    const line = drops.closest('.sc-links__row');
    const link = line.querySelector('input').value;
    // A file sent here is deleted with its link: it would take space for nothing.
    const prefix = `${location.origin}/sanction-evidence/`;
    if (link.startsWith(prefix)) await send('DELETE', `${box.dataset.api}/sanctions/evidence-files/${link.slice(prefix.length)}`).catch(() => {});
    if (links().length <= 1) line.querySelector('input').value = '';
    else line.remove();
    followLinks();
  });
  followLinks();

  const file = box.querySelector('[data-evidence-file]');
  const uploads = box.querySelector('[data-uploads]');
  uploads.addEventListener('click', () => file.click());
  file.addEventListener('change', async () => {
    const [picked] = file.files;
    file.value = '';
    if (!picked) return;
    if (picked.size > 10 * 1024 * 1024) return notices.error(box.dataset.tooLarge);
    const label = uploads.querySelector('span');
    const before = label.textContent;
    uploads.disabled = true;
    label.textContent = uploads.dataset.uploading;
    try {
      const data = await new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result).split(',')[1]);
        reader.onerror = reject;
        reader.readAsDataURL(picked);
      });
      if (!data) throw new Error('read');
      const answer = await send('POST', `${box.dataset.api}/sanctions/evidence-files`, { sanctionId: box.dataset.sanction || null, fileName: picked.name, mimeType: picked.type, data });
      if (answer?.id) addLinks([`${location.origin}/sanction-evidence/${answer.id}`]);
    } catch (error) {
      notices.error(error?.message === 'read' ? box.dataset.readError : (typeof error?.reason === 'string' && error.reason) || box.dataset.uploadError);
    } finally {
      uploads.disabled = false;
      label.textContent = before;
    }
  });

  // ── What is sent: the articles as the bot keeps them, the links that are some ──
  form.addEventListener('submit', (event) => {
    followRules();
    followLinks();
    const duration = form.elements.sanctionDurationLabel;
    duration.setCustomValidity(duration.value.trim() ? '' : duration.dataset.message);
    if (!form.reportValidity()) {
      event.preventDefault();
      event.stopImmediatePropagation();
    }
    // Before htmx, which listens to the form too.
  }, { capture: true });
  form.addEventListener('htmx:configRequest', ({ target, detail }) => {
    if (target !== form) return;
    // As the browser reads it: the field has no time zone.
    detail.parameters.incidentAt = new Date(form.elements.incidentAt.value).toISOString();
    detail.parameters.evidenceLinks = links().map((input) => input.value.trim()).filter(isWeb).join('\n');
  });
  form.addEventListener('kotbo:write', ({ detail }) => {
    const [body] = detail.bodies;
    body.brokenRules = JSON.stringify(picked().map((rule) => JSON.parse(rule.dataset.rule)));
    body.evidenceLinks = (body.evidenceLinks ?? []).filter(isWeb);
    body.sanctionDurationLabel = String(body.sanctionDurationLabel ?? '').trim();
    body.detailedReason = String(body.detailedReason ?? '').trim();
  });

  // ── A transcript of a ticket, attached ──
  const transcripts = document.querySelector('[data-transcripts]');
  if (transcripts) {
    const found = transcripts.querySelector('[data-transcripts-list]');
    const search = transcripts.querySelector('[data-transcripts-search]');
    let waiting;
    const load = async () => {
      found.replaceChildren(Object.assign(document.createElement('div'), { className: 'sc-spinner' }));
      const query = new URLSearchParams({ limit: '15' });
      if (search.value.trim()) query.set('q', search.value.trim());
      const answer = await fetch(`${transcripts.dataset.api}/tickets/transcripts?${query}`).then((response) => (response.ok ? response.json() : null)).catch(() => null);
      const items = answer?.transcripts ?? [];
      if (!items.length) {
        found.replaceChildren(Object.assign(document.createElement('p'), { className: 'sc-quiet sc-centered', textContent: transcripts.dataset.empty }));
        return;
      }
      found.replaceChildren(...items.map((item) => {
        const line = Object.assign(document.createElement('div'), { className: 'sc-transcript' });
        const about = document.createElement('div');
        const title = Object.assign(document.createElement('p'), { className: 'sc-strong' });
        title.append(Object.assign(document.createElement('b'), { textContent: '# ' }), item.channelName);
        const meta = Object.assign(document.createElement('p'), { className: 'sc-quiet', textContent: `${transcripts.dataset.generated.replace('{date}', when(item.createdAt))} ` });
        meta.append(Object.assign(document.createElement('code'), { textContent: item.id }));
        about.append(title, meta);
        const attach = Object.assign(document.createElement('button'), { type: 'button', className: 'btn btn-secondary btn-sm', textContent: transcripts.dataset.attach });
        attach.addEventListener('click', () => {
          addLinks([`${location.origin}/transcripts/${item.id}`]);
          transcripts.closest('dialog').close();
        });
        line.append(about, attach);
        return line;
      }));
    };
    search.addEventListener('input', () => {
      clearTimeout(waiting);
      waiting = setTimeout(load, 300);
    });
    // Each opening starts again from the last ones.
    form.addEventListener('click', ({ target }) => {
      if (!target.closest(`[data-opens="${transcripts.closest('dialog').id}"]`)) return;
      search.value = '';
      load();
    });
  }

  // ── Messages of the sanctioned, turned into transcripts ──
  const discord = document.querySelector('[data-discord]');
  if (discord) {
    const part = (name) => discord.querySelector(`[data-discord-${name}]`);
    const steps = ['search', 'messages', 'generating', 'done'];
    const show = (step) => steps.forEach((each) => { part(each).hidden = each !== step; });
    let found = { targetTag: '', channels: [] };
    let chosen = new Map();
    let channel = 'all';
    const target = () => found.targetTag || discord.dataset.target;
    const visible = () => found.channels
      .filter((each) => channel === 'all' || each.channelId === channel)
      .flatMap((each) => each.messages.map((message) => ({ ...message, channelId: each.channelId, channelName: each.channelName })))
      .sort((left, right) => new Date(right.createdAt) - new Date(left.createdAt));
    const isChosen = (message) => chosen.get(message.channelId)?.has(message.id) ?? false;
    const chosenCount = () => [...chosen.values()].reduce((sum, ids) => sum + ids.size, 0);

    const messageOf = (message) => {
      const article = Object.assign(document.createElement('article'), { className: `sc-message${isChosen(message) ? ' is-chosen' : ''}` });
      const box = Object.assign(document.createElement('input'), { type: 'checkbox', checked: isChosen(message) });
      box.setAttribute('aria-label', when(message.createdAt));
      box.addEventListener('change', () => {
        const ids = chosen.get(message.channelId) ?? new Set();
        if (box.checked) ids.add(message.id);
        else ids.delete(message.id);
        chosen.set(message.channelId, ids);
        draw();
      });
      const body = Object.assign(document.createElement('div'), { className: 'sc-message__body' });
      const head = Object.assign(document.createElement('p'), { className: 'sc-message__head' });
      head.append(Object.assign(document.createElement('span'), { className: 'sc-message__channel', textContent: `# ${message.channelName}` }));
      head.append(Object.assign(document.createElement('span'), { className: 'sc-quiet', textContent: `${target()} · ${when(message.createdAt)}` }));
      if (message.deleted) head.append(Object.assign(document.createElement('span'), { className: 'sc-badge sc-badge--error', textContent: discord.dataset.deleted }));
      body.append(head);
      if (message.content) {
        const text = Object.assign(document.createElement('div'), { className: 'sc-message__text' });
        text.append(markdownOf(message.content));
        body.append(text);
      }
      for (const embed of message.embeds ?? []) {
        const card = Object.assign(document.createElement('div'), { className: 'sc-message__embed' });
        if (embed.color) card.dataset.color = embed.color;
        for (const [text, className] of [[embed.authorName, 'sc-quiet'], [embed.title, 'sc-strong'], [embed.description, ''], [embed.footerText, 'sc-quiet']]) {
          if (text) card.append(Object.assign(document.createElement('p'), { className, textContent: text }));
        }
        for (const field of embed.fields ?? []) card.append(Object.assign(document.createElement('p'), { textContent: `${field.name} — ${field.value}` }));
        body.append(card);
      }
      for (const file of message.attachments ?? []) {
        if (file.kind === 'image') body.append(Object.assign(document.createElement('img'), { className: 'sc-message__image', src: file.url, alt: file.name, loading: 'lazy' }));
        else body.append(Object.assign(document.createElement('a'), { className: 'sc-message__file', href: file.url, target: '_blank', rel: 'noopener', textContent: file.name }));
      }
      for (const sticker of message.stickers ?? []) body.append(Object.assign(document.createElement('img'), { className: 'sc-message__sticker', src: sticker.url, alt: sticker.name, loading: 'lazy' }));
      if (!message.content && !message.attachments?.length && !message.embeds?.length && !message.stickers?.length) {
        body.append(Object.assign(document.createElement('p'), { className: 'sc-quiet', textContent: discord.dataset.noText }));
      }
      article.append(box, body);
      return article;
    };

    function draw() {
      const total = found.channels.reduce((sum, each) => sum + each.messages.length, 0);
      part('title').textContent = plural(discord, 'messages', total, { target: target() });
      part('scanned').textContent = plural(discord, 'channels', found.searchedChannelCount ?? 0, { withMessages: found.channels.length });
      part('picked').textContent = plural(discord, 'selected', chosenCount());
      part('none').hidden = total > 0;
      part('found').hidden = total === 0;
      part('none-hint').textContent = plural(discord, 'empty', found.searchedChannelCount ?? 0);
      const channels = [{ channelId: 'all', channelName: discord.dataset.all, messages: { length: total } }, ...found.channels];
      part('channels').replaceChildren(...channels.map((each) => {
        const button = Object.assign(document.createElement('button'), { type: 'button', className: `sc-channel${each.channelId === channel ? ' is-on' : ''}` });
        button.append(Object.assign(document.createElement('span'), { textContent: each.channelId === 'all' ? each.channelName : `# ${each.channelName}` }), Object.assign(document.createElement('span'), { className: 'sc-quiet', textContent: each.messages.length }));
        button.addEventListener('click', () => { channel = each.channelId; draw(); });
        return button;
      }));
      const shown = visible();
      part('shown').textContent = plural(discord, 'displayed', shown.length);
      const allChosen = shown.length > 0 && shown.every(isChosen);
      part('all').textContent = allChosen ? discord.dataset.deselectAll : discord.dataset.selectAll;
      part('list').replaceChildren(...shown.map(messageOf));
      const warnings = [];
      if (found.failedChannelCount) warnings.push(plural(discord, 'failed', found.failedChannelCount));
      if (found.truncatedChannelCount) warnings.push(plural(discord, 'truncated', found.truncatedChannelCount));
      part('warning').hidden = !warnings.length;
      part('warning').textContent = warnings.join(' · ');
      const generate = part('generate');
      generate.disabled = chosenCount() === 0;
      generate.querySelector('span').textContent = discord.dataset.add.replace('{count}', chosenCount());
    }

    part('all').addEventListener('click', () => {
      const shown = visible();
      const allChosen = shown.length > 0 && shown.every(isChosen);
      for (const message of shown) {
        const ids = chosen.get(message.channelId) ?? new Set();
        if (allChosen) ids.delete(message.id);
        else ids.add(message.id);
        chosen.set(message.channelId, ids);
      }
      draw();
    });
    part('back').addEventListener('click', () => show('search'));
    part('search').addEventListener('submit', async (event) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      const limitField = part('search').querySelector('input[type="number"]');
      const limit = Math.min(Math.max(Math.trunc(Number(limitField.value) || 1), 1), 200);
      limitField.value = limit;
      part('searching').hidden = false;
      part('error').hidden = true;
      try {
        const response = await fetch(`${discord.dataset.api}/sanctions/reports/discord-messages?sanctionId=${encodeURIComponent(discord.dataset.sanction)}&limit=${limit}`);
        const answer = await response.json().catch(() => null);
        if (!response.ok) throw new Error(answer?.error || discord.dataset.fetchError);
        found = { targetTag: answer?.targetTag ?? '', channels: answer?.channels ?? [], searchedChannelCount: answer?.searchedChannelCount ?? 0, failedChannelCount: answer?.failedChannelCount ?? 0, truncatedChannelCount: answer?.truncatedChannelCount ?? 0 };
        chosen = new Map();
        channel = 'all';
        draw();
        show('messages');
      } catch (error) {
        part('error').textContent = error.message || discord.dataset.fetchError;
        part('error').hidden = false;
      } finally {
        part('searching').hidden = true;
      }
    });
    part('generate').addEventListener('click', async () => {
      const selections = [...chosen].filter(([, ids]) => ids.size).map(([channelId, ids]) => ({ channelId, messageIds: [...ids] }));
      if (!selections.length) return;
      show('generating');
      const errors = [];
      let results = [];
      try {
        const answer = await send('POST', `${discord.dataset.api}/sanctions/reports/discord-transcripts`, { sanctionId: discord.dataset.sanction, selections });
        results = answer?.results ?? [];
        errors.push(...(answer?.errors ?? []).map(({ error }) => error));
        if (results.length) addLinks(results.map(({ url }) => url));
      } catch ({ reason }) {
        errors.push((typeof reason === 'string' && reason) || discord.dataset.generateError);
      }
      part('summary').hidden = !results.length;
      part('summary').textContent = results.length ? plural(discord, 'added', results.length) : '';
      part('errors').replaceChildren(...errors.map((error) => Object.assign(document.createElement('p'), { className: 'sc-error-box', textContent: error })));
      show('done');
    });
    form.addEventListener('click', ({ target }) => {
      if (!target.closest(`[data-opens="${discord.closest('dialog').id}"]`)) return;
      part('search').querySelector('input[type="number"]').value = 50;
      part('error').hidden = true;
      show('search');
    });
  }
}

const runThoseOf = (part) => part.querySelectorAll('#sc-report-form').forEach(run);
runThoseOf(document);
document.addEventListener('kotbo:added', ({ target }) => runThoseOf(target));
