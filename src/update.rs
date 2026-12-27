use anyhow::{ensure, Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const RELEASES: &str = "https://github.com/gagga1-temp/BerserkMC-Rust/releases";
const API: &str = "https://api.github.com/repos/gagga1-temp/BerserkMC-Rust/releases";
#[derive(Deserialize, serde::Serialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize, serde::Serialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

fn version(tag: &str) -> Result<[u32; 3]> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut v = [0; 3];
    for n in &mut v {
        *n = parts.next().context("Version incomplète")?.parse()?;
    }
    ensure!(parts.next().is_none(), "Version incorrecte");
    Ok(v)
}

fn package(tag: &str) -> Result<String> {
    let exe = env::current_exe()?;
    Ok(if cfg!(all(windows, target_arch = "x86_64")) {
        "BerserkMC-Windows-x64.zip".into()
    } else if cfg!(target_os = "macos") {
        "BerserkMC-macOS-Universal.tar.gz".into()
    } else {
        ensure!(
            cfg!(all(target_os = "linux", target_arch = "x86_64")),
            "Plateforme non prise en charge"
        );
        linux_package(tag, &exe, Path::new("/etc/arch-release").exists())
    })
}

fn linux_package(tag: &str, exe: &Path, arch: bool) -> String {
    if exe != Path::new("/usr/bin/berserkmc") {
        "BerserkMC-Linux-x86_64.tar.gz".into()
    } else if arch {
        format!(
            "berserkmc-{}-1-x86_64.pkg.tar.zst",
            tag.trim_start_matches('v')
        )
    } else {
        "BerserkMC-Linux-amd64.deb".into()
    }
}

fn cache() -> Result<PathBuf> {
    let home = env::var_os(if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "HOME"
    })
    .context("Dossier utilisateur absent")?;
    let dir = PathBuf::from(home);
    ensure!(dir.is_absolute(), "Chemin de cache invalide");
    let base = if cfg!(windows) {
        dir
    } else if cfg!(target_os = "macos") {
        dir.join("Library/Caches")
    } else {
        dir.join(".cache")
    };
    let id = Sha256::digest(env::current_exe()?.as_os_str().as_encoded_bytes());
    Ok(base.join("BerserkMC").join(format!("{id:x}")))
}

fn valid(path: &Path, asset: &Asset) -> Result<bool> {
    if !path.is_file() || path.metadata()?.len() != asset.size {
        return Ok(false);
    }
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(asset.digest.as_deref() == Some(&format!("sha256:{:x}", hash.finalize())))
}

fn pending(dir: &Path) -> Result<Option<PathBuf>> {
    let marker = dir.join("pending.json");
    if !marker.is_file() {
        return Ok(None);
    }
    let release: Release = serde_json::from_slice(&fs::read(&marker)?)?;
    if version(&release.tag_name)? <= version(env!("CARGO_PKG_VERSION"))? {
        fs::remove_file(marker)?;
        return Ok(None);
    }
    let name = package(&release.tag_name)?;
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == name)
        .context("Paquet absent")?;
    let path = dir.join(name);
    ensure!(valid(&path, asset)?, "Mise à jour incomplète");
    Ok(Some(path))
}

pub fn apply() -> Result<bool> {
    let dir = cache()?;
    let Some(path) = pending(&dir)? else {
        return Ok(false);
    };
    let exe = env::current_exe()?;
    install(&path, &exe)?;
    let _ = fs::remove_file(dir.join("pending.json"));
    let _ = fs::remove_file(path);
    Command::new(exe).args(env::args_os().skip(1)).spawn()?;
    Ok(true)
}

