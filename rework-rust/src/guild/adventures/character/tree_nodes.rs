//! The skill tree, as players read it (`rpgSkillTree.ts`): three branches for each class.
//! What the nodes give, and up to which rank, is in `guild_rpg`.
use guild_rpg::characters::skill_tree::most_rank;

pub struct Node {
    pub id: &'static str,
    pub emoji: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub level_required: i32,
    /// The node of the same branch to have at its last rank first.
    pub after: Option<&'static str>,
    /// In skill points, for each rank.
    pub cost: i32,
}

impl Node {
    pub fn most_rank(&self) -> i32 {
        most_rank(self.id)
    }
}

pub struct Branch {
    pub class_id: &'static str,
    pub name: &'static str,
    pub nodes: &'static [Node],
}

pub fn find(node_id: &str) -> Option<(&'static Branch, &'static Node)> {
    BRANCHES.iter().find_map(|branch| {
        let node = branch.nodes.iter().find(|node| node.id == node_id)?;
        Some((branch, node))
    })
}

const fn node(
    id: &'static str,
    (emoji, name): (&'static str, &'static str),
    level_required: i32,
    after: Option<&'static str>,
    cost: i32,
    description: &'static str,
) -> Node {
    Node {
        id,
        emoji,
        name,
        description,
        level_required,
        after,
        cost,
    }
}

/// The branches of a class are in the order of their names, their nodes from the root.
#[rustfmt::skip]
pub static BRANCHES: [Branch; 9] = [
    Branch { class_id: "WARRIOR", name: "Fureur", nodes: &[
        node("war_fury_1", ("✊", "Poigne de fer"), 5, None, 1,
            "Un peu plus de force dans chaque coup."),
        node("war_fury_2", ("🪓", "Fendoir"), 11, Some("war_fury_1"), 2,
            "Vos coups trouvent les défauts de l'armure."),
        node("war_fury_3", ("💢", "Déchaînement"), 17, Some("war_fury_2"), 3,
            "Trois coups enchaînés, sans reprendre votre souffle."),
    ] },
    Branch { class_id: "WARRIOR", name: "Rempart", nodes: &[
        node("war_bulwark_1", ("🛡️", "Garde haute"), 5, None, 1,
            "La posture de base de tout porteur de bouclier."),
        node("war_bulwark_2", ("🧱", "Carrure"), 9, Some("war_bulwark_1"), 1,
            "Encaisser, c'est d'abord avoir de quoi encaisser."),
        node("war_bulwark_3", ("🗿", "Peau de pierre"), 15, Some("war_bulwark_2"), 2,
            "Une part des coups ne vous atteint tout simplement plus."),
        node("war_bulwark_4", ("🌵", "Représailles"), 22, Some("war_bulwark_3"), 3,
            "Frapper un mur finit par coûter cher."),
    ] },
    Branch { class_id: "WARRIOR", name: "Vétéran", nodes: &[
        node("war_veteran_1", ("❤️", "Endurance"), 10, None, 1,
            "Les longues campagnes forgent les constitutions solides."),
        node("war_veteran_2", ("🩹", "Second souffle"), 16, Some("war_veteran_1"), 3,
            "Reprendre pied au milieu du combat."),
        node("war_veteran_3", ("🩸", "Soif de sang"), 21, Some("war_veteran_2"), 2,
            "Chaque blessure infligée vous remet debout."),
    ] },
    Branch { class_id: "RANGER", name: "Ombre", nodes: &[
        node("rng_shadow_1", ("💨", "Pas léger"), 5, None, 1,
            "On ne vous entend pas venir."),
        node("rng_shadow_2", ("🌀", "Esquive fluide"), 11, Some("rng_shadow_1"), 2,
            "Le coup passe à un cheveu."),
        node("rng_shadow_3", ("🌑", "Frappe de l'ombre"), 22, Some("rng_shadow_2"), 3,
            "Disparaître, puis frapper dans le dos."),
    ] },
    Branch { class_id: "RANGER", name: "Précision", nodes: &[
        node("rng_precision_1", ("🎯", "Main sûre"), 5, None, 1,
            "La flèche part où l'œil regarde."),
        node("rng_precision_2", ("🔎", "Point faible"), 10, Some("rng_precision_1"), 2,
            "Vous savez exactement où viser."),
        node("rng_precision_3", ("🏹", "Tir de rupture"), 17, Some("rng_precision_2"), 3,
            "Un trait qui traverse tout ce qui se met en travers."),
    ] },
    Branch { class_id: "RANGER", name: "Traqueur", nodes: &[
        node("rng_tracker_1", ("🫁", "Souffle long"), 9, None, 1,
            "Tenir la distance, aussi longtemps qu'il le faut."),
        node("rng_tracker_2", ("🐺", "Instinct"), 15, Some("rng_tracker_1"), 2,
            "Vous sentez le coup avant qu'il parte."),
        node("rng_tracker_3", ("☠️", "Mise à mort"), 21, Some("rng_tracker_2"), 3,
            "La proie blessée ne va jamais bien loin."),
    ] },
    Branch { class_id: "MAGE", name: "Arcane", nodes: &[
        node("mag_arcane_1", ("🔮", "Canalisation"), 5, None, 1,
            "Moins de puissance perdue entre le sort et la cible."),
        node("mag_arcane_2", ("🌀", "Percée"), 10, Some("mag_arcane_1"), 2,
            "Les armures ne sont, après tout, que de la matière."),
        node("mag_arcane_3", ("☄️", "Météore"), 22, Some("mag_arcane_2"), 3,
            "Le ciel tombe, à l'endroit exact que vous désignez."),
    ] },
    Branch { class_id: "MAGE", name: "Protection", nodes: &[
        node("mag_ward_1", ("🔵", "Bouclier arcanique"), 9, None, 1,
            "Une pellicule de magie, fine mais tenace."),
        node("mag_ward_2", ("✨", "Dissipation"), 15, Some("mag_ward_1"), 2,
            "Ce qui vous frappe perd une part de sa force en chemin."),
        node("mag_ward_3", ("🪞", "Contresort"), 21, Some("mag_ward_2"), 3,
            "Le sort adverse repart d'où il vient."),
    ] },
    Branch { class_id: "MAGE", name: "Sang", nodes: &[
        node("mag_blood_1", ("🩸", "Pacte mineur"), 5, None, 1,
            "Un peu de votre vie en échange d'un peu de puissance."),
        node("mag_blood_2", ("🦟", "Sangsue"), 16, Some("mag_blood_1"), 2,
            "Chaque sort vous nourrit un peu plus."),
        node("mag_blood_3", ("🫀", "Hémorragie"), 23, Some("mag_blood_2"), 3,
            "Vider une cible de sa substance, d'un seul geste."),
    ] },
];
