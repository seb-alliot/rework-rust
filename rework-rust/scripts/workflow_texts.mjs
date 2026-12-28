// Takes the texts shown to the visitor out of the automations' catalogue, for
// `workflow_from_shared.mjs`: each one becomes a constant (`T.TRIGGER_…`) of the
// module `kotbo/workflow-texts`, which the import map points at the visitor's
// language. Only the properties and lists named here are taken: never a `value`,
// an `id`, a `type` or a `defaultValue`.
import { createRequire } from 'node:module';

/** The properties of the catalogue that are only shown. */
const SHOWN = new Set(['label', 'description', 'placeholder', 'sentence', 'negativeSentence', 'short', 'example']);

/** How the keys of a list start; another list gives its own name. */
const LISTS = {
  TRIGGERS: 'block', FLOW: 'block', ACTIONS: 'block', DATA: 'block', LOGIC: 'block',
  TRIGGER_LIBRARY: 'trigger',
  ACTION_LIBRARY: 'action',
  CONDITION_LIBRARY: 'condition',
};

/** `inputs: [{…}]` holds an `input`. */
const PARTS = { inputs: 'input', outputs: 'output', config: 'config', options: 'option', fields: 'field' };

/**
 * What the bot writes as the value of a variable: a condition may compare
 * them, they stay as it says them.
 */
const WRITTEN_BY_THE_BOT = new Set([
  'FUN_GAME_LABELS', 'SANCTION_TYPE_LABELS', 'SUGGESTION_STATUS_LABELS', 'STARBOARD_REMOVAL_LABELS',
  'FISH_RARITY_LABELS', 'TASK_PRIORITY_LABELS', 'DROP_REWARD_LABELS', 'CHANNEL_HEALTH_STATUS_LABELS', 'BAN_APPEAL_DECISION_LABELS',
]);

/** The names, in the translations, of the values the checks put in a message. */
const HOLES = {
  'budget.maxNodes': 'max',
  'nodes.length': 'count',
  'node.type': 'type',
  'edge.sourceHandle': 'from',
  'edge.targetHandle': 'to',
  'fromPort.type': 'from',
  'toPort.type': 'to',
  'input.label': 'input',
  'def.label': 'block',
  'getNodeDef(node.type)?.label ?? node.type': 'block',
  expression: 'pattern',
  MAX_MEMBER_DAYS: 'max',
  min: 'min',
  max: 'max',
  'COOLDOWN_SCOPE_LABELS[scope]': 'scope',
};

const snake = (name) => name
  .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
  .replace(/[^A-Za-z0-9]+/g, '_')
  .toLowerCase();

/** Words to translate, not a colour, a cron pattern or `A > B`. */
const hasWords = (text) => /\p{L}{2}/u.test(text);

const nameOf = (property) => property.key.name ?? property.key.value;
const constant = (key) => `T.${key.toUpperCase()}`;

/** Every node, the parents given with it. */
function walk(node, visit, parents = []) {
  visit(node, parents);
  for (const child of Object.values(node)) {
    for (const each of Array.isArray(child) ? child : [child]) {
      if (each && typeof each.type === 'string') walk(each, visit, [...parents, node]);
    }
  }
}

/** The texts found, by key. Two different ones under the same key are refused. */
export class Texts {
  french = new Map();

  add(key, text) {
    const known = this.french.get(key);
    if (known !== undefined && known !== text) throw new Error(`« ${key} » would name two texts:\n  ${known}\n  ${text}`);
    this.french.set(key, text);
    return key;
  }
}

export function reader(kotbo) {
  let parse;
  try {
    ({ parse } = createRequire(`${kotbo}/`)('acorn'));
  } catch {
    throw new Error('`acorn` is missing from `node_modules`: run `bun install` in the folder of the bot.');
  }
  return (code) => parse(code, { ecmaVersion: 'latest', sourceType: 'module' });
}

/** `block_send_embed_input_title`: the list, then each object on the way. */
function keyOf(parents) {
  const path = [];
  let names = ['id', 'key', 'value'];
  parents.forEach((parent, depth) => {
    if (parent.type === 'FunctionDeclaration') path.push(snake(parent.id.name));
    if (parent.type === 'VariableDeclarator' && !path.length) {
      path.push(LISTS[parent.id.name] ?? snake(parent.id.name));
      if (LISTS[parent.id.name]) names = ['type', 'key'];
    }
    if (parent.type === 'Property' && PARTS[nameOf(parent)]) {
      path.push(PARTS[nameOf(parent)]);
      // The `type` of a port or a field is the one of its value.
      names = ['id', 'key', 'value'];
    }
    // An object alone has the name of its constant.
    if (parent.type === 'ObjectExpression' && parents[depth - 1].type === 'ArrayExpression') {
      const name = names
        .map((wanted) => parent.properties.find((property) => property.type === 'Property' && nameOf(property) === wanted)?.value.value)
        .find((value) => typeof value === 'string');
      if (name) path.push(snake(name));
    }
  });
  return path;
}

/**
 * `code` with its texts replaced by constants, the texts put in `texts`. `file`
 * starts the key of a text another file already has a different one for.
 */
