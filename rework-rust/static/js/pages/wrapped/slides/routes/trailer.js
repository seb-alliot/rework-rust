// The slides that present the Wrapped.
import { html, told } from 'kotbo/wrapped-texts';
import { RELEASES } from 'kotbo/wrapped-stories';
import { lead, sub, kick, actButton, hero } from './pieces.js';

// ---- Kotbo's year: what its devices show is drawn, not captured ----
const headed = (kicker, title, words) => html`${kick(told(kicker))}${hero(told(title), { mode: 'w' })}${lead(told(words), 2)}`;
const device = (kind, tilt, content, where = '') => html`<div class="r devw ${where}" data-style="--d:3"><div class="dev ${kind}" data-style="${tilt ? `--rot:${tilt}deg` : ''}">${content}</div></div>`;
const phone = (tilt, content, where) => device('phone', tilt, html`<div class="scr"><div class="mk">${content}</div></div>`, where);
const switched = (name) => html`<div class="mk-row"><span>${name}</span><i class="mk-sw on"></i></div>`;

export const TRAILER = {
  hook: () => html`
    ${hero(told('wr_k_hook_1'), { mode: 'w' })}
    ${hero(RELEASES.length, { unit: told('wr_k_hook_2'), d: 2 })}
    ${hero(told('wr_k_hook_3'), { d: 3, mode: 'w' })}
    <img class="fiche r" data-style="--d:4" src="/wrapped-releases/10.1.webp" alt="Kotbo 10.1" width="1230" height="1100">`,

  shield: () => html`
    ${headed('wr_k_shield_kick', 'wr_k_shield_hero', 'wr_k_shield_lead')}
    ${phone(-6, html`<p class="mk-k">Anti-raid</p><p class="mk-t">${told('wr_k_mk_alert')}</p>
      <div class="mk-seg"><span>Normal</span><span>Vigilance</span><span class="on">Raid</span></div>
      ${['Shield', 'Kotbo Vision', 'Captcha'].map(switched)}<p class="mk-cmd">/shield</p>`, 'e')}`,

  site: (_, { guild }) => html`
    ${headed('wr_k_site_kick', 'wr_k_site_hero', 'wr_k_site_lead')}
    ${phone(5, html`<p class="mk-t">${guild?.name ?? 'Kotbo'}</p>
      <div class="mk-blk"><b>${told('wr_k_mk_rules')}</b><b>${told('wr_k_mk_events')}</b><b>${told('wr_k_mk_join')}</b></div><div class="mk-drag">+</div>`)}`,

  ident: (_, { guild }) => html`
    ${headed('wr_k_ident_kick', 'wr_k_ident_hero', 'wr_k_ident_lead')}
    <div class="ba r" data-style="--d:3">
      <div><span class="ba-l">${told('wr_k_before')}</span><div class="ba-row"><span class="pic">K</span><b>Kotbo</b><i>APP</i></div></div>
      <div><span class="ba-l">${told('wr_k_after')}</span><div class="ba-row on"><span class="pic">${(guild?.name ?? 'N').slice(0, 1)}</span><b>${guild?.name ?? 'Bot'}</b><i>APP</i></div></div>
    </div>`,

  tickets: () => html`
    ${headed('wr_k_tickets_kick', 'wr_k_tickets_hero', 'wr_k_tickets_lead')}
    ${phone(-5, html`<p class="mk-k">kotbo.fr</p><p class="mk-t">${told('wr_k_mk_ticket')}</p><div class="mk-field">E-mail<span>${told('wr_k_mk_email')}</span></div><span class="mk-btn">OK</span>`, 'e sm')}`,

  dash: () => html`
    ${headed('wr_k_dash_kick', 'wr_k_dash_hero', 'wr_k_dash_lead')}
    ${device('laptop', 0, html`<div class="scr" role="img" aria-label="${told('wr_k_alt_accueil')}">
      <div class="dash"><i></i><div><b>Tickets</b><b>${told('wr_k_mk_sanctions')}</b><b>${told('wr_k_mk_absences')}</b><b>${told('wr_k_mk_meetings')}</b></div></div>
    </div>`, 'wide')}`,

  tournaments: (_, { guild }) => html`
    ${headed('wr_k_tour_kick', 'wr_k_tour_hero', 'wr_k_tour_lead')}
    ${phone(5, html`<p class="mk-k">${told('wr_k_mk_final')}</p><p class="mk-t">${guild?.name ?? 'Kotbo'}</p>
      <div class="mk-row"><span>Nova</span><span>2</span></div><div class="mk-row"><span>Orion</span><span>1</span></div><span class="mk-btn">${told('wr_k_mk_join')}</span>`, 'e sm')}`,

  end: () => html`
    ${headed('wr_k_end_kick', 'wr_k_end_hero', 'wr_k_end_lead')}
    ${sub(told('wr_k_end_plus'), 3)}
    <div class="ctas r" data-style="--d:4">
      ${actButton('add', told('wr_k_cta_add'))}${actButton('news', told('wr_k_cta_news'), 'secondary')}${actButton('share', told('wr_share'), 'secondary')}
    </div>`,
};
