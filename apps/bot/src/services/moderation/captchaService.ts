import { type Client, type Guild, type GuildMember, type TextChannel, ActionRowBuilder, AttachmentBuilder, ButtonBuilder, ButtonStyle, EmbedBuilder, PermissionFlagsBits } from 'discord.js';
import * as m from '../../lib/paraglide/messages.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import {
  KEYPAD_COLUMNS,
  buildKeypad,
  generateKeypadCode,
  keypadCustomId,
} from './captchaKeypad.js';
import { createCanvas, loadImage, type Image } from '@napi-rs/canvas';
import { fetchExternal } from '../../utils/http.js';
import crypto from 'node:crypto';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { COLORS } from '../../utils/embeds.js';
import type { CaptchaSession, RaidProtectionConfig } from '@prisma/client';
import {
  checkVoiceReadiness,
  generateVoiceCode,
  normalizeVoiceLocale,
} from './voiceCaptchaService.js';
import { resolveEventLogChannel } from '../../utils/logDispatch.js';
import { encodeCanvas } from '../../utils/canvasEncode.js';
function captchaLocale(guild: Guild): Promise<BotLocale> {
  return resolveGuildLocale(guild.id, guild.preferredLocale);
}

// Lettres sans ambiguïté (pas de I/O/0/1…)
const CAPTCHA_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
const CAPTCHA_LENGTH = 6;

function generateCode(): string {
  let code = '';
  for (let i = 0; i < CAPTCHA_LENGTH; i++) {
    code += CAPTCHA_ALPHABET[crypto.randomInt(CAPTCHA_ALPHABET.length)];
  }
  return code;
}

/** Génère l'image du captcha : lettres déformées + bruit (lignes, points). */
/** Habillage du captcha aux couleurs du serveur : son icône et sa teinte dominante. */
export type CaptchaBrand = { icon: Image; accent: [number, number, number] };

const BRAND_BAND = 120;

