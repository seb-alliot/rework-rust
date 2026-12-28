// The rules of the automatic threads, as the bot applies them
// (`packages/shared/src/autoThread`): what a set of rules may hold, the name it gives a
// thread, and the text it is copied as.
const LIMITS = {
  name: 80, conditions: 20, depth: 3, condition: 200, ids: 25, rules: 5, rule: 100,
  warning: 500, shortestDelay: 5, longestDelay: 3600, threadName: 100,
};
const TRIGGERS = ['all', 'text', 'links', 'media', 'custom'];
const NAMINGS = ['first_line', 'author', 'author_first_line', 'date', 'custom'];
const RULES = ['template', 'first_line', 'embed_title', 'regex'];
const RENAMERS = ['moderators', 'author_and_moderators', 'everyone'];
const REJECTIONS = ['keep', 'warn', 'delete'];
const ARCHIVES = [60, 1440, 4320, 10080];
/** What each condition asks for. */
const ASKED = {
  always: '', has_text: '', has_link: '', has_media: '', has_attachment: '', contains: 'text',
  starts_with: 'text', matches_regex: 'regex', min_length: 'number', max_length: 'number',
  author_has_role: 'ids', author_is: 'ids', is_bot: '', is_webhook: '', is_reply: '',
};

// The patterns that may take forever (`regexSafety.ts`).
const NESTED_QUANTIFIER = /\((?:[^()\\]|\\.)*(?:[+*]|\{\d+,\d*\})(?:[^()\\]|\\.)*\)(?:[+*]|\{\d+,?\d*\})/;
const ALTERNATION_UNDER_QUANTIFIER = /\((?:[^()\\]|\\.)*\|(?:[^()\\]|\\.)*\)(?:[+*]|\{\d+,\d*\})/;
const BACKREFERENCE = /\\[1-9]|\\k</;

/** A refusal, by the code its text has. */
class Refusal extends Error {}
const refuse = (code) => { throw new Refusal(code); };

const pick = (list, value, usual) => (list.includes(value) ? value : usual);
const contentOf = (value) => (value && typeof value === 'object' ? value : {});
const cut = (value, most) => (typeof value === 'string' ? value.slice(0, most) : '');
function whole(value, least, most, usual) {
  const number = Math.floor(Number(value));
  return Number.isFinite(number) ? Math.min(most, Math.max(least, number)) : usual;
}

function checkPattern(pattern) {
  if (!pattern || pattern.length > LIMITS.condition) return 'regex_invalid';
  if ([NESTED_QUANTIFIER, ALTERNATION_UNDER_QUANTIFIER, BACKREFERENCE].some((unsafe) => unsafe.test(pattern))) return 'regex_unsafe';
  try {
    new RegExp(pattern, 'i');
    return null;
  } catch {
    return 'regex_invalid';
  }
}

function checkedValue(value, most, isPattern, missing) {
  const text = cut(value, most);
  if (!text.trim()) refuse(missing);
  const problem = isPattern && checkPattern(text);
  if (problem) refuse(problem);
  return text;
}

function conditionOf(raw, depth, budget) {
  if (!raw || typeof raw !== 'object') refuse('condition_value_required');
  budget.count += 1;
  if (budget.count > LIMITS.conditions) refuse('conditions_too_large');
  const negate = raw.negate === true;
  if (raw.kind === 'group') {
    if (depth >= LIMITS.depth) refuse('conditions_too_deep');
    const children = Array.isArray(raw.children) ? raw.children : [];
    return { kind: 'group', op: raw.op === 'any' ? 'any' : 'all', negate, children: children.map((child) => conditionOf(child, depth + 1, budget)) };
  }
  const type = pick(Object.keys(ASKED), raw.type, 'always');
  const asked = ASKED[type];
  const rule = { kind: 'rule', type, negate };
  if (asked === 'text' || asked === 'regex') rule.value = checkedValue(raw.value, LIMITS.condition, asked === 'regex', 'condition_value_required');
  else if (asked === 'number') rule.value = String(whole(raw.value, 0, 4000, 0));
  else if (asked === 'ids') {
    const ids = (Array.isArray(raw.ids) ? raw.ids : []).filter((id) => typeof id === 'string' && /^\d{17,20}$/.test(id)).slice(0, LIMITS.ids);
    if (!ids.length) refuse('condition_value_required');
    rule.ids = [...new Set(ids)];
  }
  return rule;
}

function namingRuleOf(raw) {
  const { type: kind, value } = contentOf(raw);
  const type = pick(RULES, kind, 'template');
  if (type === 'first_line' || type === 'embed_title') return { type };
  return { type, value: checkedValue(value, LIMITS.rule, type === 'regex', 'naming_rule_value_required') };
}

/** What `read` gives; when it is refused, `usual`, unless `isUsed`. */
function readOr(read, usual, isUsed) {
  try {
    return read();
  } catch (error) {
    if (isUsed || !(error instanceof Refusal)) throw error;
    return usual;
  }
}

