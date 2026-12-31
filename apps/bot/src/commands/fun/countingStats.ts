import type { SlashCommandDefinition } from '../../commands.js';
import { InteractionContextType, SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata, localized, localizedChoice } from '../../utils/i18n.js';

const meta = getCommandMetadata('b2_counting_stats');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setContexts(InteractionContextType.Guild)
  .addStringOption((option) => localized(option, 'b2_counting_stats_game').addChoices(
    localizedChoice('fun_game_counting', 'counting'),
    localizedChoice('fun_game_word_chain', 'word_chain'),
    localizedChoice('fun_game_guess_number', 'guess_number'),
    localizedChoice('fun_game_emoji_riddle', 'emoji_riddle'),
    localizedChoice('fun_game_never_say', 'never_say'),
  ));

export const countingStatsCommand = { data } satisfies SlashCommandDefinition;