export function withConstants(code, parse, texts, file) {
  const tree = parse(code);
  const edits = [];
  const replace = (literal, path) => {
    const own = path.join('_');
    const isTaken = (texts.french.get(own) ?? literal.value) !== literal.value;
    const key = texts.add(isTaken ? `${file}_${own}` : own, literal.value);
    edits.push([literal.start, literal.end, constant(key)]);
  };

  // `flag(key, path, sentence, negativeSentence)`: the arguments named as a
  // shown property are texts too.
  const helpers = new Map();
  for (const node of tree.body) {
    if (node.type !== 'FunctionDeclaration') continue;
    const names = node.params.map((param) => (param.type === 'AssignmentPattern' ? param.left.name : param.name));
    if (names.some((name) => SHOWN.has(name))) helpers.set(node.id.name, names);
  }

  walk(tree, (node, parents) => {
    if (node.type === 'Property' && node.value.type === 'Literal' && typeof node.value.value === 'string' && hasWords(node.value.value)) {
      const list = parents.find((parent) => parent.type === 'VariableDeclarator')?.id.name;
      if (WRITTEN_BY_THE_BOT.has(list)) return;
      if (SHOWN.has(nameOf(node))) replace(node.value, [...keyOf(parents), snake(nameOf(node))]);
      else if (list?.endsWith('_LABELS')) replace(node.value, [snake(list), snake(nameOf(node))]);
    }
    // `Membre › ${port.label}`
    if (node.type === 'Property' && SHOWN.has(nameOf(node)) && node.value.type === 'TemplateLiteral') {
      const [first] = node.value.quasis;
      const [words] = first.value.cooked.match(/^\p{L}{2,}/u) ?? [];
      if (words) {
        const key = texts.add([...keyOf(parents), snake(nameOf(node))].join('_'), words);
        edits.push([first.start, first.start + words.length, `\${${constant(key)}}`]);
      }
    }
    if (node.type === 'CallExpression' && helpers.has(node.callee.name)) {
      helpers.get(node.callee.name).forEach((name, index) => {
        if (SHOWN.has(name)) replace(node.arguments[index], [...keyOf(parents), snake(node.arguments[0].value), snake(name)]);
      });
    }
  });

  for (const [start, end, by] of edits.sort((a, b) => b[0] - a[0])) code = code.slice(0, start) + by + code.slice(end);
  return code;
}

/**
 * The messages of the checks, whose code is left as it is: their code, the
 * words around their values and the names of those values. A message no table
 * can name the values of is given in `left`, and stays in French.
 */
export function messagesOf(code, parse, texts) {
  const messages = [];
  const left = [];
  walk(parse(code), (node) => {
    if (node.type !== 'ObjectExpression') return;
    const named = (wanted) => node.properties.find((property) => property.type === 'Property' && nameOf(property) === wanted)?.value;
    const issue = named('code')?.value;
    const message = named('message');
    if (!issue || !message) return;
    const key = `issue_${snake(issue)}`;
    const read = piecesOf(message, code);
    if (!read) {
      left.push(issue);
      return;
    }
    for (const { when, says, holes } of read) {
      const french = says.map((words, index) => words + (index < holes.length ? `{${holes[index]}}` : '')).join('');
      messages.push({ code: issue, says, holes, key: texts.add(when ? `${key}_${when}` : key, french) });
    }
  });
  return { messages, left };
}

/** One entry, or two when the message chooses between two words. */
function piecesOf(message, code) {
  if (message.type === 'Literal') return [{ says: [message.value], holes: [] }];
  if (message.type !== 'TemplateLiteral') return null;
  let entries = [{ says: [message.quasis[0].value.cooked], holes: [] }];
  for (const [index, value] of message.expressions.entries()) {
    const after = message.quasis[index + 1].value.cooked;
    const isChoice = value.type === 'ConditionalExpression' && value.test.type === 'BinaryExpression' && value.test.operator === '==='
      && [value.test.right, value.consequent, value.alternate].every((part) => typeof part.value === 'string');
    if (isChoice) {
      entries = entries.flatMap(({ says, holes }) => [[value.test.right.value, value.consequent.value], ['otherwise', value.alternate.value]]
        .map(([when, word]) => ({ when: snake(when), says: [...says.slice(0, -1), says.at(-1) + word + after], holes })));
      continue;
    }
    const name = HOLES[code.slice(value.start, value.end)];
    if (!name) return null;
    entries = entries.map(({ says, holes, ...rest }) => ({ ...rest, says: [...says, after], holes: [...holes, name] }));
  }
  return entries;
}

/** Left as they are in every language: an address, and the identifiers of buttons a second automation compares. */
const COMPARED = new Set(['discord.gg', 'inscription']);

/**
 * `code` with what the ready-made automations write (`{ from: 'text', template }`, and
 * the names of their variables) replaced by constants: they start in the visitor's
 * language, then are saved with the automation. The key names the automation, then the
 * field. A text of the same name in the same automation is numbered.
 */
export function withRecipeTexts(code, parse, texts) {
  const edits = [];
  walk(parse(code), (node, parents) => {
    if (node.type !== 'Property' || node.value.type !== 'Literal' || typeof node.value.value !== 'string') return;
    const text = node.value.value;
    const isWritten = nameOf(node) === 'template';
    // `name: 'avertissements'`: the variable a condition reads.
    const isVariable = nameOf(node) === 'name';
    if ((!isWritten && !isVariable) || COMPARED.has(text) || !hasWords(text.replace(/\{[\w.]+\}/g, ''))) return;
    const recipe = parents.filter((parent) => parent.type === 'ObjectExpression')
      .map((parent) => parent.properties.find((property) => property.type === 'Property' && nameOf(property) === 'id')?.value.value)
      .find(Boolean);
    const field = isVariable ? 'name' : nameOf(parents.findLast((parent) => parent.type === 'Property'));
    const base = `recipe_${snake(recipe)}_${snake(field)}`;
    let key = base;
    for (let at = 2; (texts.french.get(key) ?? text) !== text; at += 1) key = `${base}_${at}`;
    texts.add(key, text);
    edits.push([node.value.start, node.value.end, constant(key)]);
  });
  for (const [start, end, by] of edits.sort((a, b) => b[0] - a[0])) code = code.slice(0, start) + by + code.slice(end);
  return code;
}
