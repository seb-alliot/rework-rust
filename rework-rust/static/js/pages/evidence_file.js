// A file given as evidence: `pages/evidence_file.html`. The link to it is
// signed for a server the member may read the sanctions of: the one named in
// the address, the one last opened, then the others they may open.
const page = document.querySelector('.evidence');
const said = JSON.parse(page.dataset.said);
const one = (name) => page.querySelector(`[data-evidence-${name}]`);

async function candidates() {
  const first = [new URLSearchParams(location.search).get('guild'), localStorage.getItem('kotbo_guild_id')]
    .filter((id) => /^\d{17,20}$/.test(id ?? ''));
  const mine = await fetch('/api/user/guilds').then((response) => (response.ok ? response.json() : null)).catch(() => null);
  const others = (mine?.guilds ?? []).map(({ id }) => id);
  return [...new Set([...first, ...others])];
}

async function signedLink() {
  for (const guild of await candidates()) {
    const response = await fetch(`/api/dashboard/guilds/${guild}/sanctions/evidence-files/${page.dataset.file}/signed-url`);
    const answer = response.ok ? await response.json().catch(() => null) : null;
    if (answer?.signedUrl) return answer.signedUrl;
  }
  return null;
}

function fail(reason) {
  one('reason').textContent = reason;
  one('error').hidden = false;
}

function show(link, kind, name) {
  for (const shown of page.querySelectorAll('[data-evidence-name]')) {
    shown.textContent = name;
    shown.title = name;
  }
  one('kind').textContent = kind;
  for (const download of page.querySelectorAll('[data-evidence-download]')) {
    download.href = link;
    download.download = name;
  }
  one('download').hidden = false;
  const tag = kind.startsWith('image/') ? 'img' : kind.startsWith('video/') ? 'video' : kind === 'application/pdf' ? 'iframe' : null;
  if (!tag) {
    one('other').hidden = false;
    return;
  }
  const shown = document.createElement(tag);
  shown.src = link;
  if (tag === 'img') shown.alt = name;
  if (tag === 'iframe') shown.title = name;
  if (tag === 'video') shown.controls = shown.autoplay = true;
  one('shown').append(shown);
  one('shown').hidden = false;
}

page.querySelector('[data-closes-tab]').addEventListener('click', () => window.close());

try {
  const link = await signedLink();
  if (!link) fail(said.sef_err_load);
  else {
    // Read for its headers only: what the file is, and its name.
    const file = await fetch(link);
    if (!file.ok) fail(said.sef_err_details);
    else {
      const [, name] = (file.headers.get('content-disposition') ?? '').match(/filename="([^"]+)"/) ?? [];
      show(link, file.headers.get('content-type') ?? '', name ?? said.sef_default_name);
    }
  }
} catch {
  fail(said.sef_err_fetch);
}
one('loading').hidden = true;