export async function renderCaptchaImage(code: string, brand: CaptchaBrand | null = null): Promise<Buffer> {
  const codeWidth = 360;
  const width = codeWidth + (brand ? BRAND_BAND : 0);
  const height = 140;
  const canvas = createCanvas(width, height);
  const ctx = canvas.getContext('2d');

  // Fond
  ctx.fillStyle = '#2b2d31';
  ctx.fillRect(0, 0, width, height);

  if (brand) {
    // Bandeau à gauche : la teinte du serveur en dégradé, l'icône en médaillon.
    const [r, g, b] = brand.accent;
    const gradient = ctx.createLinearGradient(0, 0, BRAND_BAND, 0);
    gradient.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.55)`);
    gradient.addColorStop(1, 'rgba(43, 45, 49, 1)');
    ctx.fillStyle = gradient;
    ctx.fillRect(0, 0, BRAND_BAND, height);
    const size = 76;
    const cx = BRAND_BAND / 2;
    const cy = height / 2;
    ctx.save();
    ctx.beginPath();
    ctx.arc(cx, cy, size / 2, 0, Math.PI * 2);
    ctx.clip();
    ctx.drawImage(brand.icon, cx - size / 2, cy - size / 2, size, size);
    ctx.restore();
    ctx.strokeStyle = `rgba(${r}, ${g}, ${b}, 0.9)`;
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.arc(cx, cy, size / 2 + 2, 0, Math.PI * 2);
    ctx.stroke();
    ctx.translate(BRAND_BAND, 0);
  }

  // Lignes de bruit
  for (let i = 0; i < 8; i++) {
    ctx.strokeStyle = `rgba(${crypto.randomInt(100, 255)}, ${crypto.randomInt(100, 255)}, ${crypto.randomInt(100, 255)}, 0.35)`;
    ctx.lineWidth = 1 + crypto.randomInt(2);
    ctx.beginPath();
    ctx.moveTo(crypto.randomInt(width), crypto.randomInt(height));
    ctx.bezierCurveTo(
      crypto.randomInt(width), crypto.randomInt(height),
      crypto.randomInt(width), crypto.randomInt(height),
      crypto.randomInt(width), crypto.randomInt(height)
    );
    ctx.stroke();
  }

  // Lettres déformées
  const step = codeWidth / (code.length + 1);
  for (let i = 0; i < code.length; i++) {
    const fontSize = 52 + crypto.randomInt(16);
    ctx.font = `bold ${fontSize}px sans-serif`;
    ctx.fillStyle = `rgb(${crypto.randomInt(180, 255)}, ${crypto.randomInt(180, 255)}, ${crypto.randomInt(180, 255)})`;
    ctx.save();
    const x = step * (i + 0.7) + crypto.randomInt(-8, 9);
    const y = height / 2 + crypto.randomInt(-12, 13);
    ctx.translate(x, y);
    ctx.rotate(((crypto.randomInt(-25, 26)) * Math.PI) / 180);
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(code[i], 0, 0);
    ctx.restore();
  }

  // Points de bruit
  for (let i = 0; i < 120; i++) {
    ctx.fillStyle = `rgba(${crypto.randomInt(255)}, ${crypto.randomInt(255)}, ${crypto.randomInt(255)}, 0.4)`;
    ctx.fillRect(crypto.randomInt(codeWidth), crypto.randomInt(height), 2, 2);
  }

  return encodeCanvas(canvas, 'png');
}

const brandCache = new Map<string, CaptchaBrand | null>();

/** Teinte dominante d'une image : moyenne des pixels opaques et assez saturés. */
function dominantColor(icon: Image): [number, number, number] {
  const canvas = createCanvas(32, 32);
  const ctx = canvas.getContext('2d');
  ctx.drawImage(icon, 0, 0, 32, 32);
  const { data } = ctx.getImageData(0, 0, 32, 32);
  let r = 0, g = 0, b = 0, n = 0;
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 200) continue;
    const max = Math.max(data[i], data[i + 1], data[i + 2]);
    const min = Math.min(data[i], data[i + 1], data[i + 2]);
    if (max - min < 30) continue; // gris : ne dit rien de la couleur du serveur
    r += data[i]; g += data[i + 1]; b += data[i + 2]; n++;
  }
  return n === 0 ? [88, 101, 242] : [Math.round(r / n), Math.round(g / n), Math.round(b / n)];
}

/** Icône du serveur et sa teinte, mises en cache par version de l'icône. */
async function loadCaptchaBrand(member: GuildMember): Promise<CaptchaBrand | null> {
  const url = member.guild.iconURL({ extension: 'png', size: 128, forceStatic: true });
  if (!url) return null;
  const key = `${member.guild.id}:${member.guild.icon}`;
  if (brandCache.has(key)) return brandCache.get(key) ?? null;
  let brand: CaptchaBrand | null = null;
  try {
    const res = await fetchExternal(url, {}, 4_000);
    if (res.ok) {
      const icon = await loadImage(Buffer.from(await res.arrayBuffer()));
      brand = { icon, accent: dominantColor(icon) };
    }
  } catch {
    brand = null;
  }
  if (brandCache.size > 500) brandCache.clear();
  brandCache.set(key, brand);
  return brand;
}

// ── Cycle de vie d'une session ────────────────────────────────────────────────

/**
 * Détermine si ce membre peut réellement passer par le vocal. Tout empêchement
 * (mode désactivé, salon mal configuré, pack audio absent) doit
 * dégrader vers l'image plutôt que bloquer une arrivée légitime.
 */
async function shouldUseVoice(member: GuildMember, config: RaidProtectionConfig): Promise<boolean> {
  if (config.captchaMode !== 'VOICE') return false;

  const readiness = await checkVoiceReadiness(member.guild, config);
  if (!readiness.ok) {
    await reportVoiceMisconfiguration(member.guild.id, member.client, config, readiness.reason);
    return false;
  }

  return true;
}

// Dernier motif signalé par serveur : une mauvaise configuration est invisible
// côté membre, l'administrateur doit donc l'apprendre. Mais une vague d'arrivées
// ne doit pas inonder les logs du même message.
const reportedIssues = new Map<string, string>();

async function reportMisconfiguration(
  guildId: string,
  client: Client,
  config: RaidProtectionConfig,
  message: string
): Promise<void> {
  if (reportedIssues.get(guildId) === message) return;
  reportedIssues.set(guildId, message);

  logger.warn('Captcha', `${guildId} : ${message}`);
  await logCaptcha(client, guildId, config, `⚠️ ${message}`);
}

async function reportVoiceMisconfiguration(
  guildId: string,
  client: Client,
  config: RaidProtectionConfig,
  reason: string
): Promise<void> {
  const locale = await resolveGuildLocale(guildId, client.guilds.cache.get(guildId)?.preferredLocale);
  await reportMisconfiguration(
    guildId,
    client,
    config,
    m.x7_captcha_voice_unusable({ reason }, { locale })
  );
}

/** Durée de rétention d'un captcha gelé : l'alerte peut durer. */
const FROZEN_SESSION_MS = 30 * 24 * 60 * 60 * 1000;

/**
 * À l'arrivée d'un membre : applique le rôle non-vérifié, crée la session et
 * envoie le défi (image ou vocal) dans le salon de vérification.
 */
export async function startCaptchaChallenge(
  member: GuildMember,
  config: RaidProtectionConfig,
  opts: { frozen?: boolean; reverify?: { roleIds: string[]; reason: string } } = {},
): Promise<void> {
  if (member.user.bot) return;

  // Sans salon ni rôle, le captcha ne peut rien faire. Rester muet ici laisse
  // l'administrateur avec une case cochée qui ne produit jamais rien.
  const locale = await captchaLocale(member.guild);
  const o = { locale };
  const unverifiedRoleId = config.captchaUnverifiedRoleId;
  const missing = [
    !config.captchaChannelId && m.x7_captcha_missing_channel({}, o),
    !unverifiedRoleId && m.x7_captcha_missing_role({}, o),
  ].filter(Boolean) as string[];
  if (missing.length || !unverifiedRoleId) {
    await reportMisconfiguration(
      member.guild.id,
      member.client,
      config,
      m.x7_captcha_unusable_missing({ missing: missing.join(m.x7_captcha_and({}, o)) }, o)
    );
    return;
  }

  const me = member.guild.members.me;
  if (!me?.permissions.has(PermissionFlagsBits.ManageRoles)) {
    await reportMisconfiguration(
      member.guild.id,
      member.client,
      config,
      m.x7_captcha_unusable_permission({}, o)
    );
    return;
  }

  await member.roles.add(unverifiedRoleId, m.x7_captcha_role_reason_required({}, o)).catch((err) => {
    logger.error('Captcha', `Impossible d'ajouter le rôle non-vérifié à ${member.id}`, err);
  });

  // Rôles encore retenus par une session en cours de ce passage : ils suivent la
  // nouvelle, sinon un second envoi au captcha les perdrait.
  const pending = await prisma.captchaSession.findFirst({
    where: {
      guildId: member.guild.id,
      userId: member.id,
      status: { in: ['PENDING', 'FROZEN'] },
      reverify: true,
      createdAt: { gte: member.joinedAt ?? new Date(0) },
    },
    orderBy: { createdAt: 'desc' },
  });
  const held = [...new Set([...(pending?.heldRoleIds ?? []), ...(opts.reverify?.roleIds ?? [])])];
  const reverify = opts.reverify || pending ? { reverify: true, heldRoleIds: held } : {};

  // Expire les sessions précédentes du membre
  await prisma.captchaSession.updateMany({
    where: { guildId: member.guild.id, userId: member.id, status: { in: ['PENDING', 'FROZEN'] } },
    data: { status: 'EXPIRED' },
  });

  // Captcha gelé (Shield 2 et 1) : le membre attend derrière la porte, sans
  // défi ni chrono. releaseFrozenCaptchas le lui enverra à la fin de l'alerte.
  if (opts.frozen) {
    await prisma.captchaSession.create({
      data: {
        guildId: member.guild.id,
        userId: member.id,
        code: generateCode(),
        status: 'FROZEN',
        mode: 'IMAGE',
        expiresAt: new Date(Date.now() + FROZEN_SESSION_MS),
        ...reverify,
      },
    });
    return;
  }

  const useVoice = await shouldUseVoice(member, config);
  const keypadCode = !useVoice && config.captchaMode === 'KEYPAD' ? generateKeypadCode() : null;
  const session = await prisma.captchaSession.create({
    data: {
      guildId: member.guild.id,
      userId: member.id,
      // L'alphabet vocal dépend de la langue : chaque pack n'énonce que les
      // symboles pour lesquels il a un clip.
      code: useVoice ? generateVoiceCode(normalizeVoiceLocale(config.captchaVoiceLocale)) : keypadCode ?? generateCode(),
      mode: useVoice ? 'VOICE' : keypadCode ? 'KEYPAD' : 'IMAGE',
      keypad: keypadCode ? buildKeypad(keypadCode) : null,
      // En vocal le chrono ne démarre qu'au tour du membre (voir announceTurn).
      awaitingTurn: useVoice,
      expiresAt: new Date(Date.now() + config.captchaTimeoutMinutes * 60 * 1000),
      ...reverify,
    },
  });

  // Après la création de la session : la liste est écrite avant d'être retirée.
  if (opts.reverify?.roleIds.length) {
    await member.roles.remove(opts.reverify.roleIds, opts.reverify.reason);
  }

  await sendChallenge(member, config, session);
}

