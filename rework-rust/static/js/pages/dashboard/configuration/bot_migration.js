// `pages/dashboard/configuration/bot_migration.html`: the count on the button
// that applies the ticked proposals, what was applied, and the import of
// another bot's export: its ids, read by the bot, each given to a setting.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const reasonOf = (error) => error?.explained || error?.reason || '';

// ── What is applied ─────────────────────────────────────────────────────────

const form = document.getElementById('mg-apply');
const apply = document.querySelector('[data-applies]');
if (form && apply) {
  const label = apply.querySelector('span');
  const count = () => form.querySelectorAll('input[name="keys"]:checked').length;
  const show = () => {
    const ticked = count();
    label.textContent = ticked > 0 ? fill(apply.dataset.countLabel, { count: ticked }) : apply.dataset.label;
    apply.disabled = ticked === 0;
  };
  form.addEventListener('change', show);
  show();
  // declared_actions turns the button on again after a refusal.
  form.addEventListener('kotbo:written', ({ detail }) => {
    const applied = detail.answer?.applied?.length ?? 0;
    const skipped = detail.answer?.skipped?.length ?? 0;
    if (skipped > 0) notices.warning(fill(form.dataset.appliedPartial, { applied, skipped }));
    else notices.success(fill(form.dataset.applied, { applied }));
  });
}

// ── Import of an export ─────────────────────────────────────────────────────

const importing = document.querySelector('[data-imports]');
if (importing) {
  const texts = importing.dataset;
  const file = importing.querySelector('input[type="file"]');
  const list = importing.querySelector('.mg-candidates');
  const saving = importing.querySelector('.mg-import__save');
  const save = saving.querySelector('[data-assigns]');
  const labels = Object.fromEntries(JSON.parse(document.getElementById('mg-settings').textContent).map(({ id, label }) => [id, label]));

  const chosen = () => [...list.querySelectorAll('select')].filter(({ value }) => value);
  const update = () => { save.disabled = chosen().length === 0; };

  const show = (candidates, settings) => {
    // A channel quoted ten times in the export isn't worth ten lines.
    const unique = candidates.filter((one, index) => candidates.findIndex((other) => other.value === one.value) === index);
    list.replaceChildren(...unique.map((candidate) => {
      const row = document.createElement('div');
      row.className = 'mg-candidate';
      const names = document.createElement('div');
      names.className = 'mg-candidate__names';
      const name = document.createElement('p');
      name.className = 'mg-candidate__name';
      name.textContent = `${candidate.kind === 'channel' ? '#' : '@'}${candidate.name}`;
      const path = document.createElement('p');
      path.className = 'mg-candidate__path';
      path.textContent = candidate.path;
      names.append(name, path);
      const select = document.createElement('select');
      select.className = 'input mg-candidate__select';
      select.dataset.value = candidate.value;
      select.setAttribute('aria-label', fill(texts.targetFor, { name: candidate.name }));
      select.append(new Option(texts.unused, ''), ...settings.map((setting) => new Option(labels[setting] ?? setting, setting)));
      row.append(names, select);
      return row;
    }));
    list.hidden = unique.length === 0;
    saving.hidden = unique.length === 0;
    update();
  };

  list.addEventListener('change', update);

  file.addEventListener('change', async () => {
    const picked = file.files?.[0];
    if (!picked) return;
    file.disabled = true;
    try {
      let parsed;
      try {
        parsed = JSON.parse(await picked.text());
      } catch {
        notices.error(texts.invalid);
        return;
      }
      const answer = await send('POST', `${texts.imports}/inspect`, { export: parsed });
      const candidates = answer?.candidates ?? [];
      show(candidates, answer?.settings ?? []);
      if (candidates.length === 0) notices.info(texts.noIds);
    } catch (error) {
      notices.error(reasonOf(error) || texts.readFailed);
    } finally {
      file.disabled = false;
    }
  });

  // `setting` is the name of the setting and `value` the id: Svelte sent them
  // the other way round, and the bot refused every association. Two ids given
  // to the same setting keep the last one, as the bot would.
  save.addEventListener('click', async () => {
    const assignments = Object.entries(Object.fromEntries(chosen().map(({ value, dataset }) => [value, dataset.value])))
      .map(([setting, value]) => ({ setting, value }));
    if (assignments.length === 0) return;
    save.disabled = true;
    try {
      await send('POST', `${texts.imports}/assign`, { assignments });
      notices.success(fill(texts.matched, { count: assignments.length }));
      location.reload();
    } catch (error) {
      notices.error(reasonOf(error) || texts.matchFailed);
      update();
    }
  });
}