pub fn run() -> Result<()> {
    #[cfg(windows)]
    clean_previous(&env::current_exe()?);
    let client = Client::builder()
        .user_agent("BerserkMC-Rust")
        .connect_timeout(Duration::from_secs(8))
        .build()?;
    // Le manifeste public évite le quota de l’API partagé entre les machines du réseau.
    let fetch = |url: &str| -> Result<Release> {
        let response = client
            .get(url)
            .timeout(Duration::from_secs(15))
            .send()?
            .error_for_status()?;
        Ok(response.json()?)
    };
    let release = fetch(&format!("{RELEASES}/latest/download/update.json"))
        .or_else(|_| fetch(&format!("{API}/latest")))?;
    let tag = &release.tag_name;
    if version(tag)? <= version(env!("CARGO_PKG_VERSION"))? {
        return Ok(());
    }
    let name = package(tag)?;
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == name)
        .context("Paquet manquant")?;
    ensure!(
        asset.size > 0 && asset.size < 512 * 1024 * 1024,
        "Taille incorrecte"
    );
    let dir = cache()?;
    fs::create_dir_all(&dir)?;
    let path = dir.join(&name);
    if !valid(&path, asset)? {
        let mut response = client
            .get(format!("{RELEASES}/download/{tag}/{name}"))
            .timeout(Duration::from_secs(300))
            .send()?
            .error_for_status()?;
        let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
        let size = std::io::copy(
            &mut std::io::Read::take(&mut response, asset.size + 1),
            &mut tmp,
        )?;
        ensure!(
            size == asset.size && valid(tmp.path(), asset)?,
            "Paquet non conforme"
        );
        tmp.persist(&path)?;
    }
    let marker = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer(marker.as_file(), &release)?;
    marker.persist(dir.join("pending.json"))?;
    println!("{tag}");
    Ok(())
}
#[cfg(target_os = "linux")]
fn install(path: &Path, exe: &Path) -> Result<()> {
    if path.extension().is_some_and(|x| x == "gz") {
        return install_archive(path, exe, Path::new("berserkmc"));
    }
    ensure!(
        exe == Path::new("/usr/bin/berserkmc"),
        "Paquet système inattendu"
    );
    let mut cmd = Command::new("/usr/bin/pkexec");
    if path.extension().is_some_and(|x| x == "deb") {
        cmd.args(["/usr/bin/dpkg", "-i"]);
    } else {
        cmd.args(["/usr/bin/pacman", "-U", "--noconfirm"]);
    }
    ensure!(
        cmd.arg(path)
            .status()
            .context("Impossible de lancer pkexec")?
            .success(),
        "Installation annulée ou refusée"
    );
    Ok(())
}

#[cfg(any(windows, target_os = "macos"))]
fn replace(old: &Path, new: &Path) -> Result<()> {
    let backup = old.with_extension("berserk-update.tmp");
    ensure!(!backup.exists(), "Sauvegarde déjà présente");
    fs::rename(old, &backup)?;
    if let Err(e) = fs::rename(new, old) {
        fs::rename(&backup, old)?;
        return Err(e.into());
    }
    #[cfg(windows)]
    let _ = fs::remove_file(backup);
    #[cfg(target_os = "macos")]
    let _ = fs::remove_dir_all(backup);
    Ok(())
}

#[cfg(windows)]
fn clean_previous(exe: &Path) {
    // Windows peut verrouiller le binaire jusqu’à la fin du processus précédent.
    let _ = fs::remove_file(exe.with_extension("berserk-update.tmp"));
    // La 0.1.3 laisse encore cette copie lors du passage à la version suivante.
    let legacy = exe.with_extension("backup-0.1.3");
    if let Ok(data) = fs::read(&legacy) {
        if format!("{:x}", Sha256::digest(data))
            == "2167e8b40ca6f8433a6c7f3ebafbe74b5991d2a395b33731e8637526262f7aa7"
        {
            let _ = fs::remove_file(legacy);
        }
    }
}

#[cfg(windows)]
fn install(path: &Path, exe: &Path) -> Result<()> {
    let temp = tempfile::tempdir_in(exe.parent().unwrap())?;
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
    zip.extract(temp.path())?;
    let next = temp.path().join("BerserkMC.exe");
    ensure!(next.is_file(), "Exécutable absent");
    // Le runtime Qt doit rester compatible avec une mise à jour en place.
    for name in zip
        .file_names()
        .filter(|n| !n.ends_with('/') && *n != "BerserkMC.exe")
    {
        let p = temp.path().join(name);
        ensure!(
            fs::read(&p)? == fs::read(exe.parent().unwrap().join(name))?,
            "Runtime modifié, réinstaller l’archive complète"
        );
    }
    replace(exe, &next)
}

#[cfg(target_os = "macos")]
fn install(path: &Path, exe: &Path) -> Result<()> {
    install_archive(
        path,
        exe,
        Path::new("BerserkMC.app/Contents/MacOS/BerserkMC"),
    )
}

#[cfg(unix)]
fn install_archive(path: &Path, exe: &Path, entry: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let parent = exe.parent().context("Dossier d’installation introuvable")?;
    #[cfg(target_os = "macos")]
    let bundle = exe.ancestors().nth(3).filter(|p| {
        p.extension().is_some_and(|ext| ext == "app") && exe.ends_with("Contents/MacOS/BerserkMC")
    });
    #[cfg(target_os = "macos")]
    let parent = bundle.unwrap_or(parent);
    let temp = tempfile::tempdir_in(parent)?;
    tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(path)?)).unpack(temp.path())?;
    let next = temp.path().join(entry);
    let meta = next.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.permissions().mode() & 0o100 != 0,
        "Exécutable invalide"
    );
    #[cfg(target_os = "macos")]
    if let Some(app) = bundle {
        // Les anciennes installations conservent leurs données dans .app/Data.
        let contents = temp.path().join("BerserkMC.app/Contents");
        ensure!(
            contents.join("Info.plist").is_file(),
            "Application incomplète"
        );
        return replace(&app.join("Contents"), &contents);
    }
    fs::rename(next, exe)?;
    Ok(())
}

