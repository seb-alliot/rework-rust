// The sites the member writes for, in their space: their pages, and a new one.
import { filled } from 'kotbo/public-look';
import { visitSignal } from 'kotbo/page';
import { read } from 'kotbo/read';
import { send } from 'kotbo/send';

const MOST_PAGES = 12;

export function showSites({ page, said, one, copyOf, say }) {
  const siteReasons = JSON.parse(page.dataset.siteReasons);
  const openGuilds = JSON.parse(page.dataset.openGuilds);

  /** Who has no dashboard there edits from the former address. */
  const editorOf = (guildId, pageId) => (openGuilds.includes(guildId)
    ? `/dashboard/${guildId}/site/edit/${encodeURIComponent(pageId)}`
    : `/site/edit/${encodeURIComponent(pageId)}?guild=${guildId}`);

  function siteOf({ guildId, guildName, guildIcon, site, kinds, pages }) {
    const block = copyOf('site');
    const icon = block.querySelector('img');
    icon.hidden = !guildIcon;
    if (guildIcon) icon.src = guildIcon;
    const name = block.querySelector('.me-site__name');
    name.href = site.url;
    name.textContent = site.name || guildName;
    for (const button of block.querySelectorAll('[data-writes-for]')) {
      const kind = button.dataset.writesFor;
      button.hidden = !kinds.includes(kind);
      button.addEventListener('click', async () => {
        button.disabled = true;
        const visit = visitSignal();
        try {
          const title = kind === 'WIKI' ? said.ste_untitled_wiki : said.ste_untitled_article;
          const answer = await send('POST', `/api/site-admin/${guildId}/pages`, { kind, title });
          if (!visit.aborted) location.assign(editorOf(guildId, answer.page.id));
        } catch ({ reason, code, params }) {
          const known = siteReasons[reason] ?? siteReasons[code];
          say(known ? filled(known, { detail: params?.detail ?? '?' }) : reason || said.ste_err_generic, true);
          button.disabled = false;
        }
      });
    }
    block.querySelector('ul').append(...pages.slice(0, MOST_PAGES).map((entry) => {
      const row = copyOf('site-page');
      row.querySelector('a').href = editorOf(guildId, entry.id);
      row.querySelector(entry.kind === 'WIKI' ? '[data-kind="BLOG"]' : '[data-kind="WIKI"]').remove();
      one('page-title', row).textContent = entry.title;
      row.querySelector('.me-site__status').textContent = !entry.publishedAt ? said.ste_status_draft
        : entry.hasUnpublishedChanges ? said.ste_status_changes : said.ste_status_published;
      return row;
    }));
    return block;
  }

  async function load() {
    const { sites } = await read('/api/site-editor/mine');
    one('sites-list').replaceChildren(...sites.map(siteOf));
    one('sites').hidden = !sites.length;
  }

  return load();
}
