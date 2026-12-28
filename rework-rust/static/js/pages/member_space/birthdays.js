// The birthdays of the member, in their space: one a server.
import { filled, made } from 'kotbo/public-look';
import { read } from 'kotbo/read';
import { send } from 'kotbo/send';
import { LANGUAGE } from './page_parts.js';

const BIRTHDAYS = '/api/user/me/birthdays';
const monthName = new Intl.DateTimeFormat(LANGUAGE, { month: 'long', timeZone: 'UTC' });
/** 2000 has a February 29. */
const daysIn = (month) => (month ? new Date(Date.UTC(2000, Number(month), 0)).getUTCDate() : 31);
const optionsOf = (select, labels) => select.replaceChildren(
  select.options[0],
  ...labels.map((label, place) => made('option', { value: String(place + 1) }, String(label))),
);

export function showBirthdays({ said, one, copyOf, say }) {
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

  async function load() {
    const { guilds } = await read(BIRTHDAYS);
    if (!guilds.length) return;
    one('birthdays').querySelector('.list-group__rows').replaceChildren(...guilds.map(birthdayRow));
    one('birthdays').hidden = false;
  }

  return load();
}
