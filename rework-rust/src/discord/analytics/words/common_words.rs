//! The words every message has, of which nothing can be told: those of French, of English and
//! of Discord.
use runique::prelude::{HashSet, LazyLock};

const FRENCH: &str = "\
    les des une est pas que qui dans pour sur avec son ses mais comme tout nous vous ils \
    elle elles leur leurs ont aux ces cette plus moins bien quand aussi fait faire être \
    avoir suis sont était étais sera très peu donc car ainsi alors après avant chez entre \
    sans sous vers chaque même autre autres quel quelle quels quelles dont lui moi toi eux \
    notre votre mon ton mes tes nos vos par peut veux veut dit dire oui non ouais nan jai \
    cest sil quil quon nest jsuis jsais";
const ENGLISH: &str = "\
    the and you that was for are with his they this have from one had word but not what all \
    were when your can said there use each she which how their will other about out many \
    then them these some her would make like him into time has look two more see way who its \
    did get come made may part just dont yeah yes";
const SLANG: &str = "mdr lol ptdr xd jsp jpp wsh bref genre truc trucs ouai";

static TOO_COMMON: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let lists = [FRENCH, ENGLISH, SLANG];
    lists.into_iter().flat_map(str::split_whitespace).collect()
});

pub(super) fn is_too_common(word: &str) -> bool {
    TOO_COMMON.contains(word)
}
