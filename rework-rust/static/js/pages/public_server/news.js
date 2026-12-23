// `/{guild_id}/news` (`pages/public_server/news.html`): copies the address of
// the feed.
const TOLD_FOR = 2000;
const told = document.querySelector('[data-copied]');

document.querySelector('[data-copies-feed]').addEventListener('click', async () => {
  await navigator.clipboard.writeText(document.getElementById('news-feed').textContent).then(() => {
    told.textContent = told.dataset.copied;
    setTimeout(() => { told.textContent = ''; }, TOLD_FOR);
  }).catch(() => null);
});