#[test]
fn linux_package_matches_installation() {
    let system = Path::new("/usr/bin/berserkmc");
    assert_eq!(
        linux_package("v1.2.3", system, true),
        "berserkmc-1.2.3-1-x86_64.pkg.tar.zst"
    );
    assert_eq!(
        linux_package("v1.2.3", system, false),
        "BerserkMC-Linux-amd64.deb"
    );
    for arch in [true, false] {
        assert_eq!(
            linux_package(
                "v1.2.3",
                Path::new("/home/user/target/release/berserkmc"),
                arch
            ),
            "BerserkMC-Linux-x86_64.tar.gz"
        );
    }
}

#[cfg(unix)]
#[test]
fn portable_update_requires_a_valid_executable() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let exe = dir.path().join("launcher");
    let archive = dir.path().join("update.tar.gz");
    fs::write(&exe, b"old")?;
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        fs::File::create(&archive)?,
        flate2::Compression::fast(),
    ));
    let mut header = tar::Header::new_gnu();
    header.set_mode(0o755);
    header.set_size(3);
    header.set_cksum();
    let entry = if cfg!(target_os = "macos") {
        "BerserkMC.app/Contents/MacOS/BerserkMC"
    } else {
        "berserkmc"
    };
    tar.append_data(&mut header, entry, &b"new"[..])?;
    #[cfg(target_os = "macos")]
    tar.append_data(
        &mut header,
        "BerserkMC.app/Contents/Info.plist",
        &b"xml"[..],
    )?;
    tar.into_inner()?.finish()?;
    assert!(install_archive(&archive, &exe, Path::new("absent")).is_err());
    assert_eq!(fs::read(&exe)?, b"old");
    install(&archive, &exe)?;
    assert_eq!(fs::read(&exe)?, b"new");
    #[cfg(target_os = "macos")]
    {
        let app = dir.path().join("Renommé.app");
        let binary = app.join("Contents/MacOS/BerserkMC");
        fs::create_dir_all(binary.parent().unwrap())?;
        fs::write(&binary, b"old")?;
        fs::create_dir(app.join("Data"))?;
        install(&archive, &binary)?;
        assert_eq!(fs::read(&binary)?, b"new");
        assert!(app.join("Data").is_dir());
        assert!(!app.join("Contents.berserk-update.tmp").exists());
    }
    Ok(())
}

#[test]
fn compare_versions() {
    assert!(version("v0.10.0").unwrap() > version("0.9.9").unwrap());
    assert!(version("v0.2.0-beta").is_err());
    assert!(version("1.2.3.4").is_err());
}

#[test]
fn only_complete_newer_packages_are_pending() -> Result<()> {
    let cache = tempfile::tempdir()?;
    let dir = cache.path();
    assert!(pending(dir)?.is_none());
    for tag in [env!("CARGO_PKG_VERSION"), "v99.0.0"] {
        let name = package(tag)?;
        let path = dir.join(&name);
        let asset = Asset {
            name,
            size: 3,
            digest: Some(format!("sha256:{:x}", Sha256::digest(b"abc"))),
        };
        let release = Release {
            tag_name: tag.into(),
            assets: vec![asset],
        };
        fs::write(dir.join("pending.json"), serde_json::to_vec(&release)?)?;
        if tag == env!("CARGO_PKG_VERSION") {
            assert!(pending(dir)?.is_none());
            continue;
        }
        fs::write(&path, b"ab")?;
        assert!(pending(dir).is_err());
        fs::write(&path, b"bad")?;
        assert!(pending(dir).is_err());
        fs::write(&path, b"abc")?;
        assert_eq!(pending(dir)?, Some(path));
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn replace_cleans_up_and_rolls_back() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let exe = dir.path().join("BerserkMC.exe");
    let new = dir.path().join("next.exe");
    fs::write(&exe, b"old")?;
    assert!(replace(&exe, &new).is_err());
    assert_eq!(fs::read(&exe)?, b"old");
    fs::write(&new, b"new")?;
    replace(&exe, &new)?;
    assert_eq!(fs::read(&exe)?, b"new");
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    let locked = exe.with_extension("berserk-update.tmp");
    let unrelated = exe.with_extension("backup-0.1.3");
    fs::write(&locked, b"old")?;
    fs::write(&unrelated, b"unrelated")?;
    clean_previous(&exe);
    assert!(!locked.exists());
    assert!(unrelated.exists());
    Ok(())
}
