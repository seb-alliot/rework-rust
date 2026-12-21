use runique::prelude::*;

model! {
    StarboardConfig,
    table: "starboard_configs",
    columns: camelCase,
    // Une seule configuration par serveur.
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],

        // Salon où les highlights sont publiés. Sans lui, le module reste inerte.
        channel_id: text [nullable],

        // ── Barème de vote ─────────────────────────────────────────────────────────
        // Emojis comptés en positif. Unicode brut ("👍") ou id d'emoji custom.
        upvote_emojis: array(text) [nullable, default: ["👍"]],
        // Emojis retranchés du score. Vide = pas de vote négatif.
        downvote_emojis: array(text) [nullable, default: ["👎"]],
        // Score (positifs - négatifs) à atteindre pour être mis en avant.
        threshold: int [default: 5],
        // Compter aussi les réactions posées sur l'embed republié.
        count_embed_reactions: bool [default: true],

        // ── Réactions posées d'office par le bot ───────────────────────────────────
        // Amorce l'embed republié avec les emojis de vote.
        auto_react_embed: bool [default: true],
        // Amorce les nouveaux messages de ces salons avec les emojis de vote.
        // C'est ce qui transforme un salon en boîte à suggestions.
        auto_react_channels: array(text) [nullable, default: []],

        // ── Portée ─────────────────────────────────────────────────────────────────
        // Salons surveillés. Vide = tout le serveur (hors salons ignorés).
        watched_channels: array(text) [nullable, default: []],
        // Salons exclus, toujours prioritaires sur `watchedChannels`.
        ignored_channels: array(text) [nullable, default: []],
        // Prendre en compte les messages postés par des bots.
        allow_bots: bool [default: false],
        // Ne pas compter la réaction de l'auteur sur son propre message (ni sur son
        // highlight) : on ne vote pas pour soi.
        ignore_author_votes: bool [default: true],

        // ── Rendu & cycle de vie ───────────────────────────────────────────────────
        embed_color: text [default: "#F5C518"],
        // Retirer le highlight si le score repasse sous le seuil (vote négatif,
        // réactions retirées). Sinon le highlight reste publié une fois atteint.
        remove_below_threshold: bool [default: true],

        // ── Garde-fous ─────────────────────────────────────────────────────────────
        // Âge maximum d'un message pour entrer à la une, en jours. 0 = aucune limite.
        // Un message déjà à la une continue de suivre ses votes.
        max_message_age_days: int [default: 0],
        // Seuils propres à certains salons : { "<id du salon>": score }. Un fil prend
        // celui de son salon parent.
        channel_thresholds: json_binary [default: "{}"],
        // Membres dont les messages ne passent jamais à la une.
        blocked_user_ids: array(text) [nullable, default: []],

        // ── Récompenses ────────────────────────────────────────────────────────────
        // Gains de l'auteur au premier passage à la une d'un message. 0 = rien.
        reward_xp: int [default: 0],
        reward_coins: int [default: 0],
        // Paliers : [{ "threshold": n, "roleId": "..." }], rôle donné à n messages
        // passés à la une (hors messages retirés par le staff).
        tiers: json_binary [default: "[]"],
        // Prévenir l'auteur en message privé au premier passage à la une.
        notify_author: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "starboard_configs_guildId_fkey",
        has_many: StarboardEntry via guild_id as entries,
    },
}