/** Publie le défi de la session dans le salon de vérification, selon son mode. */
async function sendChallenge(member: GuildMember, config: RaidProtectionConfig, session: CaptchaSession): Promise<void> {
  if (session.mode === 'VOICE') await sendVoiceChallenge(member, config, session);
  else if (session.mode === 'KEYPAD') await sendKeypadChallenge(member, config, session);
  else await sendImageChallenge(member, config, session);
}

// ── Captcha à pavé ────────────────────────────────────────────────────────────

function keypadView(member: GuildMember, config: RaidProtectionConfig, session: CaptchaSession, locale: BotLocale, notice?: string) {
  const left = session.code.length - session.input.length;
  const progress = `${'●'.repeat(session.input.length)}${'○'.repeat(Math.max(0, left))}`;
  const embed = new EmbedBuilder()
    .setColor(COLORS.primary)
    .setTitle(m.captcha_kp_title({}, { locale }))
    .setDescription(
      m.captcha_kp_desc({
        member: `${member}`,
        length: session.code.length,
        minutes: config.captchaTimeoutMinutes,
        attempts: config.captchaMaxAttempts,
      }, { locale })
      + `\n\n**${m.captcha_kp_progress({ progress }, { locale })}**`
      + (notice ? `\n\n${notice}` : ''),
    )
    .setImage('attachment://captcha.png')
    .setFooter({ text: m.captcha_kp_footer({}, { locale }) });

  const layout = session.keypad ?? '';
  const rows: ActionRowBuilder<ButtonBuilder>[] = [];
  for (let start = 0; start < layout.length; start += KEYPAD_COLUMNS) {
    rows.push(new ActionRowBuilder<ButtonBuilder>().addComponents(
      [...layout.slice(start, start + KEYPAD_COLUMNS)].map((symbol, offset) =>
        new ButtonBuilder()
          .setCustomId(keypadCustomId(session.id, start + offset))
          .setLabel(symbol)
          .setStyle(ButtonStyle.Secondary)),
    ));
  }
  rows.push(new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId(keypadCustomId(session.id, 'erase'))
      .setLabel(m.captcha_kp_erase({}, { locale }))
      .setEmoji('⌫')
      .setStyle(ButtonStyle.Danger)
      .setDisabled(session.input.length === 0),
  ));
  return { embeds: [embed], components: rows };
}

