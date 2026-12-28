// The settings of a node of the page, as `NodeConfigModal.svelte`: a module's
// block, a button, a video, an image, the table of contents, a banner, a
// gallery, a testimonial, a cell of a grid. The values go through the same
// normalization as the server's before they are given back to the editor.
import { onPage } from 'kotbo/page';
import { normalizeModuleConfig, parseSiteVideo, SITE_SECTION_LIMITS } from 'kotbo/site';
import { button, check, describe, field, h } from './dom.js';
import { moduleDescription, moduleLabel } from './module_names.js';
import { changed, select, typed, typedItem } from './node_settings/controls.js';
import { moduleFields } from './node_settings/module_fields.js';
import { m } from './texts.js';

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

  const galleryImages = () => (Array.isArray(attrs.images) ? attrs.images : []);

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
        field(m.ste_cfg_layout(), (id) => select(attrs, 'layout', [['grid', m.ste_layout_grid()], ['carousel', m.ste_layout_carousel()]], { id, redraws: draw })),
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
    if (request.type === 'module' && key) return moduleFields(key, config, context, draw);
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
