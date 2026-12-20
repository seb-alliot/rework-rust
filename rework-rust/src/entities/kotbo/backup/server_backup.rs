use runique::prelude::*;

model! {
    ServerBackup,
    table: "server_backups",
    pk: id => Pk,
    {
        guild_id: text [required],
        // Nom personnalisé ou auto-généré
        name: text [required],
        // Description optionnelle
        description: text [nullable],

        // Données du backup (JSON)
        // Contient: roles, channels, permissions, emojis, stickers, members, etc.
        data: json [required],

        // Options de backup
        include_messages: bool [default: false],
        include_members: bool [default: true],
        include_roles: bool [default: true],
        include_channels: bool [default: true],
        include_emojis: bool [default: true],
        include_stickers: bool [default: true],

        // Métadonnées
        created_by_user_id: text [required],
        created_by_username: text [required],
        created_by_tag: text [nullable],
        // Nom du serveur au moment du backup
        server_name: text [required],
        // URL de l'icône du serveur
        server_icon: text [nullable],

        // Taille du backup en octets
        size_bytes: int [default: 0],

        // Statistiques
        roles_count: int [default: 0],
        channels_count: int [default: 0],
        members_count: int [default: 0],
        messages_count: int [default: 0],
        emojis_count: int [default: 0],
        stickers_count: int [default: 0],

        // Si c'est un preset importable
        is_preset: bool [default: false],
        // Tags pour les presets (ex: "gaming", "community")
        preset_tags: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, is_preset),
        ],
    },
}
