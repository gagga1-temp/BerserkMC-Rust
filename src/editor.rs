use crate::{
    catalog,
    net::{key, load, save, Job},
    state::{Instance, LOADERS},
};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};

#[derive(Default,serde::Serialize)]
pub struct Preview {
    title: String,
    version: String,
    icon: Option<String>,
}

pub fn preview(inst: &Instance,page:&str,name:&str)->Preview {
    let mut result=Preview::default();
    result.icon=read_icon(inst,page,name,&mut result);
    result
}

pub fn pack_icon(inst: &Instance, page: &str, name: &str) -> Option<String> {
    preview(inst,page,name).icon
}

fn read_icon(inst: &Instance, page: &str, name: &str, result:&mut Preview) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::{fs::File, io::Read, path::Path};

    let mods = matches!(page, "mods" | "coremods");
    let lower = name.to_ascii_lowercase();
    let active = lower.strip_suffix(".disabled").unwrap_or(&lower);
    if Path::new(name).file_name()?.to_str()? != name
        || !(mods && [".jar", ".zip", ".litemod"].iter().any(|ext| active.ends_with(ext))
            || matches!(page, "texturepacks" | "resourcepacks") && lower.ends_with(".zip"))
    {
        return None;
    }
    let path = inst.game().join(page).join(name);
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(File::open(path).ok()?)).ok()?;
    let logo = if mods { mod_logo(&mut archive,result) } else { Some("pack.png".into()) };
    if page=="mods" {
        let base=name.strip_suffix(".disabled").unwrap_or(name);
        let logo=inst.dir.join("mod-icons").join(format!("{base}.png"));
        if !logo.is_symlink() && logo.metadata().is_ok_and(|m|m.len()<=128_000) {
            if let Ok(bytes)=std::fs::read(logo){return Some(STANDARD.encode(bytes))}
        }
    }
    let icon = archive.by_name(&logo?).ok()?;
    const LIMIT: u64 = 2 * 1024 * 1024;
    if icon.size() > LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    icon.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= LIMIT).then(|| STANDARD.encode(bytes))
}

fn mod_logo(zip: &mut zip::ZipArchive<std::io::BufReader<std::fs::File>>, result:&mut Preview) -> Option<String> {
    use std::io::Read;
    for file in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml", "fabric.mod.json", "quilt.mod.json", "mcmod.info", "litemod.json"] {
        let mut text = String::new();
        let Ok(entry) = zip.by_name(file) else { continue };
        if entry.take(512 * 1024).read_to_string(&mut text).is_err() { continue; }
        let info: Value = if file.ends_with(".toml") {
            toml::from_str(&text).unwrap_or_default()
        } else {
            serde_json::from_str(&text).or_else(|_| {
                // Certains mods incluent des retours à la ligne bruts dans la description.
                serde_json::from_str(&text.replace(['\n','\r','\t'], " "))
            }).unwrap_or_default()
        };
        let data = [&info["mods"][0], &info["quilt_loader"], &info[0], &info["modList"][0], &info]
            .into_iter().find(|v|v.is_object()).unwrap_or(&Value::Null);
        let clean = |s:&str| !s.trim().is_empty() && !s.contains("${") && !s.starts_with('@');
        if result.title.is_empty() {
            result.title = [&data["displayName"], &data["metadata"]["name"], &data["name"]]
                .iter().filter_map(|v|v.as_str()).find(|s|clean(s)).unwrap_or_default().trim().into();
        }
        if result.version.is_empty() {
            result.version=data["version"].as_str().filter(|s|clean(s)).unwrap_or_default().trim().into();
            if result.version.is_empty() && file.ends_with(".toml") {
                if let Ok(manifest)=zip.by_name("META-INF/MANIFEST.MF") {
                    let mut text=String::new();
                    if manifest.take(128*1024).read_to_string(&mut text).is_ok() {
                        result.version=text.lines().filter_map(|line|line.split_once(':'))
                            .find(|(k,v)|k.eq_ignore_ascii_case("Implementation-Version") && clean(v.trim()))
                            .map(|(_,v)|v.trim().to_owned()).unwrap_or_default();
                    }
                }
            }
        }
        let icon = &info["icon"];
        let sized = icon.as_object().and_then(|sizes| sizes.iter()
            .min_by_key(|(k,_)| k.parse::<u32>().unwrap_or(u32::MAX).abs_diff(88)).map(|(_,v)|v));
        for v in [&info["mods"][0]["logoFile"], icon, sized.unwrap_or(&Value::Null),
                  &info["quilt_loader"]["metadata"]["icon"], &info[0]["logoFile"], &info["modList"][0]["logoFile"]] {
            if let Some(path) = v.as_str() {
                let name = path.trim_start_matches('/');
                if zip.index_for_name(name).is_some() { return Some(name.into()); }
            }
        }
        if let Some(id) = info["id"].as_str() {
            let path = format!("assets/{id}/icon.png");
            if zip.index_for_name(&path).is_some() { return Some(path); }
        }
    }
    zip.file_names().find(|name| matches!(name.rsplit('/').next(), Some("logo.png" | "icon.png" | "mod_logo.png"))).map(str::to_owned)
}

