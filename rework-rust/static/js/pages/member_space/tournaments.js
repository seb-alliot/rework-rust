// The tournaments of the member, in their space: by server, with how they went.
import { filled } from 'kotbo/public-look';
import { read } from 'kotbo/read';
import { LANGUAGE } from './page_parts.js';

const mediumDate = new Intl.DateTimeFormat(LANGUAGE, { dateStyle: 'medium' });

export function showTournaments({ said, one, copyOf }) {
  function resultOf(entry) {
    const isWaiting = entry.status === 'REGISTRATION';
    const standing = isWaiting ? said.me_trn_registered
      : entry.placement === null ? said.me_trn_in_play : filled(said.me_trn_placement, { place: entry.placement });
    const record = isWaiting ? '' : filled(said.me_trn_record, { wins: entry.wins, losses: entry.losses });
    const date = entry.date ? mediumDate.format(new Date(entry.date)) : '';
    return [standing, record, date].filter(Boolean).join(' · ');
  }

  async function load() {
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

  return load();
}
