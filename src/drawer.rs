//! Where the choices of the player are kept: a small file of text in the
//! folder the system gives to programs for this.

use std::path::PathBuf;

use game_app::ports::{Drawer, SourceError};

/// A file of text.
#[derive(Debug)]
pub struct FileDrawer(pub PathBuf);

impl FileDrawer {
    /// The usual one; beside the program if the system names no folder.
    pub fn usual() -> Self {
        let folder = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        let root = folder("APPDATA")
            .or_else(|| folder("XDG_CONFIG_HOME"))
            .map(PathBuf::from)
            .or_else(|| folder("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_default();
        Self(root.join("Ariminum").join("impostazioni.txt"))
    }
}

impl Drawer for FileDrawer {
    fn read(&self) -> Option<String> {
        std::fs::read_to_string(&self.0).ok()
    }

    fn write(&self, text: &str) -> Result<(), SourceError> {
        let told = |problem: std::io::Error| SourceError(problem.to_string());
        if let Some(folder) = self.0.parent() {
            std::fs::create_dir_all(folder).map_err(told)?;
        }
        std::fs::write(&self.0, text).map_err(told)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_put_in_is_found_again() {
        let folder = std::env::temp_dir().join("3dgame-cassetto-prova");
        let drawer = FileDrawer(folder.join("dentro").join("impostazioni.txt"));
        drawer.write("volume = 0.50\n").expect("written");
        assert_eq!(drawer.read().as_deref(), Some("volume = 0.50\n"));
        std::fs::remove_dir_all(&folder).expect("removed");
        assert_eq!(drawer.read(), None);
    }
}
