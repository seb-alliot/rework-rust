// What a trigger needs to happen: a module that is on, a channel, a permission.
import { readOrNull } from 'kotbo/read';
import { editing, el, icon, text } from '../dom.js';

function notice(warning, words, link) {
  return el('p', { class: `wf-hint${warning ? ' wf-hint--warning' : ''}` },
    icon(warning ? 'alert-triangle' : 'info', 14),
    el('span', {}, words, link && ' ', link && el('a', { href: link.href }, link.label)));
}

/** Where the other pages of the server are: `/dashboard/{id}`. */
function pageOf(path, here) {
  return here.replace(/\/[^/]+$/, path);
}

/** `FunTriggerNotice.svelte`: the fun module and a game's channel are needed. */
export async function funTriggerNotice(api, here) {
  const modules = { href: pageOf('/modules', here), label: text.wf_fun_notice_modules_link };
  if (editing.off.includes('fun')) return notice(true, text.wf_fun_notice_module_off, modules);
  // Quiet: a member without the fun page may still edit the automations.
  const config = (await readOrNull(`${api}/fun`))?.config;
  if (!config) return null;
  const channels = { guessNumber: Boolean(config.funGuessNumberChannelId), emojiRiddle: Boolean(config.funEmojiRiddleChannelId) };
  const fun = { href: pageOf('/fun', here), label: text.wf_fun_notice_fun_link };
  if (!channels.guessNumber && !channels.emojiRiddle) return notice(true, text.wf_fun_notice_no_channel, fun);
  if (channels.guessNumber !== channels.emojiRiddle) {
    return notice(false, channels.guessNumber ? text.wf_fun_notice_only_guess : text.wf_fun_notice_only_riddle, fun);
  }
  return null;
}

/** `InviteTriggerNotice.svelte`: the logs module spots the invitation used. */
export function inviteTriggerNotice(here) {
  if (editing.off.includes('logs')) {
    return notice(true, text.wf_invite_notice_module_off, { href: pageOf('/modules', here), label: text.wf_fun_notice_modules_link });
  }
  return notice(false, text.wf_invite_notice_permission);
}

/** `ReputationTriggerNotice.svelte`. */
export function reputationTriggerNotice(here) {
  if (editing.off.includes('reputation')) {
    return notice(true, text.wf_reputation_notice_module_off, { href: pageOf('/modules', here), label: text.wf_fun_notice_modules_link });
  }
  return notice(false, text.wf_reputation_notice_info);
}
