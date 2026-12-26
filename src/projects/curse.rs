use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Project {
    #[serde(default)]
    thumbnail: Option<String>,
    id: u64,
    game: String,
    #[serde(rename = "type")]
    kind: String,
    files: Vec<File>,
}
#[derive(Deserialize)]
struct File {
    id: u64,
    name: String,
    filesize: u64,
    #[serde(rename = "type")]
    channel: String,
    #[serde(default)]
    versions: Vec<String>,
    uploaded_at: String,
}

fn lookup(job: &Job, path: &str) -> Result<Project> {
    job.check()?;
    let response = job
        .client
        .get(format!("https://api.cfwidget.com/{path}"))
        .timeout(Duration::from_secs(40))
        .send()?
        .error_for_status()?;
    let project: Project = serde_json::from_reader(response.take(32 * 1024 * 1024))?;
    ensure!(
        project.game == "minecraft" && project.id > 0,
        "Projet CurseForge incorrect"
    );
    Ok(project)
}
impl File {
    fn compatible(&self, instance: &Instance) -> bool {
        let has = |value: &str| self.versions.iter().any(|v| v.eq_ignore_ascii_case(value));
        self.name.ends_with(".jar")
            && has(&instance.version)
            && has(&instance.loader)
            && (!has("Server") || has("Client"))
    }
    fn artifact(&self, project: u64) -> Result<Remote> {
        ensure!(
            project > 0 && self.id > 0 && (1..=1073741824).contains(&self.filesize),
            "Fichier CurseForge invalide"
        );
        let name = relative(&self.name)?;
        ensure!(!name.contains('/'), "Nom de fichier CurseForge invalide");
        let id = self.id;
        let artifact = format!("berserkmc-{project}");
        Ok(Remote {
            url: format!("https://cursemaven.com/curse/maven/{artifact}/{id}/{artifact}-{id}.jar"),
            size: self.filesize,
            sha1: String::new(),
            path: name.into(),
        })
    }
}

// Curse Maven ne fournit pas de somme SHA pour tous les artefacts.
// Vérifier aussi la structure et les CRC avant de rendre le fichier disponible.
pub(super) fn check_zip(job: &Job, path: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
    ensure!(
        !zip.is_empty() && zip.len() <= 50000,
        "Archive CurseForge incorrecte"
    );
    let mut remaining = 4u64 * 1024 * 1024 * 1024;
    for i in 0..zip.len() {
        job.check()?;
        let mut file = zip.by_index(i)?;
        if file.is_dir() {
            continue;
        }
        let n = file.size();
        remaining = remaining
            .checked_sub(n)
            .context("Fichier décompressé trop grand")?;
        ensure!(
            std::io::copy(&mut file.by_ref().take(n + 1), &mut std::io::sink())? == n,
            "Fichier tronqué"
        );
    }
    Ok(())
}
pub(super) fn install(
    job: &Job,
    slug: &str,
    instance: Option<Instance>,
    cover: &str,
) -> Result<Value> {
    let class = if instance.is_some() {
        "mc-mods"
    } else {
        "modpacks"
    };
    let project = lookup(job, &format!("minecraft/{class}/{}", key(slug)?))?;
    ensure!(
        project.kind
            == if instance.is_some() {
                "Mods"
            } else {
                "Modpacks"
            },
        "Type de projet CurseForge incorrect"
    );
    let file = project
        .files
        .iter()
        .filter(|f| match &instance {
            Some(i) => f.compatible(i),
            None => f.name.ends_with(".zip") && !f.name.to_ascii_lowercase().contains("server"),
        })
        .max_by_key(|f| (f.channel == "release", &f.uploaded_at, f.id))
        .context("Aucun fichier CurseForge disponible pour cette version et ce chargeur.")?;
    let src = file.artifact(project.id)?;
    if let Some(inst) = instance {
        return super::install_mod(job, slug, inst, Some(src));
    }
    let tmp = tempfile::tempdir_in(&job.root)?;
    let archive = tmp.path().join("pack.zip");
    job.stage("Archive", 0., 0.1)
        .file(&src, &archive)
        .context("Ce modpack n’est pas disponible sur Curse Maven.")?;
    let instance = pack(job, &archive, true, cover)?;
    Ok(json!({"id":instance.id(),"message":format!("Modpack « {} » installé.", instance.name)}))
}

pub(super) fn digest(path: &Path) -> Result<Vec<u8>> {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut h)?;
    Ok(h.finalize().to_vec())
}

pub(super) fn dependencies(manifest: &Value) -> Result<Value> {
    ensure!(
        manifest["manifestType"] == "minecraftModpack" && manifest["manifestVersion"] == 1,
        "Archive de modpack CurseForge attendue"
    );
    let mc = &manifest["minecraft"];
    let mut deps = json!({"minecraft":key(field(mc,"version"))?});
    let loaders = mc["modLoaders"]
        .as_array()
        .context("Chargeurs du modpack absents")?;
    if let Some(loader) = loaders
        .iter()
        .find(|l| l["primary"] == true)
        .or_else(|| loaders.first())
    {
        let (kind, version) = field(loader, "id")
            .split_once('-')
            .context("Chargeur incorrect")?;
        let k = match kind {
            "forge" => "forge",
            "neoforge" => "neoforge",
            "fabric" => "fabric-loader",
            "quilt" => "quilt-loader",
            _ => bail!("Chargeur non pris en charge : {kind}"),
        };
        deps[k] = json!(key(version)?);
    }
    Ok(deps)
}

