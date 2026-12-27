use crate::state::Settings;
use anyhow::{Context, Result};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const CONFIG: &str = "berserk-rust.json";

#[cfg(windows)]
fn user_root(bin: &Path) -> Result<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr};
    use windows_sys::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath},
    };
    // Respecte les redirections de Documents (OneDrive, lecteur réseau…).
    let mut raw = ptr::null_mut();
    let result = unsafe { SHGetKnownFolderPath(&FOLDERID_Documents, 0, ptr::null_mut(), &mut raw) };
    if raw.is_null() {
        return Ok(bin.to_owned());
    }
    let path = unsafe {
        let mut len = 0;
        if result >= 0 {
            while *raw.add(len) != 0 {
                len += 1
            }
        }
        let path = OsString::from_wide(std::slice::from_raw_parts(raw, len));
        CoTaskMemFree(raw.cast());
        path
    };
    Ok(if path.is_empty() {
        bin.to_owned()
    } else {
        PathBuf::from(path).join("BerserkMC")
    })
}

#[cfg(not(windows))]
fn user_root(bin: &Path) -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    let legacy = bin.ancestors().nth(2).map(|p| p.join("Data"));
    #[cfg(not(target_os = "macos"))]
    let legacy = bin.parent().map(Path::to_owned);
    for dir in legacy.into_iter().chain([bin.to_owned()]) {
        if dir.join("berserkmc.cfg").is_file() {
            return Ok(dir);
        }
    }
    let home = env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = home.map(|h| h.join("Library/Application Support"));
    #[cfg(not(target_os = "macos"))]
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| h.join(".local/share")));
    Ok(base
        .context("Dossier utilisateur introuvable. Utilise --dir.")?
        .join("BerserkMC"))
}

pub fn java_dir(root: &Path) -> PathBuf {
    #[cfg(windows)]
    if let Ok(exe) = env::current_exe() {
        if let Some(bin) = exe.parent() {
            return bin.join("java");
        }
    }
    root.join("java")
}

pub fn default_root() -> Result<PathBuf> {
    let exe = env::current_exe()?;
    let bin = exe.parent().context("Dossier du lanceur inconnu")?;
    let root = user_root(bin)?;
    if !root.join(CONFIG).try_exists()? {
        let mut sources = vec![bin.join("data")];
        #[cfg(windows)]
        if let Some(base) = env::var_os("APPDATA").filter(|p| !p.is_empty()) {
            sources.push(PathBuf::from(base).join("BerserkMC-Rust"))
        }
        #[cfg(not(windows))]
        if root.ends_with("BerserkMC") {
            sources.push(root.with_file_name("BerserkMC-Rust"))
        }
        if bin != root
            && !root.join("berserkmc.cfg").exists()
            && bin.join("berserkmc.cfg").is_file()
        {
            sources.push(bin.to_owned());
        }
        for src in sources {
            if src.join(CONFIG).is_file()
                || src.join("berserkmc.cfg").is_file()
                || src.join("instances").is_dir()
            {
                migrate(&src, &root, &java_dir(&root)).with_context(|| {
                    format!("Migration de {} vers {}", src.display(), root.display())
                })?;
                break;
            }
        }
    }
    Ok(root)
}

// Ne pas suivre les liens d'une ancienne installation ni fusionner deux mondes.
pub(crate) fn ordinary(path: &Path) -> Result<bool> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Ok(false);
        }
    }
    Ok(meta.is_file() || meta.is_dir())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    if src.is_file() {
        fs::copy(src, dst)?;
    } else {
        fs::create_dir(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            if ordinary(&entry.path())? {
                copy_tree(&entry.path(), &dst.join(entry.file_name()))?
            }
        }
    }
    Ok(())
}

fn import_entry(src: &Path, dst: &Path) -> Result<()> {
    if !src.try_exists()? || dst.try_exists()? || !ordinary(src)? {
        return Ok(());
    }
    let parent = dst.parent().context("Dossier de destination inconnu")?;
    fs::create_dir_all(parent)?;
    let stage = tempfile::tempdir_in(parent)?;
    let path = stage.path().join("entry");
    copy_tree(src, &path)?;
    fs::rename(path, dst)?;
    Ok(())
}

