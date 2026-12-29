// `ai_help/ai_help.html`: has a text written by the AI from what the member has under
// their eyes, then puts it in the field, or copies it, once they have read it again.
import { notices } from 'kotbo/notices';
import { onPart } from 'kotbo/page';
import { readOrNull } from 'kotbo/read';
import { send } from 'kotbo/send';
import { near, whatIsRead } from './what_is_read.js';
import { withoutNames } from './without_names.js';

// The most the server takes.
const LONGEST = 12_000;
const PATIENCE = 120_000;

const parts = document.getElementById('ai-help-parts');
const address = () => `/api/dashboard/guilds/${document.body.dataset.guild}/ai/assist`;

/** What an `ai_help` drawn by a script reads and fills by itself. */
const given = new WeakMap();
const dressed = new WeakSet();
/** Forgets what was asked. */
const forgets = new WeakMap();

// Asked once a page: the settings of the AI are on another one.
let asked = null;
document.addEventListener('kotbo:leaves', () => { asked = null; });
const allowedTasks = () => (asked ??= readOrNull(address()).then((answer) => answer?.tasks ?? []));

/** Puts `text` in the fields of `data-into`: each takes a part of it when there are several. */
function fill(help, text) {
  const fields = near(help, help.dataset.into);
  const pieces = fields.length > 1 ? text.split(/^\s*---\s*$/m).map((piece) => piece.trim()) : [text];
  fields.forEach((field, index) => {
    const piece = pieces[index] ?? '';
    field.value = field.maxLength > 0 ? piece.slice(0, field.maxLength) : piece;
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

function usesOf(help) {
  return given.get(help)?.uses ?? (help.dataset.into ? (text) => fill(help, text) : null);
}

const tooLong = () => new Promise((_, reject) => { setTimeout(reject, PATIENCE, new Error('ai help: too long')); });

function connect(help) {
  const part = (name) => help.querySelector(`[data-ai-${name}]`);
  const [opens, panel, instruction, writes, refused, draft, result] = ['opens', 'panel', 'instruction', 'writes', 'refused', 'draft', 'result'].map(part);
  // What comes back after the window was closed is for another one.
  let turn = 0;

  const show = (isShown) => {
    panel.hidden = !isShown;
    opens.setAttribute('aria-expanded', String(isShown));
  };
  const refuse = (why) => {
    refused.textContent = why;
    refused.hidden = !why;
  };
  const wait = (isWaiting) => {
    writes.disabled = isWaiting;
    writes.setAttribute('aria-busy', String(isWaiting));
  };

  async function write() {
    const { text: source, names } = given.has(help) ? { text: given.get(help).reads(), names: [] } : whatIsRead(help);
    const { text, restore } = withoutNames(source.slice(0, LONGEST), names);
    const wish = instruction.value.trim();
    if (!text.trim() && !wish) return refuse(parts.dataset.nothing);
    turn += 1;
    const mine = turn;
    wait(true);
    refuse('');
    try {
      const locale = document.documentElement.lang === 'en' ? 'en' : 'fr';
      const written = await Promise.race([send('POST', address(), { task: help.dataset.aiHelp, input: text.slice(0, LONGEST), instruction: wish, locale }), tooLong()]);
      if (mine !== turn) return;
      result.value = restore(written.text);
      part('uses').hidden = !usesOf(help);
      draft.hidden = false;
    } catch (error) {
      if (mine === turn) refuse(error.explained || error.reason || parts.dataset.failed);
    } finally {
      if (mine === turn) wait(false);
    }
  }

  opens.addEventListener('click', () => show(panel.hidden));
  writes.addEventListener('click', write);
  part('uses').addEventListener('click', () => {
    usesOf(help)(result.value);
    show(false);
  });
  part('copies').addEventListener('click', async () => {
    await navigator.clipboard.writeText(result.value);
    notices.success(parts.dataset.copied);
  });
  forgets.set(help, () => {
    turn += 1;
    show(false);
    wait(false);
    refuse('');
    draft.hidden = true;
    instruction.value = '';
    result.value = '';
  });
}

async function dress(help) {
  if (!parts || dressed.has(help)) return;
  dressed.add(help);
  if (!(await allowedTasks()).includes(help.dataset.aiHelp)) return;
  help.append(parts.content.cloneNode(true));
  connect(help);
  help.hidden = false;
}

/** Has `help` read by `reads()` and its draft used by `uses(text)`. */
export function wire(help, { reads, uses }) {
  given.set(help, { reads, uses });
  dress(help);
}

/** The same help, for what a script draws. */
export function drawnHelp(task, wiring) {
  const help = document.createElement('div');
  help.className = 'ai-help';
  help.hidden = true;
  help.dataset.aiHelp = task;
  wire(help, wiring);
  return help;
}

onPart('[data-ai-help]', dress);
// A window opened again is about something else. `close` doesn't bubble.
document.addEventListener('close', ({ target }) => {
  if (target instanceof Element) target.querySelectorAll('[data-ai-help]').forEach((help) => forgets.get(help)?.());
}, { capture: true });
