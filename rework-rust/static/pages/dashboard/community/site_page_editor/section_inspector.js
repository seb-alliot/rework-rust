// The settings of the section the cursor is in, as `SectionInspector.svelte`:
// layout of the columns, background (colour, gradient, image), spacing, width,
// height, entrance animation, visibility and anchor. Each one applies at once
// to the canvas, by a transaction of the editor, so the other editors get it.
import { SITE_SECTION_GRADIENTS, SITE_SECTION_LAYOUTS } from 'kotbo/site';
import { openAssetPicker } from './asset_picker.js';
import { button, field, folded, h, pills } from './dom.js';
import { openImageSources } from './image_sources.js';
import { setSectionAttrs, setSectionLayout } from './section_commands.js';
import { m } from './texts.js';

const GRADIENT_CSS = {
  accent: 'linear-gradient(135deg, var(--primary-color), color-mix(in srgb, var(--primary-color) 45%, #000))',
  sunset: 'linear-gradient(135deg, #c2410c, #9d174d)',
  ocean: 'linear-gradient(135deg, #0369a1, #1e3a8a)',
  forest: 'linear-gradient(135deg, #15803d, #064e3b)',
  night: 'linear-gradient(160deg, #312e81, #0f172a)',
  aurora: 'linear-gradient(135deg, #0e7490, #6d28d9)',
};

const cleanAnchor = (value) => folded(value).replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 60);

