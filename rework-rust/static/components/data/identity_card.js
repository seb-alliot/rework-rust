// The banner of a card, asked for once the page is shown: Discord only gives it
// when asked, and the card doesn't wait for it. The one already drawn stays
// when the answer can't be read.
const DISCORD_IMAGES = 'https://cdn.discordapp.com/';

/** Draws `url` as the banner of `card`, or takes the banner away without one. */
function drawBanner(card, url) {
  const drawn = card.querySelector('.identity-card__banner');
  const pictures = card.querySelector('.identity-card__pictures');
  if (!url) {
    drawn?.remove();
    pictures?.classList.remove('identity-card__pictures--lifted');
    return;
  }
  if (drawn?.getAttribute('src') === url) return;
  const banner = drawn ?? document.createElement('img');
  banner.className = 'identity-card__banner';
  banner.alt = '';
  banner.crossOrigin = 'anonymous';
  banner.src = url;
  if (!drawn) card.prepend(banner);
  pictures?.classList.add('identity-card__pictures--lifted');
}

async function readBanner(card) {
  const response = await fetch(card.dataset.bannerFrom).catch(() => null);
  const answer = response?.ok ? await response.json().catch(() => null) : null;
  if (answer && 'bannerUrl' in answer) {
    const url = answer.bannerUrl;
    if (url === null) drawBanner(card, null);
    else if (typeof url === 'string' && url.startsWith(DISCORD_IMAGES)) drawBanner(card, url);
  }
  card.querySelector('.identity-card__loading')?.remove();
  card.removeAttribute('aria-busy');
}

for (const card of document.querySelectorAll('.identity-card[data-banner-from]')) readBanner(card);
