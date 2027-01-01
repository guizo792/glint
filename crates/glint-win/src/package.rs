//! Where the Store package keeps its files. Windows redirects what a package writes to a new
//! folder in AppData into the package's private folder. Glint still sees it at the usual path,
//! but other programs, such as the editor that opens the settings file, do not.
use std::path::PathBuf;
use windows::Storage::ApplicationData;

/// The package's private folder, whose `Roaming` and `Local` stand in for the AppData ones.
/// None when Glint was not installed as a package.
pub fn local_cache() -> Option<PathBuf> {
    let path = ApplicationData::Current()
        .and_then(|data| data.LocalCacheFolder())
        .and_then(|folder| folder.Path())
        .ok()?;
    Some(path.to_string_lossy().into())
}

/// Pick the folder that other programs can see too. The private one is checked first, because
/// inside a package the usual path also exists when only the private one does. A `usual` folder
/// on its own is from the normal installer, and Windows lets the package use it directly.
pub fn real_folder(private: PathBuf, usual: PathBuf) -> PathBuf {
    if !private.exists() && usual.exists() {
        usual
    } else {
        private
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_no_private_folder_outside_a_package() {
        assert_eq!(local_cache(), None);
    }

    #[test]
    fn keeps_existing_settings_and_gives_new_users_the_private_folder() {
        let base = std::env::temp_dir().join(format!("glint-package-{}", std::process::id()));
        let (private, usual) = (base.join("private"), base.join("usual"));
        let pick = || real_folder(private.clone(), usual.clone());
        assert_eq!(pick(), private, "new user");
        std::fs::create_dir_all(&usual).unwrap();
        assert_eq!(pick(), usual, "already used the normal installer");
        std::fs::create_dir_all(&private).unwrap();
        assert_eq!(pick(), private, "already used the package");
        std::fs::remove_dir_all(base).unwrap();
    }
}
