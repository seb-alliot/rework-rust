// Writes `src/pages/import_maps/modules.json`: which modules each family of pages
// imports, read in the templates and in `static/`. A module missing there doesn't
// start on these pages. Also `static/data/dashboard_files.json`: the styles and the
// scripts of the pages of the dashboard, for `shared/navigation/other_pages_files.js`.
//
//   node scripts/modules_of_pages.mjs           writes both files
//   node scripts/modules_of_pages.mjs --check   says whether they are up to date
//
// A script whose file is a variable needs its folder in a comment of the template,
// `module scripts: pages/…/`.
//
// To run again after a new `import`, `<script type="module">` or stylesheet of a page. A new `kotbo/…` name
// is first added to the file by hand: `{ "file": "…", "name": "…", "pages": [] }`.
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, posix } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const target = join(root, 'src/pages/import_maps/modules.json');
const written = readFileSync(target, 'utf8');
const named = JSON.parse(written).filter(({ name }) => name);
const fileOf = new Map(named.map(({ file, name }) => [`kotbo/${name}`, file]));
const problems = new Set();
const filesTarget = join(root, 'static/data/dashboard_files.json');
const filesWritten = existsSync(filesTarget) ? readFileSync(filesTarget, 'utf8') : '';

const templates = new Map(
  readdirSync(join(root, 'templates'), { recursive: true })
    .map((name) => name.replaceAll('\\', '/'))
    .filter((name) => name.endsWith('.html'))
    .map((name) => [name, readFileSync(join(root, 'templates', name), 'utf8')]),
);
const componentIn = new Map();
for (const [name, source] of templates) {
  for (const [, component] of source.matchAll(/\{% component (\w+)/g)) componentIn.set(component, name);
}

/** The template `name` with all it extends, includes and draws. */
function drawnWith(name, seen = new Set()) {
  const source = templates.get(name);
  if (source === undefined || seen.has(name)) return seen;
  seen.add(name);
  for (const [, other] of source.matchAll(/\{%-? *(?:extends|include) "([^"]+)"/g)) drawnWith(other, seen);
  for (const [, component] of source.matchAll(/<(\w+)[\s/>]/g)) drawnWith(componentIn.get(component), seen);
  return seen;
}

/** Adds to `imported` what the module `file` imports, and those after it. */
function follow(file, imported, seen) {
  if (seen.has(file)) return;
  seen.add(file);
  // Built whole: they import nothing by our names.
  if (file.startsWith('vendor/')) return;
  const languages = file.includes('{lang}') ? ['fr', 'en'] : [''];
  for (const lang of languages) {
    const path = join(root, 'static', file.replace('{lang}', lang));
    if (!existsSync(path)) {
      problems.add(`static/${file} is missing`);
      continue;
    }
    // The lines first: an address such as `/admin/*` in one opens no comment.
    const source = readFileSync(path, 'utf8').replace(/^\s*\/\/.*$/gm, '').replace(/\/\*[\s\S]*?\*\//g, '');
    for (const found of source.matchAll(/\bfrom\s*["']([^"'\n]+)["']|\bimport\s*["']([^"'\n]+)["']|\bimport\(\s*["']([^"'\n]+)["']/g)) {
      const asked = found[1] ?? found[2] ?? found[3];
      const other = asked.startsWith('.') ? posix.join(posix.dirname(file), asked) : fileOf.get(asked);
      if (other) {
        imported.add(other);
        follow(other, imported, seen);
      } else if (asked.startsWith('kotbo/')) {
        problems.add(`${file} imports ${asked}, a name without a file`);
      }
    }
  }
}

const scriptsIn = (folder) => readdirSync(join(root, 'static', folder)).filter((name) => name.endsWith('.js')).map((name) => `${folder}/${name}`);

/** The family a page gives to `import_map`, or the one of the layout it extends. */
function familyOf(name) {
  const source = templates.get(name) ?? '';
  const own = source.match(/import_map\(pages="(\w+)"\)/);
  const parent = source.match(/\{% extends "([^"]+)"/);
  return own?.[1] ?? (parent && familyOf(parent[1]));
}

const families = new Map();
for (const [name, source] of templates) {
  const family = source.includes('{% extends') && familyOf(name);
  if (!family) continue;
  if (!families.has(family)) families.set(family, new Set());
  for (const drawn of drawnWith(name)) {
    for (const [tag] of templates.get(drawn).matchAll(/<script\b[^>]*?type="module"[\s\S]*?<\/script>/g)) {
      const file = tag.match(/\{% static "([^"]+)" %\}/)?.[1];
      const folder = templates.get(drawn).match(/module scripts: (\S+)\//)?.[1];
      if (file) follow(file, families.get(family), new Set());
      else if (folder) for (const other of scriptsIn(folder)) follow(other, families.get(family), new Set());
      else problems.add(`${drawn}: the file of a module script can't be read`);
    }
  }
}

const files = new Map(named.map(({ file, name }) => [file, name]));
for (const imported of families.values()) for (const file of imported) if (!files.has(file)) files.set(file, undefined);
const lines = [...files]
  .map(([file, name]) => ({ file, name, pages: [...families].filter(([, imported]) => imported.has(file)).map(([family]) => family).sort() }))
  .sort((a, b) => (a.file < b.file ? -1 : 1));

/** The styles and the scripts named by the template `name` and all it draws. */
const filesOf = (name) => [...drawnWith(name)].flatMap((drawn) => [...templates.get(drawn).matchAll(/\{% static "([^"]+\.(?:css|js))" %\}/g)].map(([, file]) => file));
const ofFrame = new Set(filesOf('layouts/dashboard.html'));
const ofPages = new Set([...templates.keys()].filter((name) => templates.get(name).includes('{% extends "layouts/dashboard.html" %}')).flatMap(filesOf));
const others = [...ofPages].filter((file) => !ofFrame.has(file) && !file.startsWith('vendor/')).sort();
for (const file of others) if (!existsSync(join(root, 'static', file))) problems.add(`static/${file} is missing`);
const filesFresh = `${JSON.stringify(others, null, 1)}\n`;

const fresh = `[\n${lines.map((line) => `  ${JSON.stringify(line)}`).join(',\n')}\n]\n`;

for (const [family, imported] of [...families].sort()) console.log(`${family}: ${imported.size} modules`);
for (const { name, pages } of lines) if (name && !pages.length) console.log(`kotbo/${name}: imported by no page`);
console.log(`dashboard: ${others.length} files of its pages`);
for (const problem of problems) console.error(problem);
if (process.argv.includes('--check')) {
  if (fresh !== written) console.error('modules.json is out of date');
  if (filesFresh !== filesWritten) console.error('dashboard_files.json is out of date');
  process.exit(fresh !== written || filesFresh !== filesWritten || problems.size ? 1 : 0);
}
writeFileSync(target, fresh);
writeFileSync(filesTarget, filesFresh);
process.exit(problems.size ? 1 : 0);
