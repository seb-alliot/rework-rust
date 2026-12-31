/**
 * emojiBanService.ts - Emojis, stickers et serveurs d'origine interdits.
 *
 * Chaque règle porte sa propre sanction (voir autoSanction). Quatre types :
 *   EMOJI         emoji personnalisé, par id
 *   UNICODE       emoji natif (sans sélecteur de variation ni teinte de peau)
 *   STICKER       sticker, par id
 *   SOURCE_GUILD  tous les emojis et stickers venant d'un serveur
 *
 * Limite connue : le serveur d'origine d'un emoji n'est retrouvé que si Kotbo
 * est lui-même sur ce serveur (cache d'emojis du client). Les stickers sont
 * résolus par l'API, donc sans cette limite.
 * Les réactions ne sont pas analysées, seulement le contenu des messages.
 */

import { GuildFeature, type Client, type Message } from 'discord.js';

const EMOJI_BAN_KINDS = ['EMOJI', 'UNICODE', 'STICKER', 'SOURCE_GUILD'] as const;
export type EmojiBanKind = (typeof EMOJI_BAN_KINDS)[number];

/** Clé canonique d'un emoji natif : sans sélecteur de variation ni teinte de peau. */
export function normalizeUnicodeEmoji(value: string): string {
  return value.replace(/️/g, '').replace(/[\u{1F3FB}-\u{1F3FF}]/gu, '');
}

// ── Extraction ───────────────────────────────────────────────────────────────

export type FoundCustomEmoji = { id: string; name: string; animated: boolean };

const CUSTOM_EMOJI = /<(a?):(\w+):(\d{17,20})>/g;
const UNICODE_EMOJI = /^(?:\p{Extended_Pictographic}|\p{Regional_Indicator}{2}|[0-9#*]️?⃣)/u;
const segmenter = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

export function isUnicodeEmoji(grapheme: string): boolean {
  return UNICODE_EMOJI.test(grapheme);
}

export function extractCustomEmojis(content: string): FoundCustomEmoji[] {
  const found = new Map<string, FoundCustomEmoji>();
  for (const m of content.matchAll(CUSTOM_EMOJI)) {
    if (!found.has(m[3]!)) found.set(m[3]!, { id: m[3]!, name: m[2]!, animated: m[1] === 'a' });
  }
  return [...found.values()];
}

/** Emojis natifs du texte, dédoublonnés, sous leur clé canonique. */
export function extractUnicodeEmojis(content: string): string[] {
  const text = content.replace(CUSTOM_EMOJI, ' ');
  const found = new Set<string>();
  for (const { segment } of segmenter.segment(text)) {
    if (isUnicodeEmoji(segment)) found.add(normalizeUnicodeEmoji(segment));
  }
  return [...found];
}

// Fiches que Kotbo tient de sa propre présence : comme Discord, un serveur privé ne se révèle pas à un autre.
const PRIVATE_SOURCES = new Set(['bot', 'cache']);

export function isPublicGuildRecord(client: Client, row: { guildId: string; source: string }): boolean {
  return !PRIVATE_SOURCES.has(row.source) || Boolean(client.guilds.cache.get(row.guildId)?.features.includes(GuildFeature.Discoverable));
}

export function customEmojiUrl(id: string, animated: boolean): string {
  return `https://cdn.discordapp.com/emojis/${id}.${animated ? 'gif' : 'png'}?size=64`;
}

// ── Serveur d'origine ────────────────────────────────────────────────────────

const stickerGuildCache = new Map<string, string | null>();

export function emojiSourceGuildId(client: Client, emojiId: string): string | null {
  return client.emojis.cache.get(emojiId)?.guild.id ?? null;
}

export async function stickerSourceGuildId(message: Message, stickerId: string): Promise<string | null> {
  if (stickerGuildCache.has(stickerId)) return stickerGuildCache.get(stickerId)!;
  const item = message.stickers.get(stickerId);
  const full = item ? await item.fetch().catch(() => null) : null;
  const guildId = full?.guildId ?? null;
  stickerGuildCache.set(stickerId, guildId);
  if (stickerGuildCache.size > 2000) stickerGuildCache.delete(stickerGuildCache.keys().next().value!);
  return guildId;
}
