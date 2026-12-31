import {
  ContextMenuCommandBuilder,
  ApplicationCommandType,
  SlashCommandBuilder,
  EmbedBuilder,
  type Client,
  type User,
} from 'discord.js';
import type { SlashCommandDefinition, UserContextCommandDefinition } from '../../commands.js';
import { COLORS } from '../../utils/embeds.js';
import { getCommandMetadata, resolveGuildLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_signal');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption((option) =>
    option
      .setName('membre')
      .setDescription(m.b5_signal_opt_member({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_signal_opt_member({}, { locale: 'fr' }) })
      .setRequired(true),
  )
  .addStringOption((option) =>
    option
      .setName('raison')
      .setDescription(m.b5_signal_opt_reason({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_signal_opt_reason({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMaxLength(1000),
  );

const contextData = new ContextMenuCommandBuilder()
  .setName(m.b5_signal_context_name({}, { locale: 'en' }))
  .setNameLocalizations({ fr: m.b5_signal_context_name({}, { locale: 'fr' }) })
  .setType(ApplicationCommandType.User);

export async function sendReportToAdmin(params: {
  client: Client;
  reporter: User;
  target: User;
  reason: string;
  guildName: string;
  guildId: string;
}): Promise<boolean> {
  const ownerId = process.env.DISCORD_CLIENT_OWNER_ID;
  if (!ownerId) {
    console.error('DISCORD_CLIENT_OWNER_ID non configuré.');
    return false;
  }

  try {
    const owner = await params.client.users.fetch(ownerId);
    if (!owner) return false;

    const locale = await resolveGuildLocale(params.guildId === 'N/A' ? null : params.guildId);
    const embed = new EmbedBuilder()
      .setColor(COLORS.warning)
      .setTitle(m.y2_sig_title({}, { locale }))
      .setDescription(m.y2_sig_desc({}, { locale }))
      .addFields(
        { name: m.y2_sig_target({}, { locale }), value: `${params.target} (\`${params.target.id}\` - @${params.target.username})`, inline: false },
        { name: m.y2_sig_reporter({}, { locale }), value: `${params.reporter} (\`${params.reporter.id}\` - @${params.reporter.username})`, inline: false },
        { name: m.y2_sig_server({}, { locale }), value: `${params.guildName} (\`${params.guildId}\`)`, inline: false },
        { name: m.y2_sig_reason({}, { locale }), value: params.reason, inline: false }
      )
      .setTimestamp();

    await owner.send({ embeds: [embed] });
    return true;
  } catch (error) {
    console.error("Erreur lors de l'envoi du signalement à l'admin:", error);
    return false;
  }
}

export const signalCommand = { data, } satisfies SlashCommandDefinition;
export const signalContextCommand = { data: contextData, } satisfies UserContextCommandDefinition;