async function sendKeypadChallenge(member: GuildMember, config: RaidProtectionConfig, session: CaptchaSession): Promise<void> {
  if (!config.captchaChannelId) return;
  const channel = await member.guild.channels.fetch(config.captchaChannelId).catch(() => null);
  if (!channel?.isTextBased()) return;

  const locale = await resolveGuildLocale(member.guild.id, member.guild.preferredLocale);
  const brand = config.captchaUseServerIcon ? await loadCaptchaBrand(member) : null;
  const attachment = new AttachmentBuilder(await renderCaptchaImage(session.code, brand), { name: 'captcha.png' });
  const sent = await (channel as TextChannel)
    .send({ content: `${member}`, ...keypadView(member, config, session, locale), files: [attachment] })
    .catch(() => null);
  if (sent) {
    await prisma.captchaSession.update({ where: { id: session.id }, data: { messageId: sent.id } });
  }
}

async function sendImageChallenge(member: GuildMember, config: RaidProtectionConfig, session: CaptchaSession): Promise<void> {
  if (!config.captchaChannelId) return;
  const channel = await member.guild.channels.fetch(config.captchaChannelId).catch(() => null);
  if (!channel?.isTextBased()) return;

  const brand = config.captchaUseServerIcon ? await loadCaptchaBrand(member) : null;
  const attachment = new AttachmentBuilder(await renderCaptchaImage(session.code, brand), { name: 'captcha.png' });
  const o = { locale: await captchaLocale(member.guild) };
  const embed = new EmbedBuilder()
    .setColor(COLORS.primary)
    .setTitle(m.x7_captcha_image_title({}, o))
    .setDescription(
      m.x7_captcha_image_description({ member: String(member), length: session.code.length, minutes: config.captchaTimeoutMinutes, attempts: config.captchaMaxAttempts }, o)
    )
    .setImage('attachment://captcha.png')
    .setFooter({ text: m.x7_captcha_image_footer({}, o) });

  const sent = await (channel as TextChannel).send({ content: `${member}`, embeds: [embed], files: [attachment] }).catch(() => null);
  if (sent) {
    await prisma.captchaSession.update({ where: { id: session.id }, data: { messageId: sent.id } });
  }
}

