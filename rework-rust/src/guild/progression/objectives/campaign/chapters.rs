//! The story of the campaign (`rpgCampaign.ts`).
use super::terms::{Chapter, Goal, Reward, Step};
use crate::quests::Objective;

pub fn find(id: &str) -> Option<&'static Chapter> {
    CHAPTERS.iter().find(|chapter| chapter.id == id)
}

/// The chapter after this one, `None` for the last.
pub fn next(chapter: &Chapter) -> Option<&'static Chapter> {
    let mut chapters = CHAPTERS.iter().skip_while(|one| one.id != chapter.id);
    chapters.nth(1)
}

pub static CHAPTERS: [Chapter; 5] = [
    Chapter {
        id: "ch1_reveil",
        title: "Le réveil des plaines",
        emoji: "🌄",
        intro: "Les troupeaux ne reviennent plus des pâtures hautes. Le bailli du village vous tend une épée émoussée et un conseil : « Commencez petit. »",
        level_hint: 1,
        steps: &[
            Step {
                id: "ch1_s1",
                title: "Faire ses armes",
                narration: "Trois créatures, pas plus. Le temps de comprendre de quel côté se tient une lame.",
                goal: Goal::Count(Objective::MonsterKills),
                target: 3,
                reward: Reward::of(80, 40),
            },
            Step {
                id: "ch1_s2",
                title: "De quoi tenir",
                narration: "Le bailli hausse les épaules : « On ne part pas au nord le ventre vide et les mains nues. »",
                goal: Goal::Count(Objective::ShopPurchases),
                target: 2,
                reward: Reward::of(60, 30),
            },
            Step {
                id: "ch1_s3",
                title: "Nettoyer les pâtures",
                narration: "Dix bêtes abattues, et les troupeaux redescendent enfin. Le village respire.",
                goal: Goal::Count(Objective::MonsterKills),
                target: 10,
                reward: Reward::with_item(150, 90, "Potion de Vie"),
            },
        ],
        reward: Reward::with_item(300, 150, "Veste de cuir"),
    },
    Chapter {
        id: "ch2_foret",
        title: "Ce qui dort sous la forêt",
        emoji: "🌲",
        intro: "Les bêtes venaient d'ailleurs. Les traces remontent vers la vieille forêt, celle que les cartes du bailli laissent vierge.",
        level_hint: 5,
        steps: &[
            Step {
                id: "ch2_s1",
                title: "Choisir sa voie",
                narration: "Avant d'y entrer, il faut savoir qui l'on est. Guerrier, rôdeur, mage : la forêt ne pardonne pas l'hésitation.",
                goal: Goal::Level,
                target: 5,
                reward: Reward::of(200, 100),
            },
            Step {
                id: "ch2_s2",
                title: "Récolter ce qui traîne",
                narration: "Les dépouilles de la forêt valent mieux que leur odeur. Un artisan saura quoi en tirer.",
                goal: Goal::Count(Objective::ItemsLooted),
                target: 8,
                reward: Reward::of(180, 120),
            },
            Step {
                id: "ch2_s3",
                title: "Le premier ouvrage",
                narration: "Vous posez sur l'établi de quoi faire une arme. Le forgeron vous laisse frapper vous-même.",
                goal: Goal::Count(Objective::ItemsCrafted),
                target: 1,
                reward: Reward::of(220, 140),
            },
            Step {
                id: "ch2_s4",
                title: "Aller au bout du sentier",
                narration: "Vingt-cinq créatures plus loin, le sentier s'ouvre sur une clairière brûlée. Quelque chose est passé par là.",
                goal: Goal::Count(Objective::MonsterKills),
                target: 25,
                reward: Reward::with_item(300, 200, "Potion de Vie Majeure"),
            },
        ],
        reward: Reward::with_item(700, 400, "Anneau de fer"),
    },
    Chapter {
        id: "ch3_clairiere",
        title: "La chose de la clairière",
        emoji: "🔥",
        intro: "La clairière n'a pas brûlé par accident. Ce qui l'a fait est encore dans les parages, et il faudra plus qu'une lame bien aiguisée.",
        level_hint: 10,
        steps: &[
            Step {
                id: "ch3_s1",
                title: "Une arme digne de ce nom",
                narration: "Le forgeron regarde votre équipement, soupire, et vous montre l'enclume.",
                goal: Goal::Count(Objective::UpgradesSucceeded),
                target: 2,
                reward: Reward::of(350, 200),
            },
            Step {
                id: "ch3_s2",
                title: "Affronter ce qui la garde",
                narration: "On n'arrive pas à la chose sans passer par ce qu'elle a laissé derrière elle.",
                goal: Goal::Count(Objective::BossKills),
                target: 1,
                reward: Reward::of(600, 400),
            },
            Step {
                id: "ch3_s3",
                title: "Tenir la clairière",
                narration: "Cinquante bêtes repoussées, et la clairière tient. Pour l'instant.",
                goal: Goal::Count(Objective::MonsterKills),
                target: 50,
                reward: Reward::of(500, 350),
            },
        ],
        reward: Reward::with_item(1_500, 800, "Harnois d'acier"),
    },
    Chapter {
        id: "ch4_compagnie",
        title: "On ne tient pas seul",
        emoji: "🛡️",
        intro: "Ce qui vient du nord ne se combat pas à un. Le bailli vous envoie lever une compagnie, et vous laisse entendre que d'autres l'ont déjà fait.",
        level_hint: 15,
        steps: &[
            Step {
                id: "ch4_s1",
                title: "Faire ses preuves",
                narration: "Personne ne suit un inconnu. Trois seigneurs de guerre abattus, et on vous écoutera.",
                goal: Goal::Count(Objective::BossKills),
                target: 3,
                reward: Reward::of(800, 500),
            },
            Step {
                id: "ch4_s2",
                title: "Financer la campagne",
                narration: "Une compagnie coûte. Armes, vivres, solde : rien de tout cela ne se trouve gratuitement.",
                goal: Goal::Count(Objective::CoinsSpent),
                target: 5_000,
                reward: Reward::of(900, 500),
            },
            Step {
                id: "ch4_s3",
                title: "Un équipement de campagne",
                narration: "Cinq pièces forgées et reforgées. On ne monte pas au nord avec du matériel de village.",
                goal: Goal::Count(Objective::UpgradesSucceeded),
                target: 5,
                reward: Reward::with_item(1_000, 600, "Grande Potion d'Énergie"),
            },
        ],
        reward: Reward::with_item(2_500, 1_200, "Cape d'ombre"),
    },
    Chapter {
        id: "ch5_nord",
        title: "Ce qui vient du nord",
        emoji: "❄️",
        intro: "La route du nord est ouverte. Au bout, ce qui a vidé les pâtures, brûlé la clairière et poussé toute une contrée vers le sud. Il est temps de savoir ce que c'est.",
        level_hint: 22,
        steps: &[
            Step {
                id: "ch5_s1",
                title: "Atteindre le seuil",
                narration: "Le froid mord. Seul un personnage aguerri passera le col.",
                goal: Goal::Level,
                target: 25,
                reward: Reward::of(1_500, 900),
            },
            Step {
                id: "ch5_s2",
                title: "Briser les avant-gardes",
                narration: "Cinq de ses lieutenants tiennent le col. Aucun ne cédera de lui-même.",
                goal: Goal::Count(Objective::BossKills),
                target: 5,
                reward: Reward::of(2_000, 1_200),
            },
            Step {
                id: "ch5_s3",
                title: "La longue marche",
                narration: "Cent créatures depuis les pâtures. Le bailli, lui, ne comptait plus depuis longtemps.",
                goal: Goal::Count(Objective::MonsterKills),
                target: 100,
                reward: Reward::with_item(2_500, 1_500, "Élixir Divin"),
            },
        ],
        reward: Reward::with_item(6_000, 3_000, "Sceau du Dragon"),
    },
];
