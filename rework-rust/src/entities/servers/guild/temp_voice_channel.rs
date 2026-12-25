use runique::prelude::*;

model! {
    TempVoiceChannel,
    table: "temp_voice_channels",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        creator_id: text [required],
        // Optional role restriction
        role_id: text [nullable],
        // Qui a le droit d'ecrire : everyone | inVoice | ownerOnly | nobody.
        // Trois de ces modes se relisent dans les surcharges Discord au demarrage ;
        // `inVoice` non — il ne se distingue d'aucun autre sans cette colonne, et
        // sa perte laissait derriere elle des surcharges de presence que plus rien
        // ne retirait. `null` = salon d'avant cette colonne, mode deduit.
        write_mode: text [nullable],

        // Instants des renommages recents, en millisecondes : `[1727..., 1727...]`.
        //
        // Discord plafonne le renommage a deux par tranche de dix minutes et par
        // salon, et n'annonce jamais le refus — la requete attend. Sans cette
        // colonne, un redemarrage remettait le compteur a zero et le bouton
        // annoncait « 2/2 » alors que Discord, lui, comptait toujours.
        rename_history: json_binary [nullable],

        // Demandes d'acces en attente et silences apres refus, pour ce salon.
        //
        // Forme : `{ "demandes": [{ userId, demandeeA, expireA }],
        //            "silences": [{ userId, libereA }] }`.
        // Sans elle, un redemarrage effacait le silence de dix minutes : quelqu'un
        // qui venait d'etre refuse pouvait redemander aussitot.
        access_requests: json_binary [nullable],

        // Le generateur qui a cree ce salon : `Guild.tempVoiceChannelId` pour le
        // principal, le `channelId` de l'entree correspondante de
        // `Guild.tempVoiceGenerators` pour un additionnel.
        //
        // NULLABLE ET SANS REMPLISSAGE RETROACTIF, deliberement : un salon cree
        // avant cette colonne ne garde aucune trace de son generateur, et personne
        // ne peut la deviner apres coup — deux generateurs peuvent viser la meme
        // categorie et le meme gabarit de nom. `null` vaut donc « salon d'avant » :
        // il herite de la presentation du serveur, ce qui est exactement ce qu'il
        // affichait deja. Meme motif que `writeMode` et `renameHistory` ci-dessus.
        //
        // Ce n'est PAS une relation : le generateur est un salon Discord que rien ne
        // garantit vivant, et sa suppression ne doit pas emporter en cascade les
        // salons qu'il a crees. Un generateur disparu se lit comme un generateur
        // absent — la presentation du serveur s'applique, sans erreur.
        generator_channel_id: text [nullable],

        // Exceptions d'ecriture posees depuis la fiche d'un membre :
        // `{ "<userId>": true | false }` (peut / ne peut pas ecrire, quel que soit le
        // mode). Une surcharge « peut ecrire » a la forme exacte d'une presence : sans
        // cette colonne, le demarrage la prenait pour une presence et l'effacait.
        // `null` = aucune exception.
        write_exceptions: json_binary [nullable],

        // Visibilité du salon : 'tous' | 'acces' | 'prive'. `null` = défaut du serveur.
        visibility: text [nullable],

        created_at: timestamp [auto_now],

        // Le dashboard et le balayage de demarrage lisent les salons d'un serveur a
        // la fois ; sans index, chacune de ces lectures parcourt toute la table.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "temp_voice_channels_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "temp_voice_channels_guildId_idx",
        ],
    },
}
