// The settings of a node of the page, as `NodeConfigModal.svelte`: a module's
// block, a button, a video, an image, the table of contents, a banner, a
// gallery, a testimonial, a cell of a grid. The values go through the same
// normalization as the server's before they are given back to the editor.
import { onPage } from 'kotbo/page';
import { normalizeModuleConfig, parseSiteVideo, SITE_KEY_STAT_METRICS, SITE_LEADERBOARD_VARIANTS, SITE_SECTION_LIMITS } from 'kotbo/site';
import { button, check, describe, field, h, icon } from './dom.js';
import { keyStatLabel, leaderboardVariantLabel, moduleDescription, moduleLabel, MODULE_ICONS } from './site_blocks.js';
import { m } from './texts.js';

const WITH_LIMIT = ['leaderboard', 'clans', 'news', 'events', 'giveaways', 'seasons', 'marketplace', 'starboard', 'birthdays', 'suggestions', 'blogList', 'channelFeed', 'voteLeaderboard', 'changelog'];
const WITH_LAYOUT = ['news', 'events', 'blogList'];

/**
 * Opens the settings of `asked` (`{type, pos, attrs}`). `onSave(pos, attrs)`
 * once saved; `pickAsset(picked)` opens the library of images; `onClose()` in
 * any case.
 */
export let openNodeSettings;

