use super::*;
use sha1::{Digest, Sha1};
use std::collections::BTreeSet;

fn library(id: &str) -> Option<&'static str> {
    // shortcut: pour les JAR absents de Modrinth, limiter les correspondances aux projets identifiés.
    Some(match id {
        "fabric" | "fabric-api" | "fabric-api-base" => "P7dR8mSH",
        "balm" => "MBAkmtvl",
        "cloth-config" | "cloth_config" | "cloth-config2" => "9s6osm5g",
        "player-animator" | "playeranimator" => "gedNE4y2",
        "architectury" => "lhGA9TYQ",
        "geckolib" | "geckolib3" => "8BmcQJ2H",
        "curios" => "vvuO3ImH",
        "fabric-language-kotlin" => "Ha28R6CL",
        "kotlinforforge" => "ordsPcFz",
        "bookshelf" => "uy4Cnpcm",
        "puzzleslib" => "QAGBst4M",
        "yet_another_config_lib_v3" => "1eAoo2KR",
        "resourcefullib" => "G1hIVOrD",
        "resourcefulconfig" => "M1953qlQ",
        "moonlight" => "twkfQtEc",
        "forgeconfigapiport" => "ohNO6lps",
        "collective" => "e0M1UDsY",
        "creativecore" => "OsZiaDHq",
        "terrablender" => "kkmrDlKT",
        "patchouli" => "nU0bVIaL",
        "sophisticatedcore" => "nmoqTijg",
        "trinkets" => "5aaWibi9",
        "cardinal-components-api" => "K01OU20C",
        "owo" => "ccKDOlHs",
        "citadel" => "jJfV67b1",
        "glitchcore" => "s3dmwKy5",
        "supermartijn642corelib" => "rOUBggPv",
        "supermartijn642configlib" => "LN9BxssP",
        "badpackets" => "ftdbN0KK",
        "iceberg" => "5faXoLqX",
        "yungsapi" => "Ua7DFN59",
        "caelus" => "40FYwb4z",
        "placeholder-api" => "eXts2L7r",
        "midnightlib" => "codAaoxh",
        "libraryferret" => "DOB2l4oJ",
        "azurelib" => "7zlUOZvb",
        "bclib" => "BgNRHReB",
        "coroutil" => "rLLJ1OZM",
        "fabric-permissions-api-v0" => "lzVo0Dll",
        "accessories" => "jtmvUHXj",
        "konkrete" => "J81TRJWm",
        "melody" => "CVT4pFB2",
        "kiwi" => "ufdDoWPd",
        "blueprint" => "VsM5EDoI",
        "zeta" => "MVARlG2f",
        "mantle" => "Cg6Uc79H",
        _ => return None,
    })
}
#[derive(Default)]
struct Mods {
    ids: BTreeSet<String>,
    needs: BTreeSet<String>,
}
fn metadata(path: &Path, loader: &str) -> Result<Mods> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
    let mut m = Mods::default();
    let names: &[&str] = match loader {
        "fabric" => &["fabric.mod.json"],
        "quilt" => &["quilt.mod.json", "fabric.mod.json"],
        "neoforge" => &["META-INF/neoforge.mods.toml", "META-INF/mods.toml"],
        _ => &["META-INF/mods.toml"],
    };
    for name in names {
        let Ok(file) = zip.by_name(name) else {
            continue;
        };
        let mut s = String::new();
        file.take(2_000_000).read_to_string(&mut s)?;
        if name.ends_with("toml") {
            let v: Value = toml::from_str(&s)?;
            for item in v["mods"].as_array().into_iter().flatten() {
                let id = field(item, "modId");
                m.ids.insert(id.into());
                for d in v["dependencies"][id].as_array().into_iter().flatten() {
                    if (d["mandatory"] == true || d["type"] == "required") && d["side"] != "SERVER"
                    {
                        m.needs.insert(field(d, "modId").into());
                    }
                }
            }
        } else {
            let v: Value = serde_json::from_str(&s)?;
            let v = v.get("quilt_loader").unwrap_or(&v);
            m.ids.insert(field(v, "id").into());
            for p in v["provides"].as_array().into_iter().flatten() {
                m.ids.insert(p.as_str().unwrap_or(field(p, "id")).into());
            }
            if let Some(map) = v["depends"].as_object() {
                m.needs.extend(map.keys().cloned());
            }
            for d in v["depends"].as_array().into_iter().flatten() {
                if d["optional"] != true {
                    m.needs.insert(d.as_str().unwrap_or(field(d, "id")).into());
                }
            }
        }
        break;
    }
    Ok(m)
}

