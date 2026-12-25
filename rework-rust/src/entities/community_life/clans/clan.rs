use runique::prelude::*;

model! {
    Clan,
    table: "clans",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        description: text [nullable],
        // ID du rôle Discord unique associé
        role_id: text [required, unique],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        general_channel_id: text [nullable],
        leader_role_id: text [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "clans_guildId_fkey",
        has_many: ClanWeeklyDigest via clan_id as weekly_digests,
        has_many: ClanMemberContribution via clan_id as contributions,
        has_many: ClanContributionEvent via clan_id as contribution_events,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "clans_guildId_name_key",
        ],
    },
}
