// The blocks the `/` menu and the `Add` panel can put in a page (`siteBlocks.ts` of
// the Svelte dashboard, types removed).
import { SITE_MODULES, normalizeModuleConfig } from 'kotbo/site';
import { CATEGORY_LABELS, MODULE_ICONS, moduleDescription, moduleLabel } from './module_names.js';
import { m } from './texts.js';

function setBlock(type, attrs) {
  return (editor, range) => editor.chain().focus().deleteRange(range).setNode(type, attrs).run();
}
function insert(content) {
  return (editor, range) => editor.chain().focus().deleteRange(range).insertContent(content).run();
}
const emptyParagraph = { type: 'paragraph' };
const cell = (span = 1) => ({ type: 'gridCell', attrs: { span, rowSpan: 1, surface: true }, content: [emptyParagraph] });
const heading = (level, text) => ({ type: 'heading', attrs: { level }, content: [{ type: 'text', text }] });
const testimonial = () => ({ type: 'testimonial', attrs: { name: '', role: '', avatar: '' }, content: [emptyParagraph] });
export function buildSlashItems(context) {
  const text = m.ste_group_text();
  const layout = m.ste_group_layout();
  const media = m.ste_group_media();
  const sections = m.ste_group_sections();
  const items = [
    { id: 'p', group: text, label: m.ste_item_paragraph(), description: m.ste_item_paragraph_desc(), icon: 'pilcrow', keywords: 'texte text', run: setBlock('paragraph') },
    { id: 'h1', group: text, label: m.ste_item_h1(), description: m.ste_item_heading_desc(), icon: 'h1', keywords: 'titre heading', run: setBlock('heading', { level: 1 }) },
    { id: 'h2', group: text, label: m.ste_item_h2(), description: m.ste_item_heading_desc(), icon: 'h2', keywords: 'titre heading', run: setBlock('heading', { level: 2 }) },
    { id: 'h3', group: text, label: m.ste_item_h3(), description: m.ste_item_heading_desc(), icon: 'h3', keywords: 'titre heading', run: setBlock('heading', { level: 3 }) },
    { id: 'ul', group: text, label: m.ste_item_bullets(), description: m.ste_item_bullets_desc(), icon: 'list', keywords: 'liste list', run: (e, r) => e.chain().focus().deleteRange(r).toggleBulletList().run() },
    { id: 'ol', group: text, label: m.ste_item_numbers(), description: m.ste_item_numbers_desc(), icon: 'list-ordered', keywords: 'liste list', run: (e, r) => e.chain().focus().deleteRange(r).toggleOrderedList().run() },
    { id: 'todo', group: text, label: m.ste_item_tasks(), description: m.ste_item_tasks_desc(), icon: 'list-checks', keywords: 'tâches tasks checklist', run: (e, r) => e.chain().focus().deleteRange(r).toggleTaskList().run() },
    { id: 'quote', group: text, label: m.ste_item_quote(), description: m.ste_item_quote_desc(), icon: 'quote', keywords: 'citation quote', run: (e, r) => e.chain().focus().deleteRange(r).toggleBlockquote().run() },
    { id: 'code', group: text, label: m.ste_item_code(), description: m.ste_item_code_desc(), icon: 'code', keywords: 'code', run: (e, r) => e.chain().focus().deleteRange(r).toggleCodeBlock().run() },
    { id: 'callout', group: layout, label: m.ste_item_callout(), description: m.ste_item_callout_desc(), icon: 'info', keywords: 'encadré note info alerte', run: insert({ type: 'callout', attrs: { variant: 'info', icon: '' }, content: [emptyParagraph] }) },
    { id: 'grid2', group: layout, label: m.ste_item_grid({ count: 2 }), description: m.ste_item_grid_desc(), icon: 'columns2', keywords: 'bento grille colonnes', run: insert({ type: 'grid', attrs: { columns: 2 }, content: [cell(), cell()] }) },
    { id: 'grid3', group: layout, label: m.ste_item_grid({ count: 3 }), description: m.ste_item_grid_desc(), icon: 'columns3', keywords: 'bento grille colonnes', run: insert({ type: 'grid', attrs: { columns: 3 }, content: [cell(), cell(), cell()] }) },
    { id: 'bento', group: layout, label: m.ste_item_bento(), description: m.ste_item_bento_desc(), icon: 'grid', keywords: 'bento grille', run: insert({ type: 'grid', attrs: { columns: 3 }, content: [cell(2), cell(1), cell(1), cell(2)] }) },
    { id: 'hr', group: layout, label: m.ste_item_divider(), description: m.ste_item_divider_desc(), icon: 'minus', keywords: 'séparateur divider', run: (e, r) => e.chain().focus().deleteRange(r).setHorizontalRule().run() },
    { id: 'table', group: layout, label: m.ste_item_table(), description: m.ste_item_table_desc(), icon: 'table', keywords: 'tableau table', run: (e, r) => e.chain().focus().deleteRange(r).insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run() },
    { id: 'faq', group: layout, label: m.ste_item_faq(), description: m.ste_item_faq_desc(), icon: 'help', keywords: 'faq questions', run: insert({ type: 'faq', content: [{ type: 'faqItem', attrs: { question: '' }, content: [emptyParagraph] }] }) },
    {
      id: 'button',
      group: layout,
      label: m.ste_item_button(),
      description: m.ste_item_button_desc(),
      icon: 'pointer',
      keywords: 'bouton lien cta',
      run: (e, r) => {
        e.chain().focus().deleteRange(r).insertContent({ type: 'button', attrs: { label: m.ste_button_default(), href: '/~/', variant: 'primary', align: 'left' } }).run();
        const pos = e.state.selection.from - 1;
        context.configureAt('button', Math.max(0, pos), { label: m.ste_button_default(), href: '/~/', variant: 'primary', align: 'left' });
      },
    },
    {
      id: 'banner',
      group: sections,
      label: m.ste_item_banner(),
      description: m.ste_item_banner_desc(),
      icon: 'flame',
      keywords: 'bannière banner hero appel cta section',
      run: insert({
        type: 'banner',
        attrs: { image: '', tone: 'accent', align: 'center', tall: false },
        content: [heading(2, m.ste_banner_title()), { type: 'paragraph', content: [{ type: 'text', text: m.ste_banner_text() }] }, { type: 'button', attrs: { label: m.ste_button_default(), href: '/~/', variant: 'primary', align: 'center' } }],
      }),
    },
    {
      id: 'testimonials',
      group: sections,
      label: m.ste_item_testimonials(),
      description: m.ste_item_testimonials_desc(),
      icon: 'message-circle',
      keywords: 'témoignages avis testimonials reviews section',
      run: insert({ type: 'testimonials', attrs: { columns: 3 }, content: [testimonial(), testimonial(), testimonial()] }),
    },
    {
      id: 'gallery',
      group: sections,
      label: m.ste_item_gallery(),
      description: m.ste_item_gallery_desc(),
      icon: 'layers',
      keywords: 'galerie images photos carrousel gallery section',
      run: (e, r) => {
        e.chain().focus().deleteRange(r).insertContent({ type: 'gallery', attrs: { images: [], layout: 'grid', columns: 3 } }).run();
        const pos = e.state.selection.from - 1;
        context.configureAt('gallery', Math.max(0, pos), { images: [], layout: 'grid', columns: 3 });
      },
    },
    { id: 'toc', group: layout, label: m.ste_item_toc(), description: m.ste_item_toc_desc(), icon: 'toc', keywords: 'sommaire toc', run: insert({ type: 'toc', attrs: { maxLevel: 3 } }) },
    {
      id: 'image',
      group: media,
      label: m.ste_item_image(),
      description: m.ste_item_image_desc(),
      icon: 'image',
      keywords: 'image photo',
      run: (e, r) => {
        e.chain().focus().deleteRange(r).run();
        context.pickImage((src) => e.chain().focus().insertContent({ type: 'image', attrs: { src, alt: '', caption: '', width: 'wide' } }).run());
      },
    },
    {
      id: 'video',
      group: media,
      label: m.ste_item_video(),
      description: m.ste_item_video_desc(),
      icon: 'play',
      keywords: 'vidéo bande-annonce trailer youtube twitch vimeo',
      run: (e, r) => {
        e.chain().focus().deleteRange(r).run();
        context.pickVideo((attrs) => e.chain().focus().insertContent({ type: 'video', attrs }).run());
      },
    },
  ];
  const available = new Map((context.catalog?.blocks ?? []).map((b) => [b.key, b.available]));
  for (const key of Object.keys(SITE_MODULES)) {
    const spec = SITE_MODULES[key];
    items.push({
      id: `module:${key}`,
      group: CATEGORY_LABELS[spec.category]?.() ?? spec.category,
      label: moduleLabel(key),
      description: available.get(key) === false ? m.ste_block_unavailable() : moduleDescription(key),
      icon: MODULE_ICONS[key],
      keywords: `${key} module`,
      run: (e, r) => {
        const config = normalizeModuleConfig(key, spec.defaults);
        e.chain().focus().deleteRange(r).insertContent({ type: 'module', attrs: { module: key, config } }).run();
        if (['form', 'channelFeed', 'partners', 'keyStats'].includes(key)) {
          const pos = e.state.selection.from - 1;
          context.configureAt('module', Math.max(0, pos), { module: key, config });
        }
      },
    });
  }
  return items;
}
