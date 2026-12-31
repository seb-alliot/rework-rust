// The files of the other pages of the dashboard, put in the cache of the browser once the
// one shown is there: their first visit then costs no more than the next ones. None runs,
// and no page is read. Once per version of Kotbo.
//   data/dashboard_files.json   the styles and the scripts of the pages, written by
//                               `scripts/modules_of_pages.mjs`; what they import is in the
//                               import map
const { search: VERSION, origin: OURS } = new URL(import.meta.url);
const STATIC = new URL('../../', import.meta.url);
/** What the page shown still asks for comes first. */
const SOON = 3000;
const AT_ONCE = 4;
const DONE = 'kotbo:files-kept';

const versioned = (file) => new URL(file + VERSION, STATIC).href;
const keep = (address) => fetch(address, { priority: 'low' }).then((answer) => answer.blob()).catch(() => {});

function isDone() {
  try {
    return localStorage.getItem(DONE) === VERSION;
  } catch {
    // Nothing would tell the next page that it was done.
    return true;
  }
}

async function keepAll() {
  const listed = await fetch(versioned('data/dashboard_files.json')).then((answer) => (answer.ok ? answer.json() : []));
  const { imports } = JSON.parse(document.querySelector('script[type="importmap"]').textContent);
  const imported = Object.values(imports).map((address) => new URL(address, location.href)).filter(({ origin }) => origin === OURS);
  // The libraries are heavy, and few pages need them.
  const left = [...new Set([...listed.map(versioned), ...imported.map(({ href }) => href)])].filter((address) => !address.includes('/vendor/'));
  if (!listed.length) return;
  const next = async () => {
    while (left.length) await keep(left.shift());
  };
  await Promise.all(Array.from({ length: AT_ONCE }, next));
  localStorage.setItem(DONE, VERSION);
}

if (!navigator.connection?.saveData && !isDone()) setTimeout(() => keepAll().catch(() => {}), SOON);
