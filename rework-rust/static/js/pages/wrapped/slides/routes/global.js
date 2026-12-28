// The slides of all the servers.
import { archetypeArt } from 'kotbo/wrapped-art';
import { archetypeLabel, archetypePhrase, html, number, told } from 'kotbo/wrapped-texts';
import { lead, sub, hero, fill, stack } from './pieces.js';

// ---- All the servers of the member ----
export const GLOBAL = {
  servers: (d) => html`
    ${lead(told('wr_g_servers_lead'))}
    ${hero(d.count, { unit: told('wr_g_servers_unit') })}
    ${fill(d.guilds.slice(0, 5).map((guild) => ({ label: guild.name, value: guild.messages })), 2)}`,

  totals: (d) => html`
    ${lead(told('wr_g_totals_lead'))}
    ${stack([
      { big: number(d.messages), title: told('wr_g_totals_messages') },
      { big: `${number(Math.round(d.voiceHours))} h`, title: told('wr_g_totals_voice') },
      { big: number(d.activeDays), title: told('wr_g_totals_days') },
      { big: number(d.reactionsGiven), title: told('wr_g_totals_reactions') },
    ])}`,

  topServer: (d) => html`
    ${lead(told('wr_g_top_lead'))}
    ${hero(d.name, { mode: 'w' })}
    ${lead(told('wr_g_top_after', { n: number(d.messages), pct: d.percent }), 3)}`,

  personality: ({ archetype }) => html`
    ${lead(told('wr_g_pers_lead'))}
    <div class="r tw" data-style="--d:1;--w:100%"><img class="tilt" data-style="--rot:3deg" src="${archetypeArt(archetype.id)}" alt="${archetypeLabel(archetype.id)}"></div>
    ${hero(archetypeLabel(archetype.id), { d: 2, mode: 'w' })}
    ${sub(archetypePhrase(archetype.id, false), 3)}`,
};