/** `{ settings }`, put right as the bot does, or `{ refusal }`, a code. */
export function checkSettings(raw) {
  const input = contentOf(raw);
  try {
    const name = typeof input.name === 'string' ? input.name.trim().slice(0, LIMITS.name) : 'Configuration';
    if (!name) refuse('name_required');
    const trigger = pick(TRIGGERS, input.trigger, 'all');
    const hasConditions = input.conditions && typeof input.conditions === 'object';
    const conditions = hasConditions ? readOr(() => conditionOf(input.conditions, 0, { count: 0 }), null, trigger === 'custom') : null;
    const namingMode = pick(NAMINGS, input.namingMode, 'first_line');
    const rules = Array.isArray(input.namingRules) ? input.namingRules : [];
    if (rules.length > LIMITS.rules) refuse('naming_rules_too_many');
    const namingRules = rules.map((rule) => readOr(() => namingRuleOf(rule), null, namingMode === 'custom')).filter(Boolean);
    return {
      settings: {
        name,
        enabled: input.enabled !== false,
        trigger,
        conditions,
        namingMode,
        namingRules,
        archiveMinutes: pick(ARCHIVES, Number(input.archiveMinutes), 1440),
        renamePermission: pick(RENAMERS, input.renamePermission, 'moderators'),
        allowBots: input.allowBots === true,
        rejectAction: pick(REJECTIONS, input.rejectAction, 'keep'),
        rejectDelaySeconds: whole(input.rejectDelaySeconds, LIMITS.shortestDelay, LIMITS.longestDelay, 60),
        rejectMessage: typeof input.rejectMessage === 'string' ? input.rejectMessage.trim().slice(0, LIMITS.warning) || null : null,
      },
    };
  } catch (error) {
    if (error instanceof Refusal) return { refusal: error.message };
    throw error;
  }
}

/** Whether no message can be refused: what to do with those that are is then no use. */
export function acceptsAll({ trigger, conditions }) {
  if (trigger !== 'custom') return trigger === 'all';
  if (!conditions) return true;
  if (conditions.kind === 'rule') return conditions.type === 'always' && !conditions.negate;
  return !conditions.negate && !conditions.children.length;
}

const collapse = (text) => text.replace(/\s+/g, ' ').trim();
const shorten = (text, most) => (text.length <= most ? text : `${text.slice(0, most - 1).trimEnd()}…`);

function firstLineOf(content) {
  const lines = content.split(/\r?\n/).map((line) => collapse(line.replace(/^\s*(#{1,3}\s+|>\s*|[-*]\s+|\d+\.\s+)/, '').replace(/[*_~`|]+/g, '')));
  return lines.find(Boolean) ?? '';
}

/** A message to show the name of its thread with. */
const EXAMPLES = {
  fr: { content: 'Une idée pour notre communauté\nEt si on organisait un tournoi chaque mois ? https://exemple.fr', channel: 'idées' },
  en: { content: 'An idea for our community\nWhat about a monthly tournament? https://example.com', channel: 'ideas' },
};
const AUTHOR = { displayName: 'Alex', username: 'alex' };
const SENT_AT = new Date(Date.UTC(2026, 9, 10, 14, 30));

function filled(template, values) {
  let isMissing = false;
  const text = template.replace(/\{(\w+)\}/g, (mark, key) => {
    if (!(key in values)) return mark;
    if (!values[key]) isMissing = true;
    return values[key];
  });
  // The next rule is better than « Bug: ».
  return isMissing ? null : collapse(text) || null;
}

function namedBy({ type, value }, content, values) {
  if (type === 'first_line') return firstLineOf(content) || null;
  // The example has no embed.
  if (type === 'embed_title') return null;
  if (type === 'template') return value ? filled(value, values) : null;
  if (!value || checkPattern(value)) return null;
  const match = new RegExp(value, 'i').exec(content.slice(0, 4000));
  return match && (collapse(match[1] ?? match[0]) || null);
}

/** The name of the thread of the example, the `count`th one. */
export function exampleName({ namingMode, namingRules }, language, count) {
  const { content, channel } = EXAMPLES[language];
  const format = (options) => new Intl.DateTimeFormat(language === 'fr' ? 'fr-FR' : 'en-GB', { timeZone: 'Europe/Paris', ...options }).format(SENT_AT);
  const author = AUTHOR.displayName;
  const firstLine = firstLineOf(content);
  const date = format({ day: '2-digit', month: '2-digit', year: 'numeric' });
  const values = { ...AUTHOR, firstLine, content: collapse(content), embedTitle: '', channel, date, time: format({ hour: '2-digit', minute: '2-digit' }), count: String(count) };
  let name = null;
  if (namingMode === 'first_line') name = firstLine;
  else if (namingMode === 'author_first_line') name = `${language === 'fr' ? `Fil de ${author}` : `Thread by ${author}`} - ${shorten(firstLine, 40)}`;
  else if (namingMode === 'date') name = `${author} · ${date}`;
  else if (namingMode === 'custom') {
    for (const rule of namingRules) {
      name ||= namedBy(rule, content, values);
    }
  }
  return shorten(collapse(name || author), LIMITS.threadName);
}

const KIND = 'kotbo.autothread';

export const written = (settings) => JSON.stringify({ kind: KIND, version: 1, config: settings }, null, 2);

/** What `checkSettings` says of a text once copied. The channel isn't in it. */
export function readWritten(text) {
  let read;
  try {
    read = JSON.parse(text);
  } catch {
    return { refusal: 'json_invalid' };
  }
  if (!read || typeof read !== 'object') return { refusal: 'json_invalid' };
  return checkSettings(read.kind === KIND && read.config ? read.config : read);
}