pub fn choices(job: &Job, uid: &str, mc: &str) -> Result<Vec<String>> {
    if uid == "net.minecraft" {
        return Ok(catalog::catalogue(job, false)?
            .versions
            .into_iter()
            .map(|v| v.id)
            .collect());
    }
    key(mc)?;
    match uid {
        "net.minecraftforge" | "net.neoforged" => {
            let index: Value = job.cached(
                &format!("https://meta.prismlauncher.org/v1/{uid}/index.json"),
                &job.root
                    .join("meta/berserk-loaders")
                    .join(uid)
                    .join("index.json"),
                false,
            )?;
            let mut rows: Vec<_> = index["versions"]
                .as_array()
                .context("Index invalide")?
                .iter()
                .filter(|v| catalog::supports(v, mc))
                .collect();
            rows.sort_by_key(|v| v["recommended"] != true);
            Ok(rows
                .iter()
                .filter_map(|v| v["version"].as_str().map(String::from))
                .collect())
        }
        "net.fabricmc.fabric-loader" | "org.quiltmc.quilt-loader" => {
            let host = if uid.starts_with("net.fabricmc") {
                "https://meta.fabricmc.net/v2"
            } else {
                "https://meta.quiltmc.org/v3"
            };
            let rows: Vec<Value> = job.cached(
                &format!("{host}/versions/loader/{mc}"),
                &job.root
                    .join("meta/berserk-loaders")
                    .join(uid)
                    .join(format!("{mc}-versions.json")),
                false,
            )?;
            Ok(rows
                .iter()
                .filter_map(|v| v["loader"]["version"].as_str().map(String::from))
                .collect())
        }
        _ => bail!("Ce composant dépend de la version de Minecraft."),
    }
}

pub fn change(inst: &Instance, op: &str, uid: &str, version: &str) -> Result<()> {
    let path = inst.dir.join("mmc-pack.json");
    let mut doc: Value = load(&path)?;
    let rows = doc["components"]
        .as_array_mut()
        .context("Composants absents")?;
    let pos = rows.iter().position(|v| v["uid"] == uid);
    let known = |id: &str| LOADERS[1..].iter().any(|e| e.1 == id);
    if op == "set" {
        key(version)?;
        ensure!(uid == "net.minecraft" || known(uid), "Composant inconnu");
        if uid == "net.minecraft" && version != inst.version {
            ensure!(
                inst.loader == "Vanilla",
                "Retire d’abord le chargeur avant de changer de version Minecraft."
            );
        }
        if known(uid) {
            ensure!(
                !rows.iter().any(|v| v["uid"] != uid
                    && v["disabled"] != true
                    && known(v["uid"].as_str().unwrap_or_default())),
                "Retire d’abord le chargeur actuel."
            );
        }
        let mut item = pos
            .map(|i| rows[i].clone())
            .unwrap_or_else(|| json!({"uid":uid}));
        let obj = item.as_object_mut().context("Composant invalide")?;
        obj.retain(|key, _| !key.starts_with("cached") && key != "disabled");
        item["version"] = json!(version);
        if uid == "net.minecraft" {
            item["important"] = json!(true)
        } else {
            item["cachedRequires"] = json!([{"uid":"net.minecraft","equals":inst.version}])
        }
        if let Some(i) = pos {
            rows[i] = item
        } else {
            rows.push(item)
        }
    } else {
        let i = pos.context("Composant absent")?;
        match op {
            "up" if i > 0 => rows.swap(i, i - 1),
            "down" if i + 1 < rows.len() => rows.swap(i, i + 1),
            "remove" if known(uid) => {
                rows.remove(i);
            }
            "toggle" if known(uid) => {
                if rows[i]["disabled"] == true {
                    ensure!(
                        inst.loader == "Vanilla",
                        "Désactive le chargeur actuel avant d’en activer un autre."
                    );
                    if let Some(requires) = rows[i]["cachedRequires"].as_array() {
                        ensure!(
                            !requires.iter().any(|r| r["uid"] == "net.minecraft"
                                && r["equals"].is_string()
                                && r["equals"] != inst.version),
                            "Ce chargeur demande une autre version de Minecraft."
                        );
                    }
                }
                rows[i]["disabled"] = json!(rows[i]["disabled"] != true);
            }
            _ => bail!("Action indisponible pour ce composant."),
        }
    }
    save(&path, &serde_json::to_vec_pretty(&doc)?)
}