pub(super) fn required(job: &Job, v: &Value, pending: &mut Vec<(String, String)>) -> Result<()> {
    for d in v["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["dependency_type"] == "required")
    {
        let pin = field(d, "version_id");
        let mut id = field(d, "project_id").to_owned();
        if id.is_empty() && !pin.is_empty() {
            id = field(
                &get(job, &format!("{MR}/version/{}", key(pin)?), &[])?,
                "project_id",
            )
            .into();
        }
        pending.push((key(&id)?.into(), pin.into()));
    }
    Ok(())
}

pub(super) fn resolve(
    job: &Job,
    path: &Path,
    mods: &Path,
    loader: &str,
    pending: &mut Vec<(String, String)>,
) -> Result<Vec<String>> {
    let mut hash = Sha1::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    let hash = format!("{:x}", hash.finalize());
    let response = job
        .client
        .get(format!("{MR}/version_file/{hash}"))
        .timeout(Duration::from_secs(20))
        .send()?;
    if response.status().is_success() {
        let v: Value = serde_json::from_reader(response.take(4_000_000))?;
        ensure!(
            v["files"]
                .as_array()
                .is_some_and(|fs| fs.iter().any(|f| f["hashes"]["sha1"] == hash)),
            "Fichier non reconnu"
        );
        required(job, &v, pending)?;
    }
    let mut m = match metadata(path, loader) {
        Ok(m) => m,
        Err(_) if !pending.is_empty() => return Ok(vec![]),
        Err(_) => return Ok(vec!["métadonnées illisibles".into()]),
    };
    for entry in fs::read_dir(mods)? {
        job.check()?;
        let e = entry?;
        if e.file_type()?.is_file() && e.path().extension().is_some_and(|x| x == "jar") {
            if let Ok(existing) = metadata(&e.path(), loader) {
                m.ids.extend(existing.ids);
            }
        }
    }
    let present: BTreeSet<_> = m.ids.iter().filter_map(|s| library(s)).collect();
    pending.retain(|(id, pin)| !pin.is_empty() || !present.contains(id.as_str()));
    let mut missing = vec![];
    let exact = !pending.is_empty();
    for dep in m.needs.difference(&m.ids) {
        if matches!(
            dep.as_str(),
            "" | "java" | "minecraft" | "fabricloader" | "forge" | "neoforge" | "quilt_loader"
        ) {
            continue;
        }
        if let Some(id) = library(dep) {
            if !present.contains(id) && !pending.iter().any(|(i, _)| i == id) {
                pending.push((id.into(), String::new()));
            }
        } else if !exact {
            missing.push(dep.clone());
        }
    }
    Ok(missing)
}

#[test]
fn forge_only_requires_client_libraries() -> Result<()> {
    use std::io::Write;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.jar");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path)?);
    zip.start_file(
        "META-INF/mods.toml",
        zip::write::SimpleFileOptions::default(),
    )?;
    zip.write_all(
        br#"
[[mods]]
modId="test"
[[dependencies.test]]
modId="balm"
mandatory=true
side="BOTH"
[[dependencies.test]]
modId="server"
mandatory=true
side="SERVER"
[[dependencies.test]]
modId="optional"
mandatory=false
"#,
    )?;
    zip.finish()?;
    let m = metadata(&path, "forge")?;
    assert_eq!(m.needs, BTreeSet::from(["balm".into()]));
    Ok(())
}
