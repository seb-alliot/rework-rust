use runique::prelude::*;

model! {
    ClanMemberContribution,
    table: "clan_member_contributions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        clan_id: Pk [required],
        user_id: text [required],
        // Points accumulés dans ce clan pour cette saison
        xp: int [default: 0],
        // Numéro de la saison
        season: int [default: 1],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // Rang d'un participant = nombre de contributions du même clan ayant plus de
        // points. Sans cet index, la recherche publique lit la saison entière.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "clan_member_contributions_guildId_fkey",
        belongs_to: Clan via clan_id [cascade, cascade] as "clan_member_contributions_clanId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, clan_id, user_id, season) as "clan_member_contributions_guildId_clanId_userId_season_key",
        ],
        indexes: [
            (guild_id, clan_id, season, xp) as "clan_member_contributions_guildId_clanId_season_xp_idx",
        ],
    },
}
