// What Discord will show of the message of a step, as `StepMessagePreview.svelte`.
import { findToken } from '../workflow_format/library.js';
import { bare, editing, el, text } from '../dom.js';

const ROOT_EXAMPLES = {
  Member: () => 'Alice',
  Channel: () => text.wfp_channel,
  Role: () => text.wfp_role,
  Message: () => text.wfp_message,
  Number: () => '5',
  Boolean: () => text.wfp_yes,
};

const PROPERTY_EXAMPLES = {
  displayName: () => 'Alice', tag: () => 'alice', id: () => '123456789012345678',
  accountAgeDays: () => '120', joinedDaysAgo: () => '0', riskScore: () => '0',
  serverTag: () => 'KTB', roleCount: () => '3', level: () => '12',
  isBot: () => text.wfp_no, roles: () => text.wfp_role, content: () => text.wfp_message,
  author: () => 'Alice', channel: () => text.wfp_channel, length: () => '16',
  name: () => text.wfp_channel, categoryName: () => 'Discussion', memberCount: () => '250',
  hour: () => '14', weekday: () => text.anx_rep_day_1, coins: () => '100', memberToday: () => '1', memberThisHour: () => '1',
};

/** `previewTemplate` of `workflowPreview.ts`, as one text. */
export function previewText(template, triggerType, guildName) {
  return String(template).split(/(\{[a-zA-Z0-9_.]+\})/).map((piece) => {
    const token = piece.startsWith('{') ? findToken(triggerType, piece.slice(1, -1)) : undefined;
    if (!token) return piece;
    if (token.path === 'guild.name') return guildName || text.wfp_guild;
    if (!token.root) {
      const example = PROPERTY_EXAMPLES[token.path.slice(token.path.lastIndexOf('.') + 1)];
      if (example) return example();
    }
    return ROOT_EXAMPLES[token.type]?.() ?? token.label;
  }).join('');
}

/**
 * `StepMessagePreview.svelte`: the message, the variables filled by an example,
 * in the page's `<template data-message-preview>`.
 */
export function messagePreview(step, triggerType, guildName) {
  const model = document.querySelector('template[data-message-preview]');
  if (!model) return el('span');
  const preview = model.content.firstElementChild.cloneNode(true);
  const render = (ref) => (ref?.from === 'text' ? previewText(ref.template, triggerType, guildName) : '');
  const channelId = step.values.channel?.from === 'channel' ? step.values.channel.channelId : null;
  const channel = editing.channels.find((each) => each.id === channelId);
  preview.querySelector('.discord-message-preview__channel').textContent = `#${channel ? bare(channel.name) : text.wfp_channel}`;
  const content = preview.querySelector('.discord-message-preview__content');
  const embed = preview.querySelector('.discord-embed-preview');
  if (step.action !== 'SendEmbed') {
    content.textContent = render(step.values.text);
    embed.remove();
    return preview;
  }
  const words = render(step.values.content);
  content.textContent = words;
  content.hidden = !words;
  const color = step.values.color?.from === 'text' && /^#[0-9a-f]{6}$/i.test(step.values.color.template) ? step.values.color.template : '#5865f2';
  embed.style.setProperty('--embed-color', color);
  const title = render(step.values.title);
  const description = render(step.values.description);
  embed.querySelector('.discord-embed-preview__title').textContent = title;
  embed.querySelector('.discord-embed-preview__title').hidden = !title;
  embed.querySelector('.discord-embed-preview__body').textContent = description;
  embed.querySelector('.discord-embed-preview__body').hidden = !description;
  return preview;
}
