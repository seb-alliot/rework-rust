// How a step of a trace reads: its labels, its values, and what it did on
// Discord (or would have done, for a trial). `workflowReplay.ts` and
// `workflowTest.ts`.
import { getNodeDef } from '../../../../shared/workflow/catalog.js';
import { text } from './dom.js';

/** The label of an input or an output, its id when it has none. */
export function portLabel(nodeType, portId, side) {
  const port = getNodeDef(nodeType)?.[side].find((entry) => entry.id === portId);
  return port?.label || portId;
}

const EMPTY = { kind: 'empty', text: '-' };

/** `{kind, text}`: a `mention` is shown as a badge, as Discord does. */
export function readValue(value) {
  if (value === null || value === undefined || value === '') return EMPTY;
  if (typeof value === 'boolean') return { kind: 'text', text: value ? text.wfp_yes : text.wfp_no };
  if (Array.isArray(value)) {
    if (value.length === 0) return EMPTY;
    return { kind: 'text', text: value.map((item) => readValue(item).text).join(', ') };
  }
  if (typeof value === 'object') {
    switch (value.kind) {
      case 'Member': return { kind: 'mention', text: `@${value.displayName || value.tag}` };
      case 'Role': return { kind: 'mention', text: `@${value.name}` };
      case 'Channel': return { kind: 'mention', text: `#${value.name}` };
      case 'Message': return { kind: 'text', text: value.content ?? '' };
      default: return { kind: 'text', text: JSON.stringify(value) };
    }
  }
  return { kind: 'text', text: String(value) };
}

const DEFAULT_COLOR = '#5865F2';

function textOf(value) {
  const read = readValue(value);
  return read.kind === 'empty' ? '' : read.text;
}

function channelName(value, fallback) {
  return value?.kind === 'Channel' && value.name ? value.name : fallback;
}

/** Only a hexadecimal colour is kept: it ends up in a style. */
export function embedColor(raw) {
  return typeof raw === 'string' && /^#[0-9a-f]{6}$/i.test(raw) ? raw : DEFAULT_COLOR;
}

/** The message as Discord got it (or would have), for the actions that write. */
export function messagePreviewOf(nodeType, inputs, config = {}) {
  switch (nodeType) {
    case 'SendMessage':
    case 'KeepMessage':
      return { channel: channelName(inputs.channel, text.wfm_preview_channel), content: textOf(inputs.text) };
    case 'ReplyToMessage':
      return { channel: text.wfm_preview_channel, content: textOf(inputs.text) };
    case 'SendEmbed': {
      const content = textOf(inputs.content);
      return {
        channel: channelName(inputs.channel, text.wfm_preview_channel),
        ...(content ? { content } : {}),
        embed: { title: textOf(inputs.title), description: textOf(inputs.description), color: embedColor(config.color) },
      };
    }
    case 'SendLogMessage':
      return { channel: 'logs', embed: { title: '', description: textOf(inputs.text), color: DEFAULT_COLOR } };
    default:
      return null;
  }
}

const ROLE_ACTIONS = { AddRole: true, AddTemporaryRole: true, RemoveRole: false };

/** `{member, role, added}` for a step that gives or takes a role. */
export function roleChangeOf(nodeType, inputs) {
  if (!Object.hasOwn(ROLE_ACTIONS, nodeType)) return null;
  const member = readValue(inputs.member);
  const role = readValue(inputs.role);
  if (member.kind !== 'mention' || role.kind !== 'mention') return null;
  return { member: member.text, role: role.text, added: ROLE_ACTIONS[nodeType] };
}

/**
 * The permission the error says is missing, to tell what to do. `channel` is
 * `null` when it is missing on the whole server. The wording is the bot's
 * (`describeMissingPermissions`).
 */
export function permissionHint(error) {
  const match = error?.match(/il manque au bot (.+) (?:dans #(.+)|sur le serveur)$/);
  if (!match) return null;
  const permissions = [...match[1].matchAll(/« ([^»]+) »/g)].map((entry) => entry[1]);
  return permissions.length > 0 ? { permissions, channel: match[2] ?? null } : null;
}

/**
 * The status a trial is replayed under. A suspended one stopped on a wait: the
 * rest wasn't gone through, and calling it completed would say it was checked.
 */
export function testReplayStatus(status) {
  return status === 'SUSPENDED' ? 'WAITING' : status;
}

/** The node of the step that failed last, if any. */
export function failedNodeId(steps) {
  return steps.findLast((step) => step.status === 'ERROR')?.nodeId ?? null;
}
