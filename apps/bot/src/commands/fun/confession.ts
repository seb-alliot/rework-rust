import type { SlashCommandDefinition } from '../../commands.js';
import { ChannelType, InteractionContextType, SlashCommandBuilder } from 'discord.js';

const data = new SlashCommandBuilder()
  .setName('confession')
  .setNameLocalizations({ fr: 'confession' })
  .setDescription('Anonymous confessions')
  .setDescriptionLocalizations({ fr: 'Confessions anonymes' })
  .setContexts(InteractionContextType.Guild)
  .addSubcommand((sub) =>
    sub
      .setName('send')
      .setNameLocalizations({ fr: 'envoyer' })
      .setDescription('Write a confession (hidden from members; an admin can find the author)')
      .setDescriptionLocalizations({ fr: "Écrire une confession (masquée aux membres, un admin peut retrouver l'auteur)" })
  )
  .addSubcommand((sub) =>
    sub
      .setName('setup')
      .setNameLocalizations({ fr: 'salon' })
      .setDescription('Choose the confession channel (admin)')
      .setDescriptionLocalizations({ fr: 'Choisir le salon des confessions (admin)' })
      .addChannelOption((o) =>
        o
          .setName('channel')
          .setNameLocalizations({ fr: 'salon' })
          .setDescription('Public channel')
          .setDescriptionLocalizations({ fr: 'Salon public' })
          .addChannelTypes(ChannelType.GuildText, ChannelType.GuildAnnouncement)
          .setRequired(true),
      )
      .addChannelOption((o) =>
        o
          .setName('log')
          .setDescription('Private staff channel for the log')
          .setDescriptionLocalizations({ fr: 'Salon privé du staff pour le journal' })
          .addChannelTypes(ChannelType.GuildText)
          .setRequired(false),
      )
      .addIntegerOption((o) =>
        o
          .setName('cooldown')
          .setNameLocalizations({ fr: 'delai' })
          .setDescription('Seconds between two confessions from the same member (0 = none)')
          .setDescriptionLocalizations({ fr: "Secondes entre deux confessions d'un même membre (0 = aucun)" })
          .setMinValue(0)
          .setMaxValue(86_400)
          .setRequired(false),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName('reveal')
      .setNameLocalizations({ fr: 'reveler' })
      .setDescription('Reveal the author of a confession (admin)')
      .setDescriptionLocalizations({ fr: "Révéler l'auteur d'une confession (admin)" })
      .addIntegerOption((o) =>
        o
          .setName('number')
          .setNameLocalizations({ fr: 'numero' })
          .setDescription('Confession number')
          .setDescriptionLocalizations({ fr: 'Numéro de la confession' })
          .setMinValue(1)
          .setRequired(true),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName('delete')
      .setNameLocalizations({ fr: 'supprimer' })
      .setDescription('Remove a published confession (admin)')
      .setDescriptionLocalizations({ fr: 'Retirer une confession publiée (admin)' })
      .addIntegerOption((o) =>
        o
          .setName('number')
          .setNameLocalizations({ fr: 'numero' })
          .setDescription('Confession number')
          .setDescriptionLocalizations({ fr: 'Numéro de la confession' })
          .setMinValue(1)
          .setRequired(true),
      ),
  );

export const confessionCommand = { data, } satisfies SlashCommandDefinition;