onPage('#spe-node-settings', (dialog) => {
  const form = dialog.querySelector('form');
  const body = dialog.querySelector('[data-node-settings-body]');
  const title = dialog.querySelector('.modal__title');

  let request = null;
  let context = null;
  let attrs = {};
  let config = {};
  let videoUrl = '';
  let linkMode = 'page';
  let error = '';

  const moduleKey = () => (request?.type === 'module' ? String(attrs.module) : '');

  function videoLink(provider, id) {
    if (provider === 'twitch') return id.startsWith('v') ? `https://www.twitch.tv/videos/${id.slice(1)}` : `https://www.twitch.tv/${id}`;
    if (provider === 'vimeo') return `https://vimeo.com/${id}`;
    return `https://www.youtube.com/watch?v=${id}`;
  }

  function pageHref(page) {
    if (page.kind === 'WIKI') return `/~/wiki/${page.slug}`;
    if (page.kind === 'BLOG') return `/~/blog/${page.slug}`;
    return `/~/${page.slug}`;
  }

  function toggleIn(list, id) {
    const current = Array.isArray(list) ? list : [];
    return current.includes(id) ? current.filter((each) => each !== id) : [...current, id];
  }

  const partners = () => (Array.isArray(config.items) ? config.items : []);
  const keyStats = () => (Array.isArray(config.items) ? config.items : []);
  const galleryImages = () => (Array.isArray(attrs.images) ? attrs.images : []);
  const changed = (list, index, patch) => list.map((each, at) => (at === index ? { ...each, ...patch } : each));

  function moveGalleryImage(index, delta) {
    const list = [...galleryImages()];
    const target = index + delta;
    if (target < 0 || target >= list.length) return;
    [list[index], list[target]] = [list[target], list[index]];
    attrs.images = list;
    draw();
  }

  function addGalleryImage() {
    context.pickAsset((src) => {
      if (galleryImages().length >= SITE_SECTION_LIMITS.galleryImages) return;
      attrs.images = [...galleryImages(), { src, alt: '', caption: '' }];
      draw();
    });
  }

  // ─── Controls bound to `attrs` or `config` ───────────────────────────────────

  /** A select on `holder[name]`; an unset value takes the first option, as Svelte's `bind:value`. */
  function select(holder, name, options, { id, describedBy, numeric = false, redraws = false, disabled = false } = {}) {
    const read = (value) => (numeric ? Number(value) : value);
    const element = h('select', {
      class: 'input',
      id,
      'aria-describedby': describedBy,
      disabled,
      value: holder[name] === undefined || holder[name] === null ? undefined : String(holder[name]),
      onchange: ({ currentTarget }) => {
        holder[name] = read(currentTarget.value);
        if (redraws) draw();
      },
    }, options.map(([value, label]) => h('option', { value: String(value) }, label)));
    if (holder[name] === undefined) holder[name] = read(element.value);
    return element;
  }

  /** A text input on `holder[name]`. */
  function typed(holder, name, { id, describedBy, ...props } = {}) {
    return h('input', { class: 'input', id, 'aria-describedby': describedBy, value: holder[name] ?? '', oninput: ({ currentTarget }) => (holder[name] = currentTarget.value), ...props });
  }

  /** The same on an item of a list, written back by `set(patch)`. */
  const typedItem = (value, label, set, props = {}) => h('input', { class: 'input', 'aria-label': label, placeholder: label, value: value ?? '', oninput: ({ currentTarget }) => set(currentTarget.value), ...props });

  function imageChoice(name, thumbClass, label, describedBy) {
    return h('div', { class: 'cfg-image', role: 'group', 'aria-label': label, 'aria-describedby': describedBy },
      attrs[name] && h('img', { class: `cfg-thumb ${thumbClass}`, src: String(attrs[name]), alt: '' }),
      button(m.ste_cfg_image_choose(), { glyph: 'image', onclick: () => context.pickAsset((src) => {
        attrs[name] = src;
        draw();
      }) }),
      attrs[name] && button(m.ste_cover_remove(), { variant: 'ghost', onclick: () => {
        attrs[name] = '';
        draw();
      } }));
  }

  // ─── What each kind of node sets ─────────────────────────────────────────────

  function moduleFields(key) {
    const { catalog, pages } = context;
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
      const set = (index, patch) => (config.items = changed(keyStats(), index, patch));
      fields.push(h('div', { class: 'cfg-rows' },
        keyStats().map((item, index) => h('div', { class: 'cfg-row cfg-row--line' },
          h('select', { class: 'input cfg-metric', 'aria-label': m.ste_cfg_metric(), value: item.metric, onchange: ({ currentTarget }) => {
            set(index, { metric: currentTarget.value });
            draw();
          } }, SITE_KEY_STAT_METRICS.map((metric) => h('option', { value: metric }, keyStatLabel(metric)))),
          typedItem(item.label, m.ste_cfg_stat_label(), (value) => set(index, { label: value }), { class: 'input cfg-grows', maxlength: '40', placeholder: item.metric === 'custom' ? m.ste_cfg_stat_label() : keyStatLabel(item.metric) }),
          item.metric === 'custom' && typedItem(item.value, m.ste_cfg_stat_value(), (value) => set(index, { value }), { class: 'input cfg-short', maxlength: '20' }),
          button(m.common_delete(), { variant: 'ghost', glyph: 'trash', iconOnly: true, onclick: () => {
            config.items = keyStats().filter((_, at) => at !== index);
            draw();
          } }))),
        keyStats().length < 6 && button(m.ste_cfg_stat_add(), { glyph: 'plus', onclick: () => {
          config.items = [...keyStats(), { metric: 'members', label: '', value: '' }];
          draw();
        } })));
    }
    if (key === 'partners') {
      const set = (index, patch) => (config.items = changed(partners(), index, patch));
      fields.push(h('div', { class: 'cfg-rows' },
        partners().map((partner, index) => h('div', { class: 'cfg-row cfg-row--stack' },
          h('div', { class: 'cfg-line' },
            typedItem(partner.name, m.ste_partner_name(), (value) => set(index, { name: value }), { class: 'input cfg-grows', maxlength: '80' }),
            button(m.common_delete(), { variant: 'ghost', glyph: 'trash', iconOnly: true, onclick: () => {
              config.items = partners().filter((_, at) => at !== index);
              draw();
            } })),
          typedItem(partner.description, m.ste_partner_desc(), (value) => set(index, { description: value }), { maxlength: '400' }),
          h('div', { class: 'cfg-line' },
            typedItem(partner.url, m.ste_partner_url(), (value) => set(index, { url: value }), { class: 'input cfg-grows', type: 'url' }),
            typedItem(partner.logoUrl, m.ste_partner_logo(), (value) => set(index, { logoUrl: value }), { class: 'input cfg-grows', type: 'url' })))),
        button(m.ste_partner_add(), { glyph: 'plus', onclick: () => {
          config.items = [...partners(), { name: '', description: '', url: '', logoUrl: '' }];
          draw();
        } })));
    }
    return fields;
  }

  function buttonFields() {
    const linkable = context.pages.filter((page) => page.publishedAt || page.hasUnpublishedChanges);
    const mode = (value, label) => button(label, { variant: linkMode === value ? 'primary' : 'ghost', onclick: () => {
      linkMode = value;
      draw();
    } });
    return [
      field(m.ste_cfg_button_label(), (id) => typed(attrs, 'label', { id, maxlength: '80' }), { required: true }),
      h('div', { class: 'cfg-line' }, mode('page', m.ste_link_page()), mode('url', m.ste_link_url())),
      linkMode === 'page'
        ? field(m.ste_link_page(), (id) => h('select', { class: 'input', id, value: attrs.href, onchange: ({ currentTarget }) => (attrs.href = currentTarget.value) },
          [['/~/', m.ste_link_home()], ['/~/wiki', m.ste_link_wiki()], ['/~/blog', m.ste_link_blog()], ...linkable.map((page) => [pageHref(page), page.title])].map(([value, label]) => h('option', { value }, label))))
        : field(m.ste_link_url(), (id) => typed(attrs, 'href', { id, type: 'url', placeholder: 'https://' })),
      h('div', { class: 'cfg-pair' },
        field(m.ste_cfg_style(), (id) => select(attrs, 'variant', [['primary', m.ste_btn_primary()], ['secondary', m.ste_btn_secondary()], ['ghost', m.ste_btn_ghost()]], { id })),
        field(m.ste_cfg_align(), (id) => select(attrs, 'align', [['left', m.ste_align_left()], ['center', m.ste_align_center()], ['right', m.ste_align_right()]], { id }))),
    ];
  }

  function galleryFields() {
    const set = (index, patch) => (attrs.images = changed(galleryImages(), index, patch));
    const images = galleryImages();
    return [
      h('div', { class: 'cfg-pair' },
        field(m.ste_cfg_layout(), (id) => select(attrs, 'layout', [['grid', m.ste_layout_grid()], ['carousel', m.ste_layout_carousel()]], { id, redraws: true })),
        attrs.layout !== 'carousel' && field(m.ste_cfg_columns(), (id) => select(attrs, 'columns', [2, 3, 4].map((count) => [count, String(count)]), { id, numeric: true }))),
      h('div', { class: 'cfg-rows' },
        images.map((image, index) => h('div', { class: 'cfg-row cfg-row--image' },
          h('img', { class: 'cfg-thumb', src: image.src, alt: '' }),
          h('div', { class: 'cfg-grows cfg-stack' },
            typedItem(image.alt, m.ste_alt_text(), (value) => set(index, { alt: value }), { maxlength: '300' }),
            typedItem(image.caption, m.ste_caption(), (value) => set(index, { caption: value }), { maxlength: '300' })),
          h('div', { class: 'cfg-moves' },
            button(m.ste_move_up(), { variant: 'ghost', glyph: 'arrow-up', iconOnly: true, onclick: () => moveGalleryImage(index, -1) }),
            button(m.ste_move_down(), { variant: 'ghost', glyph: 'arrow-down', iconOnly: true, onclick: () => moveGalleryImage(index, 1) }),
            button(m.common_delete(), { variant: 'ghost', glyph: 'trash', iconOnly: true, onclick: () => {
              attrs.images = galleryImages().filter((_, at) => at !== index);
              draw();
            } })))),
        images.length === 0 && h('p', { class: 'spe-muted' }, m.ste_gallery_empty()),
        images.length < SITE_SECTION_LIMITS.galleryImages && button(m.ste_gallery_add(), { glyph: 'plus', onclick: addGalleryImage })),
    ];
  }

  function fields() {
    const key = moduleKey();
    if (request.type === 'module' && key) return moduleFields(key);
    switch (request.type) {
      case 'button':
        return buttonFields();
      case 'video':
        return [
          field(m.ste_video_url(), (id, describedBy) => h('input', { class: 'input', id, 'aria-describedby': describedBy, type: 'url', value: videoUrl, placeholder: 'https://www.youtube.com/watch?v=…', oninput: ({ currentTarget }) => (videoUrl = currentTarget.value) }), { hint: m.ste_video_url_hint(), required: true }),
          field(m.ste_caption(), (id) => typed(attrs, 'caption', { id, maxlength: '300' })),
        ];
      case 'image':
        return [field(m.ste_alt_text(), (id, describedBy) => typed(attrs, 'alt', { id, describedBy, maxlength: '300' }), { hint: m.ste_alt_text_hint() })];
      case 'toc':
        return [field(m.ste_toc_depth(), (id) => select(attrs, 'maxLevel', [[2, 'H2'], [3, 'H2 – H3'], [4, 'H2 – H4']], { id, numeric: true }))];
      case 'banner':
        return [
          // A group of buttons, not a control: the field's label doesn't aim at it, it is named here.
          field(m.ste_cfg_image(), (_id, describedBy) => imageChoice('image', 'cfg-thumb-wide', m.ste_cfg_image(), describedBy), { hint: m.ste_cfg_banner_image_hint() }),
          h('div', { class: 'cfg-pair' },
            field(m.ste_cfg_tone(), (id) => select(attrs, 'tone', [['surface', m.ste_tone_surface()], ['accent', m.ste_tone_accent()], ['dark', m.ste_tone_dark()]], { id, disabled: Boolean(attrs.image) })),
            field(m.ste_cfg_align(), (id) => select(attrs, 'align', [['center', m.ste_align_center()], ['left', m.ste_align_left()]], { id }))),
          check(m.ste_cfg_tall(), attrs.tall === true, (checked) => (attrs.tall = checked)),
        ];
      case 'gallery':
        return galleryFields();
      case 'testimonial':
        return [
          h('div', { class: 'cfg-pair' },
            field(m.ste_testimonial_name(), (id) => typed(attrs, 'name', { id, maxlength: '80' })),
            field(m.ste_testimonial_role(), (id) => typed(attrs, 'role', { id, maxlength: '80' }))),
          field(m.ste_testimonial_avatar(), () => imageChoice('avatar', 'cfg-thumb-round', m.ste_testimonial_avatar())),
        ];
      case 'gridCell':
        return [
          h('div', { class: 'cfg-pair' },
            field(m.ste_cell_span(), (id) => select(attrs, 'span', [1, 2, 3, 4].map((count) => [count, String(count)]), { id, numeric: true })),
            field(m.ste_cell_rows(), (id) => select(attrs, 'rowSpan', [1, 2, 3].map((count) => [count, String(count)]), { id, numeric: true }))),
          check(m.ste_cell_surface(), attrs.surface !== false, (checked) => (attrs.surface = checked)),
        ];
      default:
        return [];
    }
  }

  function titleOf() {
    const key = moduleKey();
    if (request.type === 'module' && key) return moduleLabel(key);
    const titles = {
      button: () => m.ste_item_button(),
      video: () => m.ste_item_video(),
      image: () => m.ste_item_image(),
      toc: () => m.ste_item_toc(),
      gridCell: () => m.ste_cell_title(),
      banner: () => m.ste_item_banner(),
      gallery: () => m.ste_item_gallery(),
      testimonial: () => m.ste_item_testimonial(),
    };
    return titles[request.type]?.() ?? '';
  }

  function draw() {
    body.replaceChildren(...fields(), error && h('p', { class: 'cfg-error', role: 'alert' }, error));
  }

  function save(event) {
    event.preventDefault();
    if (!request) return;
    const key = moduleKey();
    let next = { ...attrs };
    if (request.type === 'module' && key) {
      next = { module: key, config: normalizeModuleConfig(key, config) };
    } else if (request.type === 'video') {
      const parsed = parseSiteVideo(videoUrl);
      if (!parsed) {
        error = m.ste_video_invalid();
        draw();
        return;
      }
      next = { ...attrs, ...parsed };
    } else if (request.type === 'button') {
      if (!String(attrs.label ?? '').trim() || !String(attrs.href ?? '').trim()) {
        error = m.ste_button_required();
        draw();
        return;
      }
    }
    context.onSave(request.pos, next);
    dialog.close();
  }

  form.addEventListener('submit', save);
  dialog.addEventListener('close', () => {
    request = null;
    context?.onClose?.();
  });

  openNodeSettings = (asked, given) => {
    request = asked;
    context = given;
    attrs = structuredClone(asked.attrs);
    config = structuredClone(asked.attrs.config ?? {});
    videoUrl = asked.type === 'video' && asked.attrs.videoId ? videoLink(String(asked.attrs.provider), String(asked.attrs.videoId)) : '';
    linkMode = typeof asked.attrs.href === 'string' && /^https?:|^mailto:/.test(asked.attrs.href) ? 'url' : 'page';
    error = '';
    const key = moduleKey();
    title.textContent = titleOf();
    describe(dialog, key ? moduleDescription(key) : '');
    draw();
    dialog.showModal();
  };
});
