//! Which files and editor buffers are checked.

use std::path::Path;

const EXTENSIONS: &str = "dart js jsx cjs mjs ts tsx cts mts py rs go java kt kts swift c h cc cpp hpp cs rb php lua sh bash zsh scala sql css scss html vue svelte zig ex exs";

pub fn supports_file(filename: &Path) -> bool {
    filename.extension().is_some_and(|extension| {
        let extension = extension.to_string_lossy().to_lowercase();
        EXTENSIONS.split(' ').any(|known| known == extension)
    })
}

pub fn supports_language(language: &str) -> bool {
    !matches!(language, "" | "plaintext" | "markdown" | "log")
}

/// Whether a file or an editor buffer is written in one of the given languages.
pub fn is_written_in(
    filename: &str,
    language: &str,
    extensions: &[&str],
    languages: &[&str],
) -> bool {
    let filename = filename.to_lowercase();
    let known = |extension: &&str| filename.ends_with(extension);
    extensions.iter().any(known) || languages.contains(&language)
}
