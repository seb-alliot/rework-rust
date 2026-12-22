// Copies the automations' rules of `@kotbo/shared` (and the modules of
// `@kotbo/contracts`, which say which ones are paused) into the browser's
// JavaScript: the bot reads the same files, so the editor never says otherwise.
// Only the types are taken out, the code is kept as it is.
//
//   node scripts/workflow_from_shared.mjs
//
// To run again whenever `packages/shared/src/workflow` changes.
import { readdirSync, readFileSync, writeFileSync, mkdirSync, rmSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const kotbo = join(here, '..', '..');
const target = join(here, '..', 'static', 'js', 'shared', 'workflow');
const sources = [
  ...readdirSync(join(kotbo, 'packages/shared/src/workflow'))
    .filter((name) => name.endsWith('.ts') && !name.endsWith('.test.ts'))
    .map((name) => [join(kotbo, 'packages/shared/src/workflow', name), name]),
  [join(kotbo, 'packages/contracts/src/types/modules.ts'), 'modules.ts'],
];

// `constructor(private readonly a: A)` is TypeScript only: it becomes a plain
// parameter, kept on `this` at the start of the body.
function withoutParameterProperties(code) {
  return code.replace(/constructor\(([^)]*)\)\s*\{/g, (whole, list) => {
    const kept = [];
    const params = list.replace(/\b(?:(?:private|protected|public|readonly)\s+)+(\w+)/g, (_, name) => {
      kept.push(name);
      return name;
    });
    if (!kept.length) return whole;
    return `constructor(${params}) {${kept.map((name) => ` this.${name} = ${name};`).join('')}`;
  });
}

rmSync(target, { recursive: true, force: true });
mkdirSync(target, { recursive: true });
for (const [path, name] of sources) {
  const from = path.slice(kotbo.length + 1);
  const code = stripTypeScriptTypes(withoutParameterProperties(readFileSync(path, 'utf8')), { mode: 'strip' })
    // Blank lines left where the types were.
    .replace(/[ \t]+$/gm, '')
    .replace(/\n{3,}/g, '\n\n');
  writeFileSync(join(target, name.replace(/\.ts$/, '.js')), `// Generated from \`${from}\` by \`scripts/workflow_from_shared.mjs\`: do not edit.\n${code}`);
  console.log(`${from} -> static/js/shared/workflow/${name.replace(/\.ts$/, '.js')}`);
}

// What the server needs to show the list without running any of it: the
// sentence and icon of each trigger, the name of each step, the starting points.
const load = (name) => import(join(target, `${name}.js`));
const [catalog, library, templates, modules, { spriteIcon }] = await Promise.all([
  load('catalog'), load('library'), load('recipeTemplates'), load('modules'),
  import(join(here, '..', 'static/js/pages/dashboard/community/workflows/icons.js')),
]);
const steps = {};
for (const node of catalog.NODE_CATALOG) steps[node.type] = node.label;
for (const action of library.ACTION_LIBRARY) steps[action.type] = action.label;
const labels = {
  triggers: Object.fromEntries(library.TRIGGER_LIBRARY.map((trigger) => [trigger.type, { sentence: trigger.sentence, icon: spriteIcon(trigger.icon) }])),
  steps,
  paused: catalog.NODE_CATALOG.map(({ type }) => type).filter((type) => !catalog.isNodeAvailable(type, modules.isModulePaused)),
  templates: templates.RECIPE_TEMPLATES.map((template) => ({ id: template.id, icon: spriteIcon(template.icon) })),
};
const labelsAt = join(here, '..', 'src/pages/dashboard/community/workflows/catalog.json');
mkdirSync(dirname(labelsAt), { recursive: true });
writeFileSync(labelsAt, `${JSON.stringify(labels, null, 2)}\n`);
console.log('-> src/pages/dashboard/community/workflows/catalog.json');