fn pinned(job: &Job, entry: &Value, paxi: bool) -> Result<(Remote, Option<String>)> {
    let id = entry["projectID"]
        .as_u64()
        .filter(|n| *n > 0)
        .context("Projet requis absent")?;
    let fid = entry["fileID"]
        .as_u64()
        .filter(|n| *n > 0)
        .context("Identifiant de fichier absent")?;
    let p = lookup(job, &id.to_string())
        .with_context(|| format!("Projet CurseForge {id} indisponible"))?;
    ensure!(p.id == id, "Projet reçu incorrect");
    let file = p
        .files
        .iter()
        .find(|f| f.id == fid)
        .with_context(|| format!("Fichier CurseForge requis indisponible : {id}/{fid}"))?;
    let mut source = file.artifact(id)?;
    let folder = match p.kind.as_str() {
        "Data Packs" if source.path.ends_with(".zip") => {
            if paxi {
                "config/paxi/datapacks"
            } else {
                "datapacks"
            }
        }
        "Mods" if source.path.ends_with(".jar") => "mods",
        "Resource Packs" | "Texture Packs" if source.path.ends_with(".zip") => "resourcepacks",
        "Shaders" | "Shader Packs" if source.path.ends_with(".zip") => "shaderpacks",
        _ => bail!(
            "Type de fichier non pris en charge pour {} ({})",
            source.path,
            p.kind
        ),
    };
    source.path = format!("{folder}/{}", source.path);
    Ok((source, p.thumbnail))
}

pub(super) fn files(
    job: &Job,
    entries: &[Value],
    paxi: bool,
    icons: &mut Vec<(String, String)>,
) -> Result<Vec<Remote>> {
    ensure!(entries.len() <= 2048, "Trop de fichiers dans le modpack");
    let mut results = Vec::new();
    for batch in entries.chunks(4) {
        job.check()?;
        std::thread::scope(|s| -> Result<()> {
            let tasks: Vec<_> = batch
                .iter()
                .filter(|e| e["required"] != false)
                .map(|e| s.spawn(move || pinned(job, e, paxi)))
                .collect();
            for task in tasks {
                let (src, thumbnail) = task
                    .join()
                    .map_err(|_| anyhow::anyhow!("Lecture interrompue"))??;
                if let (Some(name), Some(url)) = (src.path.strip_prefix("mods/"), thumbnail) {
                    icons.push((name.into(), url));
                }
                results.push(src);
            }
            Ok(())
        })?;
        (job.report)(
            format!("Fichiers requis · {} / {}", results.len(), entries.len()),
            results.len() as f32 / entries.len() as f32,
        );
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_loader_and_version() {
        let dir = tempfile::tempdir().unwrap();
        let inst = Instance::create(dir.path(), "Test", "1.20.1", "Forge", "").unwrap();
        let mut f: File = serde_json::from_value(json!({"id":8,"name":"test.jar","filesize":123,
        "type":"release","versions":["NeoForge","1.20.1"],"uploaded_at":"2025"}))
        .unwrap();
        assert!(!f.compatible(&inst));
        f.versions = vec!["Forge".into(), "1.20.1".into()];
        assert!(f.compatible(&inst));
        f.versions.push("Server".into());
        assert!(!f.compatible(&inst));
        f.name = "../evil.jar".into();
        assert!(f.artifact(10).is_err());
    }
    #[test]
    #[ignore = "Installe deux projets publics CurseForge dans une bibliothèque temporaire"]
    fn live_curseforge_dependencies() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let job = Job::new(dir.path().into(), |_, _| {})?;
        let inst = Instance::create(dir.path(), "Test", "1.20.1", "Fabric", "")?;
        for slug in ["waystones", "better-combat-by-daedelus", "waystones"] {
            install(&job, slug, Some(inst.clone()), "")?;
        }
        let names = fs::read_dir(inst.game().join("mods"))?
            .map(|e| e.unwrap().file_name().to_string_lossy().to_lowercase())
            .collect::<Vec<_>>();
        for part in [
            "waystones",
            "balm",
            "fabric-api-",
            "bettercombat",
            "player-animation",
            "cloth-config",
        ] {
            assert_eq!(
                names.iter().filter(|n| n.contains(part)).count(),
                1,
                "{names:?}"
            );
        }
        Ok(())
    }
    #[test]
    #[ignore = "Téléchargements publics"]
    fn live_curseforge() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let job = Job::new(dir.path().into(), |_, _| {})?;
        let inst = Instance::create(dir.path(), "Fabric Test", "1.20.1", "Fabric", "")?;
        let query = json!({"source":"CurseForge","project":"sodium","pack":false});
        super::super::install(&job, &query, Some(inst.clone()))?;
        let mods = inst.game().join("mods");
        assert_eq!(fs::read_dir(&mods)?.count(), 1);
        let path = fs::read_dir(&mods)?.next().unwrap()?.path();
        eprintln!(
            "Mod : {:?} ({} octets)",
            path.file_name(),
            path.metadata()?.len()
        );
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .contains("1.20.1"));
        let pack = json!({"source":"CurseForge","project":"simple-voice-chat-sound-physics-remastered-modpack-thatmicraftplayr","pack":true});
        super::super::install(&job, &pack, None)?;
        let list = Instance::list(dir.path())?;
        assert_eq!(list.len(), 2);
        let imported = list.iter().find(|i| i.dir != inst.dir).unwrap();
        eprintln!(
            "Pack : {} {} {} {}",
            imported.name, imported.version, imported.loader, imported.loader_version
        );
        let count = fs::read_dir(imported.game().join("mods"))?.count();
        eprintln!("{count} mods");
        assert!(count >= 2);
        Ok(())
    }
}