async function sendVoiceChallenge(member: GuildMember, config: RaidProtectionConfig, session: CaptchaSession): Promise<void> {
  if (!config.captchaChannelId || !config.captchaVoiceChannelId) return;
  const channel = await member.guild.channels.fetch(config.captchaChannelId).catch(() => null);
  if (!channel?.isTextBased()) return;

  const o = { locale: await captchaLocale(member.guild) };
  const embed = new EmbedBuilder()
    .setColor(COLORS.primary)
    .setTitle(m.x7_captcha_voice_title({}, o))
    .setDescription(
      m.x7_captcha_voice_description({ member: String(member), channel: config.captchaVoiceChannelId, length: session.code.length, minutes: config.captchaTimeoutMinutes, waitLine: '' }, o)
    )
    .setFooter({ text: m.x7_captcha_voice_footer({}, o) });

  const buttons = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder().setCustomId('vcaptcha:start').setLabel(m.x7_captcha_button_ready({}, o)).setEmoji('🎧').setStyle(ButtonStyle.Primary),
    new ButtonBuilder().setCustomId('vcaptcha:repeat').setLabel(m.x7_captcha_button_repeat({}, o)).setEmoji('🔁').setStyle(ButtonStyle.Secondary),
    new ButtonBuilder().setCustomId('vcaptcha:fallback').setLabel(m.x7_captcha_button_fallback({}, o)).setStyle(ButtonStyle.Secondary)
  );

  const sent = await (channel as TextChannel).send({ content: `${member}`, embeds: [embed], components: [buttons] }).catch(() => null);
  if (sent) {
    await prisma.captchaSession.update({ where: { id: session.id }, data: { messageId: sent.id } });
  }
}

/**
 * Repli sur le salon de logs du serveur quand le captcha n'a pas le sien.
 *
 * Les avertissements de mauvaise configuration passent par ici, et ce sont
 * justement ceux d'un captcha mal branché : sans repli, un captcha sans salon de
 * journal signalait dans le vide qu'il ne fonctionnait pas.
 */
async function logCaptcha(client: Client, guildId: string, config: RaidProtectionConfig, content: string): Promise<void> {
  const guild = client.guilds.cache.get(guildId);
  if (!guild) return;
  const channel = await resolveEventLogChannel(guild, 'security_captcha', 'Captcha', {
    moduleChannelId: config.captchaLogChannelId,
  });
  await channel?.send(content).catch(() => null);
}
