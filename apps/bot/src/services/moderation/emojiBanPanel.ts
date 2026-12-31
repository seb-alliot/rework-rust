/**
 * emojiBanPanel.ts - Panneau « Interdire des emojis / stickers » du clic droit.
 *
 * Étape 1 : liste des emojis (natifs et personnalisés), stickers et serveurs
 * d'origine du message, choix multiple de ce qu'il faut interdire.
 * Étape 2 : une sanction par élément choisi, un élément à la fois.
 *
 * L'état du panneau vit 15 min dans Redis (jeton dans le customId) : il est
 * éphémère et propre à celui qui l'a ouvert. Le bot Rust le reprend quand il
 * tient l'AutoMod (`emoji_bans/panel/sessions.rs`, même clé, mêmes champs).
 * Sans Redis, il reste dans la mémoire de ce bot.
 */

import { randomBytes } from 'node:crypto';
import { StringSelectMenuBuilder, type Message } from 'discord.js';
import { actionRow, separator } from '@arcscord/components';
import { kotboContainer, truncate } from '../../utils/embeds.js';
import { getRedis } from '../../infra/redis.js';
import { logger } from '../../utils/logger.js';
import prisma from '../../utils/db.js';
import * as m from '../../lib/paraglide/messages.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import {
  customEmojiUrl,
  emojiSourceGuildId,
  extractCustomEmojis,
  extractUnicodeEmojis,
  isPublicGuildRecord,
  stickerSourceGuildId,
  type EmojiBanKind,
} from './emojiBanService.js';

const SESSION_TTL_MS = 15 * 60_000;
type Item = { kind: EmojiBanKind; key: string; name: string; iconUrl: string | null; display: string };
type Session = {
  guildId: string;
  locale: BotLocale;
  invokerId: string;
  items: Item[];
  queue: number[];
  results: string[];
  at: number;
};

const sessions = new Map<string, Session>();

const sessionKey = (token: string) => `automod:emoji-ban-panel:${token}`;

async function saveSession(token: string, session: Session): Promise<void> {
  try {
    const saved = await getRedis()?.set(sessionKey(token), JSON.stringify(session), 'EX', SESSION_TTL_MS / 1000);
    if (saved) return;
  } catch (err) {
    logger.warn('EmojiBan', 'Panneau gardé en mémoire, Redis ne répond pas :', err);
  }
  for (const [known, s] of sessions) if (Date.now() - s.at > SESSION_TTL_MS) sessions.delete(known);
  sessions.set(token, session);
}

async function newSession(session: Omit<Session, 'at'>): Promise<string> {
  const token = randomBytes(6).toString('hex');
  await saveSession(token, { ...session, at: Date.now() });
  return token;
}

async function collectItems(message: Message<true>, locale: BotLocale): Promise<Item[]> {
  const o = { locale };
  const items: Item[] = [];
  const sources = new Map<string, number>();
  const addSource = (guildId: string | null) => {
    if (!guildId || guildId === message.guildId) return;
    sources.set(guildId, (sources.get(guildId) ?? 0) + 1);
  };

  for (const e of extractCustomEmojis(message.content)) {
    items.push({ kind: 'EMOJI', key: e.id, name: e.name, iconUrl: customEmojiUrl(e.id, e.animated), display: `<${e.animated ? 'a' : ''}:${e.name}:${e.id}> \`:${e.name}:\`` });
    addSource(emojiSourceGuildId(message.client, e.id));
  }
  for (const char of extractUnicodeEmojis(message.content)) {
    items.push({ kind: 'UNICODE', key: char, name: char, iconUrl: null, display: m.x7_emojiban_display_unicode({ char }, o) });
  }
  for (const s of message.stickers.values()) {
    items.push({ kind: 'STICKER', key: s.id, name: s.name, iconUrl: s.url, display: m.x7_emojiban_display_sticker({ name: s.name }, o) });
    addSource(await stickerSourceGuildId(message, s.id));
  }

  if (sources.size > 0) {
    const known = await prisma.discordExternalGuild.findMany({ where: { guildId: { in: [...sources.keys()] } }, select: { guildId: true, name: true, source: true } });
    const records = new Map(known.map((g) => [g.guildId, g]));
    for (const guildId of sources.keys()) {
      const live = message.client.guilds.cache.get(guildId);
      // Sans fiche, le serveur n'est connu que par la présence de Kotbo : même règle qu'une fiche `cache`.
      const record = records.get(guildId) ?? { guildId, name: live?.name ?? guildId, source: 'cache' };
      const shown = isPublicGuildRecord(message.client, record);
      const name = shown ? record.name : guildId;
      const iconUrl = shown ? live?.iconURL() ?? null : null;
      items.push({ kind: 'SOURCE_GUILD', key: guildId, name, iconUrl, display: m.x7_emojiban_display_source({ name }, o) });
    }
  }
  return items.slice(0, 25);
}

/** Étape 1, appelée par l'action du registre. */
export async function buildEmojiBanPicker(message: Message<true>, invokerId: string) {
  const locale = await resolveGuildLocale(message.guildId, message.guild.preferredLocale);
  const o = { locale };
  const items = await collectItems(message, locale);
  if (items.length === 0) {
    return kotboContainer({ color: 'warning', title: m.x7_emojiban_empty_title({}, o), fields: [m.x7_emojiban_empty_body({}, o)] });
  }

  const token = await newSession({ guildId: message.guildId, locale, invokerId, items, queue: [], results: [] });
  const select = new StringSelectMenuBuilder()
    .setCustomId(`emojiban:pick:${token}`)
    .setPlaceholder(m.x7_emojiban_pick_placeholder({}, o))
    .setMinValues(1)
    .setMaxValues(items.length)
    .addOptions(items.map((item, i) => ({
      label: truncate(item.kind === 'SOURCE_GUILD' ? m.x7_emojiban_label_server({ name: item.name }, o) : item.kind === 'STICKER' ? m.x7_emojiban_label_sticker({ name: item.name }, o) : item.kind === 'EMOJI' ? `:${item.name}:` : item.name, 100),
      value: String(i),
      description: { EMOJI: m.x7_emojiban_desc_emoji({}, o), UNICODE: m.x7_emojiban_desc_unicode({}, o), STICKER: m.x7_emojiban_desc_sticker({}, o), SOURCE_GUILD: m.x7_emojiban_desc_source({}, o) }[item.kind],
    })));

  return kotboContainer({
    color: 'primary',
    title: m.x7_emojiban_picker_title({}, o),
    fields: [
      items.map((item, i) => `**${i + 1}.** ${item.display}`).join('\n'),
      separator({ divider: true, spacing: 'small' }),
      actionRow(select),
      m.x7_emojiban_picker_hint({}, o),
    ],
  });
}
