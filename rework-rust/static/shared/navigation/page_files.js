// The styles and the scripts of a page about to be shown in the place of this one.
// Those of the page are between the two `<meta name="page-styles">` of the layout: the
// order of the others doesn't change, nor what they decide.
const LONGEST_WAIT = 5000;

const filesOf = (page, selector, name) => [...page.querySelectorAll(selector)].map((element) => element[name]);

const settled = (element) => new Promise((resolve, reject) => {
  element.addEventListener('load', resolve, { once: true });
  element.addEventListener('error', () => reject(new Error(`${element.src || element.href}: not loaded`)), { once: true });
});

function stylesOf(page) {
  const [start, end] = page.querySelectorAll('meta[name="page-styles"]');
  const links = [];
  for (let next = start.nextElementSibling; next !== end; next = next.nextElementSibling) if (next.matches('link')) links.push(next);
  return { links, end };
}

/** Loads the styles of `page` without applying them. `apply` puts them in the place of
 * those shown, `drop` forgets them. */
export async function prepareStyles(page) {
  const { links: shown, end } = stylesOf(document);
  const { links: asked } = stylesOf(page);
  if (asked.length === shown.length && asked.every(({ href }, at) => href === shown[at].href)) return { apply() {}, drop() {} };
  // Another medium: loaded, and nothing changes on the page.
  const made = asked.map((link) => {
    const copy = document.importNode(link);
    const { media } = copy;
    copy.media = 'not all';
    return { copy, media };
  });
  const drop = () => made.forEach(({ copy }) => copy.remove());
  const ready = Promise.all(made.map(({ copy }) => settled(copy)));
  end.before(...made.map(({ copy }) => copy));
  let timer;
  const late = new Promise((resolve) => { timer = setTimeout(resolve, LONGEST_WAIT); });
  try {
    await Promise.race([ready, late]);
  } catch (error) {
    drop();
    throw error;
  } finally {
    clearTimeout(timer);
  }
  return {
    drop,
    apply() {
      for (const { copy, media } of made) copy.media = media;
      for (const link of shown) link.remove();
    },
  };
}

/** The styles and the scripts of `page` this one hasn't. */
export function filesToCome(page) {
  const here = new Set([...filesOf(document, 'link[rel="stylesheet"]', 'href'), ...filesOf(document, 'script[src]', 'src')]);
  return [...stylesOf(page).links.map(({ href }) => href), ...filesOf(page, 'script[type="module"][src]', 'src')].filter((file) => !here.has(file));
}

/** What the modules of `page` import by name. */
const namesOf = (page) => Object.keys(JSON.parse(page.querySelector('script[type="importmap"]').textContent).imports);

/** Loads the scripts of `page` this one hasn't, in their order. They run before it is
 * shown: `onPage` starts them once it is. */
export async function loadScripts(page) {
  const loaded = new Set(filesOf(document, 'script[src]', 'src'));
  const paths = new Set([...loaded].map((src) => new URL(src).pathname));
  const missing = [...page.querySelectorAll('script[type="module"][src]')].filter(({ src }) => !loaded.has(src));
  // The same file at another address: Kotbo was updated since this page was opened.
  if (missing.some(({ src }) => paths.has(new URL(src).pathname))) throw new Error('the scripts of the page are of another version');
  // Those that aren't modules, as htmx, wait for a page the browser loads.
  if ([...page.querySelectorAll('script[src]:not([type="module"])')].some(({ src }) => !paths.has(new URL(src).pathname))) throw new Error('a script of the page is loaded with it only');
  // The names are given once and for all, when the browser loads a page.
  const known = new Set(namesOf(document));
  if (missing.length && namesOf(page).some((name) => !known.has(name))) throw new Error('the scripts of the page import others, unknown here');
  const { nonce } = document.querySelector('script[nonce]') ?? {};
  await Promise.all(missing.map(({ src, integrity }) => {
    const script = Object.assign(document.createElement('script'), { type: 'module', src, async: false });
    if (integrity) script.integrity = integrity;
    if (nonce) script.nonce = nonce;
    const ready = settled(script);
    document.head.append(script);
    return ready;
  }));
}