fn migrate(src: &Path, dst: &Path, java: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    if dst.join(CONFIG).try_exists()? || src.canonicalize()? == dst.canonicalize()? {
        return Ok(());
    }
    let mut cfg = Settings::read(src)?;
    for folder in [
        "accounts",
        "archives",
        "assets",
        "cache",
        "icons",
        "instances",
        "libraries",
        "meta",
        "metacache",
        "mods",
        "skins",
        "themes",
        "versions",
        "java",
    ] {
        let from = src.join(folder);
        let to = if folder == "java" {
            java.to_owned()
        } else {
            dst.join(folder)
        };
        if !from.is_dir() || !ordinary(&from)? || from == to {
            continue;
        }
        if to.try_exists()? && !ordinary(&to)? {
            continue;
        }
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let mut dest = to.join(entry.file_name());
            if folder == "instances" && dest.try_exists()? {
                // Ne jamais mélanger les sauvegardes de deux instances homonymes.
                let mut id = entry.file_name();
                id.push("-rust");
                dest = to.join(id);
            }
            import_entry(&entry.path(), &dest)?;
        }
    }
    for file in ["accounts.json", "berserkmc.cfg"] {
        import_entry(&src.join(file), &dst.join(file))?;
    }
    // Une installation C++ peut déjà utiliser ce dossier. Conserver ses profils distincts.
    let existing = Settings::read(dst)?;
    for name in existing.players {
        if cfg.players.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            continue;
        }
        if let Some(skin) = existing.skins.get(&name) {
            cfg.skins.insert(name.clone(), skin.clone());
        }
        let key = format!("slim:{name}");
        if let Some(v) = existing.preferences.get(&key) {
            cfg.preferences.insert(key, v.clone());
        }
        cfg.players.push(name);
    }
    // Écrit en dernier pour qu'une copie interrompue puisse reprendre au prochain démarrage.
    cfg.save(dst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::save;
    #[test]
    fn migration_preserves_both_installations() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let bin = temp.path().join("Application");
        let old = bin.join("data");
        let root = temp.path().join("Mes documents/BerserkMC");
        let java = bin.join("java");
        let mut settings = Settings::default();
        settings.add("TestLocal")?;
        settings.save(&old)?;
        save(
            &old.join("instances/Survie/.minecraft/saves/test/level.dat"),
            b"rust",
        )?;
        save(&old.join("instances/Autre/instance.cfg"), b"name=Autre")?;
        save(&old.join("java/temurin-25/bin/java.exe"), b"jdk")?;
        save(&old.join("skins/custom.png"), b"png")?;
        save(
            &root.join("instances/Survie/.minecraft/saves/test/level.dat"),
            b"cpp",
        )?;
        save(
            &root.join("accounts.json"),
            br#"{"accounts":[{"offline_name":"AutreCompte","offline_skin":"Alex"}]}"#,
        )?;
        migrate(&old, &root, &java)?;
        assert_eq!(
            fs::read(root.join("instances/Survie/.minecraft/saves/test/level.dat"))?,
            b"cpp"
        );
        assert_eq!(
            fs::read(root.join("instances/Survie-rust/.minecraft/saves/test/level.dat"))?,
            b"rust"
        );
        assert!(old
            .join("instances/Survie/.minecraft/saves/test/level.dat")
            .exists());
        assert_eq!(fs::read(java.join("temurin-25/bin/java.exe"))?, b"jdk");
        assert!(!root.join("java").exists());
        assert_eq!(Settings::read(&root)?.players, ["TestLocal", "AutreCompte"]);
        assert_eq!(Settings::read(&root)?.skins["AutreCompte"], "Alex.png");
        assert_eq!(fs::read(root.join("skins/custom.png"))?, b"png");
        save(&root.join("instances/Autre/instance.cfg"), b"name=Modifie")?;
        migrate(&old, &root, &java)?;
        assert_eq!(
            fs::read(root.join("instances/Autre/instance.cfg"))?,
            b"name=Modifie"
        );
        assert!(!root.join("instances/Autre-rust").exists());
        Ok(())
    }

    #[test]
    fn system_paths() -> Result<()> {
        let bin = env::current_exe()?.parent().unwrap().to_owned();
        let dir = user_root(&bin)?;
        #[cfg(windows)]
        {
            assert!(dir.ends_with("BerserkMC") || dir == bin);
            assert_eq!(java_dir(&dir), bin.join("java"));
        }
        #[cfg(not(windows))]
        assert_eq!(java_dir(&dir), dir.join("java"));
        Ok(())
    }
}