pub fn runtime(inst: &Instance, java: &str, memory: &str) -> Result<()> {
    ensure!(!java.contains(['\n', '\r', '\0']), "Chemin Java invalide");
    let ram = if memory.is_empty() {
        None
    } else {
        let n = memory.parse::<u32>().context("Mémoire invalide")?;
        ensure!((512..=65536).contains(&n), "Choisis entre 512 et 65536 Mo.");
        Some(n)
    };
    let path = inst.dir.join("instance.cfg");
    let old = std::fs::read_to_string(&path)?;
    let mut lines: Vec<_> = old
        .lines()
        .filter(|l| {
            !matches!(
                l.split_once('=').map(|p| p.0.trim()),
                Some(
                    "OverrideJava"
                        | "OverrideJavaLocation"
                        | "JavaPath"
                        | "OverrideMemory"
                        | "MaxMemAlloc"
                )
            )
        })
        .map(str::to_owned)
        .collect();
    lines.push(format!("OverrideJavaLocation={}", !java.is_empty()));
    if !java.is_empty() {
        lines.push(format!("JavaPath={}", java.replace('\\', "\\\\")))
    }
    lines.push(format!("OverrideMemory={}", ram.is_some()));
    if let Some(n) = ram {
        lines.push(format!("MaxMemAlloc={n}"))
    }
    save(&path, format!("{}\n", lines.join("\n")).as_bytes())
}

#[test]
fn forge_lifecycle() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let i = Instance::create(temp.path(), "Survie", "1.3.2", "Vanilla", "")?;
    let uid = "net.minecraftforge";
    change(&i, "set", uid, "4.3.5.318")?;
    let list = || Instance::list(temp.path()).unwrap().remove(0);
    assert_eq!(list().loader_version, "4.3.5.318");
    assert!(change(&list(), "set", "net.minecraft", "1.8.9").is_err());
    change(&list(), "toggle", uid, "")?;
    assert_eq!(list().loader, "Vanilla");
    change(&list(), "remove", uid, "")?;
    assert_eq!(list().version, "1.3.2");
    runtime(&list(), r"C:\Test Java\java.exe", "2048")?;
    assert_eq!(list().java, r"C:\Test Java\java.exe");
    assert_eq!(list().ram, Some(2048));
    assert!(runtime(&list(), "", "-1").is_err());
    Ok(())
}

#[test]
fn pack_preview_reads_only_the_requested_archive() -> Result<()> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::{fs, io::Write};
    let temp = tempfile::tempdir()?;
    let inst = Instance::create(temp.path(), "Survie", "1.8.9", "Vanilla", "")?;
    let png = include_bytes!("../assets/logo.png");
    for page in ["resourcepacks", "texturepacks"] {
        let dir = inst.game().join(page);
        fs::create_dir_all(&dir)?;
        let name = "Forêt #2.ZIP";
        let mut zip = zip::ZipWriter::new(fs::File::create(dir.join(name))?);
        zip.start_file("pack.png", zip::write::SimpleFileOptions::default())?;
        zip.write_all(png)?;
        zip.finish()?;
        assert_eq!(pack_icon(&inst, page, name), Some(STANDARD.encode(png)));
        fs::write(dir.join("bad.zip"), b"invalid")?;
        assert_eq!(pack_icon(&inst, page, "bad.zip"), None);
    }
    assert_eq!(
        pack_icon(&inst, "resourcepacks", "../texturepacks/Forêt #2.ZIP"),
        None
    );
    assert_eq!(pack_icon(&inst, "saves", "Forêt #2.ZIP"), None);
    let mods = inst.game().join("mods");
    fs::create_dir_all(&mods)?;
    for (name,meta,text) in [
        ("forge.jar","META-INF/mods.toml","[[mods]]\ndisplayName='Test Mod'\nversion='1.2'\nlogoFile='images/test.png'"),
        ("fabric.jar.disabled","fabric.mod.json",r#"{"name":"Test Mod","description":"ligne 1
ligne 2","version":"1.2","icon":{"64":"images/test.png"}}"#)
    ] {
        let mut zip = zip::ZipWriter::new(fs::File::create(mods.join(name))?);
        zip.start_file(meta, zip::write::SimpleFileOptions::default())?;
        zip.write_all(text.as_bytes())?;
        zip.start_file("images/test.png", zip::write::SimpleFileOptions::default())?;
        zip.write_all(png)?;
        zip.finish()?;
        let info = preview(&inst, "mods", name);
        assert_eq!(info.title,"Test Mod");
        assert_eq!(info.version,"1.2");
        assert_eq!(info.icon, Some(STANDARD.encode(png)));
    }
    Ok(())
}
