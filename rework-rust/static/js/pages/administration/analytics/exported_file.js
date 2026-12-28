// The file of a view of the statistics, kept by the browser without leaving the
// page, which says how it went; without this script the link downloads it too:
//   <a href="/api/…" download="name.csv" data-exports data-done="…" data-failed="…">
import { notices } from 'kotbo/notices';
import { read } from 'kotbo/read';
import { saveFile } from 'kotbo/save-file';

async function keep(link) {
  link.setAttribute('aria-busy', 'true');
  try {
    saveFile(link.download, await read(link.href, { as: 'file' }));
    notices.success(link.dataset.done);
  } catch {
    notices.error(link.dataset.failed);
  } finally {
    link.removeAttribute('aria-busy');
  }
}

document.addEventListener('click', (event) => {
  const link = event.target.closest('a[data-exports]');
  if (!link || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  if (!link.hasAttribute('aria-busy')) keep(link);
});
