use runique::prelude::*;

// Journal des gains de points de clan (flux « derniers scores » temps réel).
// Contrairement à ClanMemberContribution (total agrégé par saison), cette table
// enregistre chaque gain individuel pour pouvoir afficher l'historique récent.
model! {
    ClanContributionEvent,
    table: "clan_contribution_events",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        clan_id: Pk [required],
        // 'system_manual_points' = gain attribué au clan entier (à afficher au nom du clan)
        user_id: text [required],
        // Points gagnés lors de cet événement (peut être négatif si retrait)
        amount: int [required],
        // 'XP' (gagné via progression) | 'ADMIN' (attribué manuellement par un admin) | 'DROP' (drop aléatoire ramassé) | 'RPG' (créature vaincue)
        source: text [required],
        // Part de ce mouvement financée à crédit, quand elle existe.
        //
        // Une mise payée en partie avec des points qu'on n'a pas ne bouge le score
        // que du montant réellement prélevé : le reste ouvre une dette, qui ne
        // change aucun classement tant qu'elle n'est pas remboursée. Sans cette
        // colonne, le remboursement apparaît plus tard dans le flux sans que rien
        // n'explique d'où vient la somme, et loguer l'emprunt comme un mouvement à
        // part la compterait deux fois.
        credit: int [nullable],
        season: int [default: 1],
        created_at: timestamp [auto_now],

        // Historique d'une personne dans la recherche publique : sans cet index, il
        // faut remonter le flux global jusqu'à trouver ses gains.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "clan_contribution_events_guildId_fkey",
        belongs_to: Clan via clan_id [cascade, cascade] as "clan_contribution_events_clanId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "clan_contribution_events_guildId_createdAt_idx",
            (guild_id, user_id, created_at) as "clan_contribution_events_guildId_userId_createdAt_idx",
        ],
    },
}
