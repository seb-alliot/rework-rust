//! Where the repository is on this machine.
use std::{
    env,
    path::{Path, PathBuf},
    sync::LazyLock,
};

/// Only the root of the repository holds it.
const AT_THE_ROOT: &str = "apps/bot";

static ROOT: LazyLock<Result<PathBuf, String>> = LazyLock::new(|| {
    let here =
        env::current_dir().map_err(|error| format!("Dossier courant illisible : {error}"))?;
    above(&here).map(Path::to_path_buf).ok_or_else(|| {
        format!(
            "Dépôt introuvable : ni {} ni ses parents ne contiennent `{AT_THE_ROOT}`. \
             Le serveur se lance depuis `rework-rust/`.",
            here.display()
        )
    })
});

/// Looks for the repository from the folder the server starts in, so that it can be moved
/// without compiling again. Called first thing: without it, the server doesn't start.
pub fn find() -> Result<&'static Path, String> {
    ROOT.as_deref().map_err(Clone::clone)
}

/// The repository, where the bot and the dashboard are.
///
/// # Panics
/// When there is none, which [`find`] says at the start.
pub fn root() -> &'static Path {
    find().unwrap_or_else(|reason| panic!("{reason}"))
}

/// The closest folder holding the bot, from `folder` up.
fn above(folder: &Path) -> Option<&Path> {
    folder
        .ancestors()
        .find(|parent| parent.join(AT_THE_ROOT).is_dir())
}
