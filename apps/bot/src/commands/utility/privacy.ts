/**
 * `/privacy` - ce que Kotbo sait de toi, et comment le faire cesser.
 *
 * La reponse est ephemere : demander ou en sont ses donnees ne doit pas
 * s'afficher devant le serveur.
 *
 * Rien ne s'efface d'ici. Sans verification d'identite, un compte emprunte cinq
 * minutes suffirait a effacer les donnees de son proprietaire - sanctions et
 * appels de bannissement compris, qui appartiennent aussi aux serveurs qui les
 * ont prononces. La commande dit donc ou ecrire, ce qui part et ce qui reste,
 * et renvoie a `/opt-out presence` pour ce qu'un membre peut couper seul.
 */

import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, InteractionContextType } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('privacy');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  // Ecrit noir sur blanc plutot que laisse au defaut de l'API : la commande
  // doit rester joignable en message prive, la ou se trouve le membre qui ne
  // veut plus rien avoir a faire avec un serveur - ou qui l'a deja quitte.
  .setContexts(
    InteractionContextType.Guild,
    InteractionContextType.BotDM,
    InteractionContextType.PrivateChannel,
  );

export const privacyCommand = { data } satisfies SlashCommandDefinition;