/** `editor()` gives the editor of the moment; the answer's `show(section)` draws the section, or none. */
export function setupSectionInspector({ editor, canManageAssets }) {
  const holder = document.querySelector('[data-section-inspector]');
  const none = document.querySelector('[data-section-none]');
  let section = null;

  const set = (patch) => setSectionAttrs(editor(), section.pos, patch);
  const setImage = (url) => set({ background: 'image', bgImage: url });
  const pickImage = () => openAssetPicker({ mayDelete: canManageAssets, picked: (asset) => setImage(asset.url) });

  function pickBackground(value, attrs) {
    if (value === 'color' && !attrs.bgColor) set({ background: value, bgColor: '#1f2937' });
    else if (value === 'image' && !attrs.bgImage) pickImage();
    else set({ background: value });
  }

  function backgroundSettings(attrs) {
    if (attrs.background === 'color') {
      return h('div', { class: 'sin-row' },
        h('input', { class: 'sin-color', type: 'color', value: attrs.bgColor || '#1f2937', 'aria-label': m.ste_bg_color(), oninput: ({ currentTarget }) => set({ bgColor: currentTarget.value }) }),
        h('input', { class: 'input sin-hex', maxlength: '7', value: attrs.bgColor, 'aria-label': m.ste_bg_color_hex(), 'data-hex': true, onchange: ({ currentTarget }) => {
          const typed = currentTarget.value.trim();
          if (/^#[0-9a-f]{6}$/i.test(typed)) set({ bgColor: typed.toLowerCase() });
        } }));
    }
    if (attrs.background === 'gradient') {
      return h('div', { class: 'sin-gradients', role: 'group', 'aria-label': m.ste_bg_gradient() },
        SITE_SECTION_GRADIENTS.map((gradient) => h('button', { class: 'sin-gradient', type: 'button', style: { background: GRADIENT_CSS[gradient] }, 'aria-pressed': String(attrs.bgGradient === gradient), 'aria-label': gradient, onclick: () => set({ bgGradient: gradient }) })));
    }
    if (attrs.background === 'image') {
      return h('div', { class: 'sin-image' },
        attrs.bgImage && h('img', { src: attrs.bgImage, alt: '' }),
        h('div', { class: 'sin-image-actions' },
          button(m.ste_bg_my_images(), { glyph: 'image', onclick: pickImage }),
          button(m.ste_bg_server_visuals(), { glyph: 'sparkle', onclick: () => openImageSources('visuals', setImage) }),
          button(m.ste_bg_stock(), { glyph: 'search', onclick: () => openImageSources('stock', setImage) })),
        h('label', { class: 'sin-slider' },
          h('span', { 'data-overlay': true }, m.ste_bg_overlay({ value: attrs.overlay })),
          h('input', { type: 'range', min: '0', max: '80', step: '5', value: attrs.overlay, oninput: ({ currentTarget }) => set({ overlay: Number(currentTarget.value) }) })));
    }
    return null;
  }

  function build() {
    const { attrs } = section;
    const backgrounds = [
      ['none', m.ste_bg_none()],
      ['surface', m.ste_bg_surface()],
      ['accent', m.ste_bg_accent()],
      ['dark', m.ste_bg_dark()],
      ['color', m.ste_bg_color()],
      ['gradient', m.ste_bg_gradient()],
      ['image', m.ste_bg_image()],
    ];
    const choice = (label, name, options, hint) => field(label, (_id, describedBy) => pills(label, attrs[name], options.map(([value, text]) => ({ value, label: text })), (value) => set({ [name]: value }), describedBy), { hint });
    return h('div', { class: 'sin' },
      h('p', { class: 'sin-title' }, m.ste_section_n({ n: section.index + 1 })),
      field(m.ste_layout(), () => h('div', { class: 'sin-layouts', role: 'group', 'aria-label': m.ste_layout() },
        SITE_SECTION_LAYOUTS.map((layout) => h('button', { class: 'sin-layout', type: 'button', 'aria-pressed': String(attrs.layout === layout), title: layout, onclick: () => setSectionLayout(editor(), section.pos, layout) },
          layout.split('-').map((part) => h('span', { style: { flex: part } })))))),
      field(m.ste_background(), () => h('div', { class: 'sin-bgs', role: 'group', 'aria-label': m.ste_background() },
        backgrounds.map(([value, label]) => h('button', { class: `sin-bg sin-bg-${value}`, type: 'button', 'aria-pressed': String(attrs.background === value), onclick: () => pickBackground(value, attrs) },
          h('span', { class: 'sin-bg-swatch', 'aria-hidden': 'true' }), label)))),
      backgroundSettings(attrs),
      choice(m.ste_spacing(), 'padding', [['none', m.ste_spacing_none()], ['small', m.ste_size_small()], ['medium', m.ste_size_medium()], ['large', m.ste_size_large()]]),
      choice(m.ste_width(), 'width', [['contained', m.ste_width_contained()], ['full', m.ste_width_full_bg()], ['edge', m.ste_width_edge()]], m.ste_width_hint()),
      choice(m.ste_height(), 'height', [['auto', m.ste_height_auto()], ['tall', m.ste_height_tall()], ['screen', m.ste_height_screen()]]),
      choice(m.ste_valign(), 'align', [['top', m.ste_valign_top()], ['center', m.ste_valign_center()], ['bottom', m.ste_valign_bottom()]]),
      choice(m.ste_animation(), 'animation', [['none', m.ste_animation_none()], ['fade', m.ste_animation_fade()], ['slide-up', m.ste_animation_slide()], ['zoom', m.ste_animation_zoom()]], m.ste_animation_hint()),
      choice(m.ste_visible_on(), 'visibleOn', [['all', m.ste_visible_all()], ['desktop', m.ste_visible_desktop()], ['mobile', m.ste_visible_mobile()]]),
      field(m.ste_anchor(), (id, describedBy) => h('input', { class: 'input sin-anchor', id, 'aria-describedby': describedBy, maxlength: '60', value: attrs.anchor, placeholder: 'rejoindre', onchange: ({ currentTarget }) => set({ anchor: cleanAnchor(currentTarget.value) }) }),
        { hint: attrs.anchor ? m.ste_anchor_hint_set({ anchor: attrs.anchor }) : m.ste_anchor_hint() }));
  }

  /**
   * Svelte changed the panel in place. Here it is built again, the focus put
   * back where it was; a colour or a slider being dragged is left alone, only
   * what it changes around it is written.
   */
  function draw() {
    none.hidden = Boolean(section);
    holder.hidden = !section;
    if (!section) {
      holder.replaceChildren();
      return;
    }
    const focused = document.activeElement;
    if (holder.contains(focused) && focused.matches('input[type="range"], input[type="color"]')) {
      const overlay = holder.querySelector('[data-overlay]');
      if (overlay) overlay.textContent = m.ste_bg_overlay({ value: section.attrs.overlay });
      const hex = holder.querySelector('[data-hex]');
      if (hex) hex.value = section.attrs.bgColor;
      return;
    }
    const controls = () => [...holder.querySelectorAll('button, input, select')];
    const at = holder.contains(focused) ? controls().indexOf(focused) : -1;
    const count = controls().length;
    holder.replaceChildren(build());
    const now = controls();
    if (at >= 0 && now.length === count) now[at].focus();
  }

  return {
    show(active) {
      section = active;
      draw();
    },
  };
}
