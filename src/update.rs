use anyhow::{ensure, Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const API: &str = "https://api.github.com/repos/gagga1-temp/BerserkMC-Rust/releases";
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    id: u64,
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

fn credential() -> Option<String> {
    if let Ok(t) = env::var("BERSERK_GITHUB_TOKEN") {
        return Some(t);
    }
    if let Ok(out) = Command::new("gh")
        .args(["auth", "token", "--hostname", "github.com"])
        .output()
    {
        if out.status.success() {
            return Some(String::from_utf8(out.stdout).ok()?.trim().into());
        }
    }
    let mut git = Command::new("git")
        .args(["credential", "fill"])
        .current_dir(env::temp_dir())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "Never")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    git.stdin
        .take()?
        .write_all(b"protocol=https\nhost=github.com\npath=gagga1-temp/BerserkMC-Rust.git\n\n")
        .ok()?;
    let output = git.wait_with_output().ok()?;
    String::from_utf8(output.stdout)
        .ok()?
        .lines()
        .find_map(|s| s.strip_prefix("password=").map(String::from))
}

fn package(tag: &str) -> String {
    if cfg!(windows) {
        "BerserkMC-Windows-x64.zip".into()
    } else if cfg!(target_os = "macos") {
        "BerserkMC-macOS-Universal.tar.gz".into()
    } else if Path::new("/etc/arch-release").exists() {
        format!(
            "berserkmc-{}-1-x86_64.pkg.tar.zst",
            tag.trim_start_matches('v')
        )
    } else {
        "BerserkMC-Linux-amd64.deb".into()
    }
}

pub fn run(expected: Option<&str>) -> Result<()> {
    let token =
        credential().context("Connectez GitHub via Git ou gh pour les mises à jour privées.")?;
    let client = Client::builder()
        .user_agent("BerserkMC-Rust")
        .connect_timeout(Duration::from_secs(8))
        .build()?;
    let resp = client
        .get(format!("{API}/latest"))
        .bearer_auth(&token)
        .timeout(Duration::from_secs(15))
        .send()?
        .error_for_status()?;
    let release: Release = resp.json()?;
    let tag = &release.tag_name;
    if version(tag)? <= version(env!("CARGO_PKG_VERSION"))? {
        return Ok(());
    }
    let name = package(tag);
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == name)
        .context("Paquet manquant")?;
    if expected.is_none() {
        println!("{tag}");
        return Ok(());
    }
    ensure!(expected == Some(tag.as_str()), "Publication modifiée");
    ensure!(
        asset.size > 0 && asset.size < 512 * 1024 * 1024,
        "Taille incorrecte"
    );
    let digest = asset.digest.as_deref().context("Empreinte manquante")?;
    let mut response = client
        .get(format!("{API}/assets/{}", asset.id))
        .bearer_auth(token)
        .header("Accept", "application/octet-stream")
        .timeout(Duration::from_secs(300))
        .send()?
        .error_for_status()?;
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join(name);
    let mut file = fs::File::create(&path)?;
    let size = std::io::copy(
        &mut std::io::Read::take(&mut response, asset.size + 1),
        &mut file,
    )?;
    drop(file);
    ensure!(size == asset.size, "Téléchargement incomplet");
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(&path)?, &mut hash)?;
    ensure!(
        format!("sha256:{:x}", hash.finalize()) == digest,
        "Empreinte SHA-256 incorrecte"
    );
    install(&path)
}

#[cfg(target_os = "linux")]
fn install(path: &Path) -> Result<()> {
    let mut cmd = Command::new("/usr/bin/pkexec");
    if path.extension().is_some_and(|x| x == "deb") {
        cmd.args(["/usr/bin/dpkg", "-i"]);
    } else {
        cmd.args(["/usr/bin/pacman", "-U", "--noconfirm"]);
    }
    ensure!(
        cmd.arg(path).status()?.success(),
        "Installation annulée ou refusée"
    );
    Ok(())
}

#[cfg(any(windows, target_os = "macos"))]
fn replace(old: &Path, new: &Path) -> Result<()> {
    let backup = old.with_extension(concat!("backup-", env!("CARGO_PKG_VERSION")));
    ensure!(!backup.exists(), "Sauvegarde déjà présente");
    fs::rename(old, &backup)?;
    if let Err(e) = fs::rename(new, old) {
        fs::rename(&backup, old)?;
        return Err(e.into());
    }
    Ok(())
}

#[cfg(windows)]
fn install(path: &Path) -> Result<()> {
    let exe = env::current_exe()?;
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
    replace(&exe, &next)
}

#[cfg(target_os = "macos")]
fn install(path: &Path) -> Result<()> {
    let exe = env::current_exe()?;
    let app = exe.ancestors().nth(3).context("Application introuvable")?;
    ensure!(app.ends_with("BerserkMC.app"), "Emplacement inattendu");
    let temp = tempfile::tempdir_in(app.parent().unwrap())?;
    tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(path)?)).unpack(temp.path())?;
    let next = temp.path().join("BerserkMC.app");
    ensure!(
        next.join("Contents/MacOS/BerserkMC").is_file(),
        "Application incomplète"
    );
    replace(app, &next)
}

#[test]
fn compare_versions() {
    assert!(version("v0.10.0").unwrap() > version("0.9.9").unwrap());
    assert!(version("v0.2.0-beta").is_err());
    assert!(version("1.2.3.4").is_err());
}
