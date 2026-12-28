// What each module of the bot sets on its block of the page.
import { SITE_KEY_STAT_METRICS, SITE_LEADERBOARD_VARIANTS } from 'kotbo/site';
import { button, check, field, h, icon } from '../dom.js';
import { MODULE_ICONS, keyStatLabel, leaderboardVariantLabel } from '../module_names.js';
import { m } from '../texts.js';
import { changed, select, typed, typedItem } from './controls.js';

const WITH_LIMIT = ['leaderboard', 'clans', 'news', 'events', 'giveaways', 'seasons', 'marketplace', 'starboard', 'birthdays', 'suggestions', 'blogList', 'channelFeed', 'voteLeaderboard', 'changelog'];
const WITH_LAYOUT = ['news', 'events', 'blogList'];

function toggleIn(list, id) {
  const current = Array.isArray(list) ? list : [];
  return current.includes(id) ? current.filter((each) => each !== id) : [...current, id];
}

/**
 * The fields of the module `key`, which write in `config`; `draw()` once their number
 * changes.
 */
export function moduleFields(key, config, { catalog, pages }, draw) {
  const items = () => (Array.isArray(config.items) ? config.items : []);
  const block = catalog?.blocks.find((each) => each.key === key);
  const fields = [h('div', { class: 'cfg-head' }, icon(MODULE_ICONS[key], 22), block?.available === false && h('span', { class: 'cfg-warning' }, m.ste_block_unavailable()))];

  if (key === 'leaderboard') {
    fields.push(field(m.ste_cfg_variant(), (id) => select(config, 'variant', SITE_LEADERBOARD_VARIANTS.map((variant) => [variant, leaderboardVariantLabel(variant)]), { id })));
  }
  if (key === 'clans') {
    fields.push(field(m.ste_cfg_variant(), (id) => select(config, 'variant', [['leveling', m.ste_variant_clans_leveling()], ['rpg', m.ste_variant_clans_rpg()]], { id })));
  }
  if (WITH_LIMIT.includes(key)) {
    fields.push(field(m.ste_cfg_limit(), (id) => h('input', { class: 'input cfg-number', id, type: 'number', min: '1', max: '100', value: config.limit ?? '', oninput: ({ currentTarget }) => (config.limit = currentTarget.value === '' ? null : Number(currentTarget.value)) })));
  }
  if (WITH_LAYOUT.includes(key)) {
    fields.push(field(m.ste_cfg_layout(), (id) => select(config, 'layout', [['cards', m.ste_layout_cards()], ['list', m.ste_layout_list()]], { id })));
  }
  if (key === 'giveaways') {
    fields.push(field(m.ste_cfg_filter(), (id) => select(config, 'filter', [['active', m.ste_filter_active()], ['ended', m.ste_filter_ended()], ['all', m.ste_filter_all()]], { id })));
  }
  if (key === 'suggestions') {
    fields.push(field(m.ste_cfg_filter(), (id) => select(config, 'filter', [['open', m.ste_filter_open()], ['accepted', m.ste_filter_accepted()], ['all', m.ste_filter_all()]], { id })));
    fields.push(check(m.ste_cfg_allow_submit(), config.allowSubmit !== false, (checked) => (config.allowSubmit = checked)));
  }
  if (key === 'blogList') {
    fields.push(field(m.ste_cfg_tag(), (id, describedBy) => typed(config, 'tag', { id, describedBy, maxlength: '40' }), { hint: m.ste_cfg_tag_hint() }));
  }
  if (key === 'staff') {
    fields.push(field(m.ste_cfg_layout(), (id) => select(config, 'layout', [['grid', m.ste_layout_grid()], ['org', m.ste_layout_org()]], { id })));
    fields.push(h('fieldset', { class: 'cfg-set' },
      h('legend', {}, m.ste_cfg_hierarchies()),
      h('p', { class: 'cfg-hint' }, m.ste_cfg_hierarchies_hint()),
      (catalog?.hierarchies ?? []).map((hierarchy) => check(`${hierarchy.icon ?? ''} ${hierarchy.name}`, (config.hierarchyIds ?? []).includes(hierarchy.id), () => (config.hierarchyIds = toggleIn(config.hierarchyIds, hierarchy.id))))));
  }
  if (key === 'form') {
    fields.push(field(m.ste_cfg_form(), (id) => select(config, 'formId', [['', '—'], ...(catalog?.forms ?? []).map((each) => [each.id, each.name])], { id })));
  }
  if (key === 'tournament') {
    fields.push(field(m.ste_cfg_tournament(), (id, describedBy) => select(config, 'tournamentId', [['', m.ste_sum_tournament_latest()], ...(catalog?.tournaments ?? []).map((each) => [each.id, each.title])], { id, describedBy }), { hint: m.ste_cfg_tournament_hint() }));
  }
  if (key === 'recruitment') {
    fields.push(h('fieldset', { class: 'cfg-set' },
      h('legend', {}, m.ste_cfg_recruitment_forms()),
      h('p', { class: 'cfg-hint' }, m.ste_cfg_recruitment_hint()),
      (catalog?.forms ?? []).filter((each) => each.isRecruitment).map((each) => check(each.name, (config.formIds ?? []).includes(each.id), () => (config.formIds = toggleIn(config.formIds, each.id))))));
  }
  if (key === 'channelFeed') {
    fields.push(field(m.ste_cfg_channel(), (id, describedBy) => select(config, 'channelId', [['', '—'], ...(catalog?.channels ?? []).filter((channel) => channel.public).map((channel) => [channel.id, `#${channel.name}`])], { id, describedBy }), { hint: m.ste_cfg_channel_hint() }));
  }
  if (key === 'join') {
    fields.push(field(m.ste_cfg_button_label(), (id, describedBy) => typed(config, 'label', { id, describedBy, maxlength: '60' }), { hint: m.ste_cfg_join_hint() }));
  }
  if (key === 'wikiIndex') {
    fields.push(field(m.ste_cfg_wiki_root(), (id) => select(config, 'parentId', [['', m.ste_cfg_wiki_root_all()], ...pages.filter((page) => page.kind === 'WIKI').map((page) => [page.id, page.title])], { id })));
  }
  if (key === 'keyStats') {
    const set = (index, patch) => (config.items = changed(items(), index, patch));
    fields.push(h('div', { class: 'cfg-rows' },
      items().map((item, index) => h('div', { class: 'cfg-row cfg-row--line' },
        h('select', { class: 'input cfg-metric', 'aria-label': m.ste_cfg_metric(), value: item.metric, onchange: ({ currentTarget }) => {
          set(index, { metric: currentTarget.value });
          draw();
        } }, SITE_KEY_STAT_METRICS.map((metric) => h('option', { value: metric }, keyStatLabel(metric)))),
        typedItem(item.label, m.ste_cfg_stat_label(), (value) => set(index, { label: value }), { class: 'input cfg-grows', maxlength: '40', placeholder: item.metric === 'custom' ? m.ste_cfg_stat_label() : keyStatLabel(item.metric) }),
        item.metric === 'custom' && typedItem(item.value, m.ste_cfg_stat_value(), (value) => set(index, { value }), { class: 'input cfg-short', maxlength: '20' }),
        button(m.common_delete(), { variant: 'ghost', glyph: 'trash', iconOnly: true, onclick: () => {
          config.items = items().filter((_, at) => at !== index);
          draw();
        } }))),
      items().length < 6 && button(m.ste_cfg_stat_add(), { glyph: 'plus', onclick: () => {
        config.items = [...items(), { metric: 'members', label: '', value: '' }];
        draw();
      } })));
  }
  if (key === 'partners') {
    const set = (index, patch) => (config.items = changed(items(), index, patch));
    fields.push(h('div', { class: 'cfg-rows' },
      items().map((partner, index) => h('div', { class: 'cfg-row cfg-row--stack' },
        h('div', { class: 'cfg-line' },
          typedItem(partner.name, m.ste_partner_name(), (value) => set(index, { name: value }), { class: 'input cfg-grows', maxlength: '80' }),
          button(m.common_delete(), { variant: 'ghost', glyph: 'trash', iconOnly: true, onclick: () => {
            config.items = items().filter((_, at) => at !== index);
            draw();
          } })),
        typedItem(partner.description, m.ste_partner_desc(), (value) => set(index, { description: value }), { maxlength: '400' }),
        h('div', { class: 'cfg-line' },
          typedItem(partner.url, m.ste_partner_url(), (value) => set(index, { url: value }), { class: 'input cfg-grows', type: 'url' }),
          typedItem(partner.logoUrl, m.ste_partner_logo(), (value) => set(index, { logoUrl: value }), { class: 'input cfg-grows', type: 'url' })))),
      button(m.ste_partner_add(), { glyph: 'plus', onclick: () => {
        config.items = [...items(), { name: '', description: '', url: '', logoUrl: '' }];
        draw();
      } })));
  }
  return fields;
}
