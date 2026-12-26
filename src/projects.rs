use crate::{
    net::{key, relative, Job, Remote},
    state::Instance,
};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::Url;
use serde_json::{json, Value};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
    time::Duration,
};

mod curse;
mod deps;
const MR: &str = "https://api.modrinth.com/v2";
const MPI: &str = "https://www.modpackindex.com/api/v1";
const PAGE: u64 = 12;

fn get(job: &Job, url: &str, params: &[(&str, String)]) -> Result<Value> {
    job.check()?;
    let response = job
        .client
        .get(url)
        .query(params)
        .timeout(Duration::from_secs(22))
        .send()?;
    ensure!(
        response.status().as_u16() != 429,
        "Trop de requêtes. Réessaie dans quelques instants."
    );
    ensure!(
        response.status().is_success(),
        "Catalogue indisponible (HTTP {}).",
        response.status().as_u16()
    );
    Ok(serde_json::from_reader(response.take(16 * 1024 * 1024))?)
}
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn allowed(url: &str, hosts: &[&str]) -> bool {
    Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.host_str().is_some_and(|h| hosts.contains(&h))
    })
}
fn icon(job: &Job, url: &str) -> Result<Vec<u8>> {
    ensure!(
        allowed(
            url,
            &[
                "cdn.modrinth.com",
                "cdn-raw.modrinth.com",
                "media.forgecdn.net",
                "mediafilez.forgecdn.net"
            ]
        ),
        "Icône externe"
    );
    job.check()?;
    let mut bytes = Vec::new();
    job.client
        .get(url)
        .timeout(Duration::from_secs(5))
        .send()?
        .error_for_status()?
        .take(2097152)
        .read_to_end(&mut bytes)?;
    let mut decoder = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limit = image::Limits::default();
    limit.max_image_width = Some(2048);
    limit.max_image_height = Some(2048);
    limit.max_alloc = Some(32 * 1024 * 1024);
    decoder.limits(limit);
    let mut png = Cursor::new(Vec::new());
    decoder
        .decode()?
        .thumbnail(96, 96)
        .write_to(&mut png, image::ImageFormat::Png)?;
    Ok(png.into_inner())
}
fn mc_version(versions: &Value, cf: bool) -> String {
    let values = versions.as_array().into_iter().flatten().filter_map(|v| {
        if cf {
            v["name"].as_str()
        } else {
            v.as_str()
        }
    });
    let first = values.clone().next().unwrap_or("—");
    values
        .filter_map(|s| {
            Some((
                s.split('.')
                    .map(str::parse::<u32>)
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?,
                s,
            ))
        })
        .max()
        .map(|(_, s)| s)
        .unwrap_or(first)
        .to_owned()
}
fn row(v: &Value, cf: bool, pack: bool) -> Option<Value> {
    if cf {
        let path = if pack { "modpacks" } else { "mc-mods" };
        let link = field(&v["links"], "curseforge");
        let slug = link
            .strip_prefix(&format!("https://www.curseforge.com/minecraft/{path}/"))?
            .trim_end_matches('/');
        if key(slug).is_err()
            || !v["malware"].is_null() && v["malware"] != false
            || (!pack && v["type"] != "mod")
        {
            return None;
        }
        let author = v["authors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a["name"].as_str())
            .take(3)
            .collect::<Vec<_>>()
            .join(", ");
        Some(
            json!({"title":v["name"],"description":v["summary"],"author":author,"image":v["thumbnail_url"],
            "downloads":v["download_count"],"updated":v["latest_release_date"].as_str().unwrap_or(field(v,"last_modified")),
            "mc":mc_version(&v["minecraft_versions"],true),"project":slug}),
        )
    } else {
        if v["project_type"] != if pack { "modpack" } else { "mod" } {
            return None;
        }
        Some(
            json!({"title":v["title"],"description":v["description"],"author":v["author"],"image":v["icon_url"],
            "downloads":v["downloads"],"updated":v["date_modified"],"mc":mc_version(&v["versions"],false),
            "project":key(field(v,"project_id")).ok()?,"release":v["latest_version"]}),
        )
    }
}

pub fn search(job: &Job, q: &Value) -> Result<Value> {
    let cf = match field(q, "source") {
        "CurseForge" => true,
        "Modrinth" => false,
        _ => bail!("Source inconnue"),
    };
    let pack = q["pack"] == true;
    let page = q["page"].as_u64().unwrap_or_default().min(10000);
    let term = field(q, "term").trim();
    let cat = field(q, "category");
    let order = q["sort"].as_u64().unwrap_or_default().min(2) as usize;
    let (result, total) = if cf {
        let mut params = vec![
            ("launchers", "curseforge".into()),
            ("sort", ["downloads", "updated", "name"][order].into()),
            ("limit", PAGE.to_string()),
            ("page", (page + 1).to_string()),
        ];
        if !pack {
            params.push(("type", "mod".into()))
        }
        if !cat.is_empty() {
            params.push(("categories", cat.into()))
        }
        if !term.is_empty() {
            params.push(("name", term.into()))
        }
        let v = get(
            job,
            &format!("{MPI}/{}", if pack { "modpacks" } else { "mods" }),
            &params,
        )?;
        let total = v["meta"]["total"].as_u64().unwrap_or(0);
        (v["data"].clone(), total)
    } else {
        let mut facets = vec![vec![format!(
            "project_type:{}",
            if pack { "modpack" } else { "mod" }
        )]];
        if !cat.is_empty() {
            facets.push(vec![format!("categories:{cat}")]);
        }
        let v = get(
            job,
            &format!("{MR}/search"),
            &[
                ("facets", serde_json::to_string(&facets)?),
                ("query", term.into()),
                ("index", ["downloads", "updated", "relevance"][order].into()),
                ("limit", PAGE.to_string()),
                ("offset", (page * PAGE).to_string()),
            ],
        )?;
        (v["hits"].clone(), v["total_hits"].as_u64().unwrap_or(0))
    };
    let mut rows: Vec<_> = result
        .as_array()
        .context("Réponse de catalogue invalide")?
        .iter()
        .filter_map(|v| row(v, cf, pack))
        .take(PAGE as usize)
        .collect();
    job.check()?;
    std::thread::scope(|s| {
        for item in &mut rows {
            s.spawn(move || {
                item["image"] = json!(icon(job, field(item, "image"))
                    .map(|png| format!("data:image/png;base64,{}", STANDARD.encode(png)))
                    .unwrap_or_default());
            });
        }
    });
    Ok(json!({"rows":rows,"next":(page+1)*PAGE<total}))
}

fn remote(v: &Value) -> Result<Remote> {
    let url = v["url"]
        .as_str()
        .or_else(|| v["downloads"][0].as_str())
        .context("Lien de fichier absent")?;
    ensure!(
        allowed(url, &["cdn.modrinth.com", "cdn-raw.modrinth.com"]),
        "Fichier externe au CDN Modrinth, installation interrompue."
    );
    let hash = field(&v["hashes"], "sha1");
    ensure!(
        hash.len() == 40 && hash.bytes().all(|c| c.is_ascii_hexdigit()),
        "Empreinte de fichier absente"
    );
    let size = v["size"]
        .as_u64()
        .or_else(|| v["fileSize"].as_u64())
        .unwrap_or_default();
    ensure!(
        (1..=1073741824).contains(&size),
        "Taille de fichier non prise en charge"
    );
    Ok(Remote {
        url: url.into(),
        size,
        sha1: hash.into(),
        path: String::new(),
    })
}
fn primary<'a>(v: &'a Value, extension: &str) -> Result<&'a Value> {
    let files = v["files"].as_array().context("Fichiers absents")?;
    files
        .iter()
        .filter(|f| field(f, "filename").ends_with(extension))
        .max_by_key(|f| f["primary"] == true)
        .context("Fichier compatible introuvable")
}
fn cache_logos(job: &Job, inst: &Instance, icons: &[(String, String)]) -> Result<()> {
    let dir = inst.dir.join("mod-icons");
    if icons.is_empty() || fs::create_dir_all(&dir).is_err() {
        return Ok(());
    }
    for (i, batch) in icons.chunks(8).enumerate() {
        job.check()?;
        (job.report)(
            format!("Logos des mods · {} / {}", i * 8, icons.len()),
            0.96 + 0.02 * (i * 8) as f32 / icons.len() as f32,
        );
        std::thread::scope(|s| {
            for (name, url) in batch {
                let target = dir.join(format!("{name}.png"));
                s.spawn(move || {
                    if crate::editor::pack_icon(inst, "mods", name).is_none() {
                        if let Ok(png) = icon(job, url) {
                            let _ = fs::write(target, png);
                        }
                    }
                });
            }
        });
    }
    Ok(())
}
fn pack(job: &Job, archive: &Path, cf: bool, cover: &str) -> Result<Instance> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
    ensure!(zip.len() <= 50000, "Archive trop grande");
    let index = if cf {
        "manifest.json"
    } else {
        "modrinth.index.json"
    };
    let manifest: Value = serde_json::from_reader(zip.by_name(index)?.take(8 * 1024 * 1024))?;
    let deps = if cf {
        curse::dependencies(&manifest)?
    } else {
        ensure!(
            manifest["game"] == "minecraft" && manifest["formatVersion"] == 1,
            "Format de modpack incompatible"
        );
        manifest["dependencies"].clone()
    };
    let mut loader = ("Vanilla", "");
    for (name, k) in [
        ("Fabric", "fabric-loader"),
        ("Quilt", "quilt-loader"),
        ("Forge", "forge"),
        ("NeoForge", "neoforge"),
    ] {
        if let Some(v) = deps[k].as_str() {
            ensure!(loader.0 == "Vanilla", "Chargeurs multiples dans le modpack");
            loader = (name, v);
        }
    }
    let base = job.root.join("instances");
    fs::create_dir_all(&base)?;
    let tmp = tempfile::tempdir_in(&base)?;
    let inst = Instance::create(
        tmp.path(),
        field(&manifest, "name"),
        field(&deps, "minecraft"),
        loader.0,
        loader.1,
    )?;
    let game = inst.game();
    let mut files = vec![];
    let mut total = 0u64;
    let mut paths = std::collections::HashSet::new();
    let entries = manifest["files"]
        .as_array()
        .context("Liste des fichiers absente")?;
    let mut icons = Vec::new();
    let mut bundled = std::collections::HashSet::new();
    let downloads = if cf {
        let folder = manifest["overrides"]
            .as_str()
            .unwrap_or("overrides")
            .trim_end_matches('/');
        let prefix = format!("{}/", relative(folder)?);
        bundled.extend(
            zip.file_names()
                .filter_map(|s| s.strip_prefix(&prefix).map(str::to_owned)),
        );
        let paxi = bundled.iter().any(|name| name.starts_with("config/paxi/"));
        curse::files(
            &job.stage("Recherche des fichiers", 0.1, 0.55),
            entries,
            paxi,
            &mut icons,
        )?
    } else {
        entries
            .iter()
            .filter(|file| !matches!(field(&file["env"], "client"), "unsupported" | "optional"))
            .map(|file| {
                let mut src = remote(file)?;
                src.path = field(file, "path").into();
                Ok(src)
            })
            .collect::<Result<Vec<_>>>()?
    };
    for download in downloads {
        let rel = relative(&download.path)?;
        ensure!(paths.insert(rel.to_lowercase()), "Chemin en double : {rel}");
        // Les overrides sont extraits en dernier et ont priorité sur les fichiers distants.
        if bundled.contains(rel) {
            continue;
        }
        total += download.size;
        let dst = game.join(rel);
        files.push((download, dst));
    }
    ensure!(total <= 16 * 1024 * 1024 * 1024, "Modpack trop volumineux");
    job.stage("Téléchargement", if cf { 0.55 } else { 0.1 }, 0.94)
        .many("Modpack", &files)?;
    let prefixes = if cf {
        for (i, (_, path)) in files.iter().enumerate() {
            (job.report)(
                "Vérification".into(),
                0.94 + 0.02 * i as f32 / files.len() as f32,
            );
            curse::check_zip(job, path)?;
        }
        cache_logos(job, &inst, &icons)?;
        let folder = manifest["overrides"]
            .as_str()
            .unwrap_or("overrides")
            .trim_end_matches('/');
        vec![format!("{}/", relative(folder)?)]
    } else {
        vec!["overrides/".to_owned(), "client-overrides/".to_owned()]
    };
    (job.report)("Extraction".into(), 0.98);
    for prefix in prefixes {
        for i in 0..zip.len() {
            job.check()?;
            let mut entry = zip.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let Some(name) = entry.name().strip_prefix(&prefix) else {
                continue;
            };
            let path = game.join(relative(name)?);
            let n = entry.size();
            total = total.checked_add(n).context("Archive trop grande")?;
            ensure!(
                !entry.is_symlink() && total <= 16 * 1024 * 1024 * 1024,
                "Contenu du modpack refusé"
            );
            fs::create_dir_all(path.parent().context("Dossier absent")?)?;
            let mut output = fs::File::create(path)?;
            ensure!(
                std::io::copy(&mut entry.by_ref().take(n + 1), &mut output)? == n,
                "Fichier incomplet"
            );
        }
    }
    job.check()?;
    if let Some(data) = cover
        .strip_prefix("data:image/png;base64,")
        .filter(|s| s.len() <= 128_000)
    {
        if let Ok(bytes) = STANDARD.decode(data) {
            fs::write(inst.dir.join("berserk-pack.png"), bytes)?;
        }
    }
    crate::state::publish(&job.root, &inst.dir, &inst.name)
}
fn install_mod(job: &Job, project: &str, inst: Instance, cf: Option<Remote>) -> Result<Value> {
    ensure!(
        inst.loader != "Vanilla" && inst.problem.is_none(),
        "Choisis une instance avec un chargeur de mods."
    );
    let loader = inst.loader.to_lowercase();
    let mut pending = Vec::new();
    let mut seen = std::collections::HashMap::new();
    let mods = inst.game().join("mods");
    ensure!(
        !mods.is_symlink() && !inst.game().is_symlink(),
        "Dossier lié non pris en charge"
    );
    fs::create_dir_all(&mods)?;
    let tmp = tempfile::tempdir_in(&mods)?;
    let mut files = vec![];
    let mut primary_path = None;
    let mut missing = vec![];
    if let Some(src) = cf {
        let path = tmp.path().join(&src.path);
        job.stage("Téléchargement du mod", 0.03, 0.25)
            .file(&src, &path)
            .context("Fichier indisponible sur Curse Maven")?;
        curse::check_zip(job, &path)?;
        let dest = mods.join(&src.path);
        if dest.try_exists()? {
            ensure!(
                !dest.is_symlink()
                    && dest.metadata()?.len() == src.size
                    && curse::digest(&dest)? == curse::digest(&path)?,
                "Un autre fichier porte le même nom."
            );
        } else {
            primary_path = Some(path.clone());
        }
        (job.report)("Recherche des dépendances".into(), 0.25);
        missing = deps::resolve(job, &path, &mods, &loader, &mut pending)?;
    } else {
        pending.push((project.to_owned(), String::new()));
    }
    while let Some((id, pin)) = pending.pop() {
        (job.report)(
            format!("Résolution des dépendances · {}", seen.len()),
            0.25 + 0.3 * seen.len() as f32 / (seen.len() + pending.len() + 1) as f32,
        );
        if let Some(resolved) = seen.get(&id) {
            ensure!(
                pin.is_empty() || &pin == resolved,
                "Versions requises incompatibles pour {id}"
            );
            continue;
        }
        ensure!(seen.len() < 64, "Trop de dépendances");
        let v = if pin.is_empty() {
            let list = get(
                job,
                &format!("{MR}/project/{}/version", key(&id)?),
                &[
                    ("game_versions", json!([inst.version]).to_string()),
                    ("loaders", json!([loader]).to_string()),
                ],
            )?;
            let list = list.as_array().context("Versions invalides")?;
            list.iter()
                .find(|x| x["version_type"] == "release")
                .or_else(|| list.first())
                .with_context(|| {
                    format!(
                        "Pas de version compatible avec {} {} pour {id}.",
                        inst.loader, inst.version
                    )
                })?
                .clone()
        } else {
            get(job, &format!("{MR}/version/{}", key(&pin)?), &[])?
        };
        ensure!(
            v["project_id"] == id
                && v["game_versions"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|m| m == &inst.version))
                && v["loaders"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|l| l == &loader)),
            "Version incompatible pour {id}"
        );
        seen.insert(id.clone(), field(&v, "id").to_owned());
        let f = primary(&v, ".jar")?;
        let name = relative(field(f, "filename"))?;
        ensure!(!name.contains('/'), "Nom de mod invalide");
        let src = remote(f)?;
        let dest = mods.join(name);
        if dest.try_exists()? {
            ensure!(
                !dest.is_symlink() && src.verify(&dest)?,
                "Un autre fichier existe déjà : {name}"
            );
        } else {
            ensure!(
                !files.iter().any(|(_, p)| p == &tmp.path().join(name)),
                "Nom de mod en double"
            );
            files.push((src, tmp.path().join(name)));
        }
        deps::required(job, &v, &mut pending)?;
    }
    job.stage("Téléchargement des mods", 0.55, 0.98)
        .many("Mods", &files)?;
    job.check()?;
    let mut added = Vec::new();
    for file in files
        .iter()
        .map(|(_, file)| file)
        .chain(primary_path.iter())
    {
        let path = mods.join(file.file_name().unwrap());
        if let Err(e) = fs::hard_link(file, &path) {
            for new in added {
                fs::remove_file(new)?;
            }
            return Err(e)
                .context("Impossible d’ajouter les mods sans remplacer un fichier existant");
        }
        added.push(path);
    }
    if !missing.is_empty() {
        return Ok(json!(format!(
            "Mod installé. Dépendances à vérifier : {}",
            missing.join(", ")
        )));
    }
    Ok(json!(format!(
        "Mod installé dans « {} » avec ses dépendances requises.",
        inst.name
    )))
}
pub fn install(job: &Job, query: &Value, instance: Option<Instance>) -> Result<Value> {
    if query["source"] == "CurseForge" {
        return curse::install(
            job,
            field(query, "project"),
            instance,
            field(query, "cover"),
        );
    }
    ensure!(query["source"] == "Modrinth", "Source non prise en charge");
    let project = key(field(query, "project"))?;
    if let Some(inst) = instance {
        return install_mod(job, project, inst, None);
    }
    let ver = key(field(query, "release"))?;
    let v = get(job, &format!("{MR}/version/{ver}"), &[])?;
    ensure!(v["project_id"] == project, "Projet incohérent");
    let tmp = tempfile::tempdir_in(&job.root)?;
    let archive = tmp.path().join("pack.mrpack");
    job.stage("Archive", 0., 0.1)
        .file(&remote(primary(&v, ".mrpack")?)?, &archive)?;
    let instance = pack(job, &archive, false, field(query, "cover"))?;
    Ok(json!({"id":instance.id(),"message":format!("Modpack « {} » installé.", instance.name)}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn separate_sources_and_project_types() {
        let mr = json!({"project_id":"Example","project_type":"mod","versions":["1.9","1.21.1"]});
        let cf = json!({"links":{"curseforge":"https://www.curseforge.com/minecraft/modpacks/exemple"},"authors":[{"name":"Sam"}]});
        assert_eq!(row(&mr, false, false).unwrap()["mc"], "1.21.1");
        assert!(row(&mr, false, true).is_none());
        assert!(row(&mr, true, false).is_none());
        assert!(row(&cf, false, true).is_none());
        assert!(row(&cf, true, false).is_none());
        assert_eq!(row(&cf, true, true).unwrap()["author"], "Sam");
        assert!(!allowed(
            "https://cdn.modrinth.com.example.org/test",
            &["cdn.modrinth.com"]
        ));
    }
    #[test]
    #[ignore = "Fichiers publics Better MC BMC4"]
    fn better_mc_datapacks() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let job = Job::new(dir.path().into(), |_, _| {})?;
        let path = dir.path().join("bmc.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&path)?);
        let options = zip::write::SimpleFileOptions::default();
        z.start_file("manifest.json", options)?;
        z.write_all(br#"{"manifestType":"minecraftModpack","manifestVersion":1,"name":"BMC4","minecraft":{"version":"1.20.1","modLoaders":[{"id":"forge-47.4.0"}]},"files":[{"projectID":1434028,"fileID":7476063},{"projectID":1331777,"fileID":10195586}]}"#)?;
        z.start_file(
            "overrides/config/paxi/datapacks/Abnormals Compat 1.0.0.zip",
            options,
        )?;
        z.write_all(b"bundled")?;
        z.finish()?;
        let folder = pack(&job, &path, true, "")?
            .game()
            .join("config/paxi/datapacks");
        assert_eq!(
            fs::read(folder.join("Abnormals Compat 1.0.0.zip"))?,
            b"bundled"
        );
        curse::check_zip(
            &job,
            &folder.join("MoogsEndStructuresIntegrated-datapack-1.20-4.7.1.zip"),
        )?;
        Ok(())
    }
    #[test]
    fn safe_pack_import() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let job = Job::new(dir.path().into(), |_, _| {})?;
        let path = dir.path().join("test.mrpack");
        for name in ["overrides/../../evil", "overrides/config/a.txt"] {
            let mut z = zip::ZipWriter::new(fs::File::create(&path)?);
            let options = zip::write::SimpleFileOptions::default();
            z.start_file("modrinth.index.json", options)?;
            z.write_all(br#"{"formatVersion":1,"game":"minecraft","name":"Test","dependencies":{"minecraft":"1.20.1","fabric-loader":"0.16.0"},"files":[]}"#)?;
            z.start_file(name, options)?;
            z.write_all(b"ok")?;
            z.finish()?;
            let png = include_bytes!("../assets/logo.png");
            let result = pack(
                &job,
                &path,
                false,
                &format!("data:image/png;base64,{}", STANDARD.encode(png)),
            );
            if name.contains("..") {
                assert!(result.is_err());
                assert!(Instance::list(dir.path())?.is_empty());
            } else {
                let i = result?;
                assert_eq!(i.loader, "Fabric");
                assert_eq!(fs::read(i.dir.join("berserk-pack.png"))?, png);
                assert_eq!(fs::read(i.game().join("config/a.txt"))?, b"ok");
            }
        }
        Ok(())
    }
    #[test]
    #[ignore = "Accès réseau aux deux catalogues"]
    fn live_catalogues() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let job = Job::new(dir.path().into(), |_, _| {})?;
        for (source, packs, category, term) in [
            ("Modrinth", true, "optimization", "optimized"),
            ("Modrinth", false, "optimization", "sodium"),
            ("CurseForge", true, "47", "rlcraft"),
            ("CurseForge", false, "1", "journey"),
        ] {
            let result = search(
                &job,
                &json!({"source":source,"pack":packs,"category":category,"term":term,"sort":0}),
            )?;
            let r = &result["rows"][0];
            eprintln!(
                "{source} {term}: {} {} {}",
                r["title"], r["mc"], r["author"]
            );
            assert!(field(r, "image").starts_with("data:image/"));
            assert!(r["title"].is_string() && !field(r, "author").is_empty());
            assert!(!field(r, "project").is_empty());
            assert_eq!(r["release"].is_null(), source == "CurseForge");
        }
        Ok(())
    }
    #[test]
    #[ignore = "Télécharge un mod et un modpack sans les exécuter"]
    fn live_installs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let job = Job::new(dir.path().into(), |_, _| {})?;
        let inst = Instance::create(dir.path(), "Test", "1.20.1", "Fabric", "")?;
        install_mod(&job, "AANobbMI", inst.clone(), None)?;
        assert!(fs::read_dir(inst.game().join("mods"))?.count() > 0);
        install(
            &job,
            &json!({"source":"Modrinth","project":"1KVo5zza","release":"TZx5yt37"}),
            None,
        )?;
        assert_eq!(Instance::list(dir.path())?.len(), 2);
        Ok(())
    }
}
