/** Les messages Discord d'un quiz, en Components V2 : l'annonce. La question et les résultats partent de Rust. */
import {
  ContainerBuilder,
  MessageFlags,
  SeparatorBuilder,
  TextDisplayBuilder,
} from 'discord.js';
import * as m from '../../lib/paraglide/messages.js';
import type { BotLocale } from '../../utils/i18n.js';
import { COLORS_RAW, truncate } from '../../utils/embeds.js';
import { E, resolveEmojiShortcodes } from '../../utils/emojis.js';

const text = (content: string) => new TextDisplayBuilder().setContent(content);
const divider = () => new SeparatorBuilder().setDivider(true);
const heading = (icon: string, title: string) => text(`### ${icon} ${truncate(resolveEmojiShortcodes(title), 200)}`);

/** `embeds` et `content` vidés : la même charge sert à l'envoi et à l'édition d'un ancien message. */
function payload(container: ContainerBuilder) {
  return { components: [container], flags: MessageFlags.IsComponentsV2 as const, allowedMentions: { parse: [] } };
}

export function quizAnnouncement(locale: BotLocale, title: string, description: string) {
  return payload(new ContainerBuilder()
    .setAccentColor(COLORS_RAW.info)
    .addTextDisplayComponents(heading(E.trophy, title), text(truncate(description, 3000)))
    .addSeparatorComponents(divider())
    .addTextDisplayComponents(text(`-# ${E.clock} ${m.quiz_msg_waiting({}, { locale })}`)));
}
