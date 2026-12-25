use crate::{account::Session, net, state::Settings};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{fs, path::Path};

pub fn png(root: &Path, key: &str, slim: bool) -> Result<Vec<u8>> {
    macro_rules! bundled {
        ($($name:literal),*) => {match key {
            $($name => return Ok(if slim { include_bytes!(concat!("../qt/skins/textures/",$name,"_Slim.png")).to_vec() }
              else {include_bytes!(concat!("../qt/skins/textures/",$name,"_Classic.png")).to_vec()})),*,
            _=>()
        }}
    }
    bundled!("Alex", "Ari", "Efe", "Kai", "Makena", "Noor", "Steve", "Sunny", "Zuri");
    let file = root.join("skins").join(format!("{}.png", net::key(key)?));
    ensure!(file.metadata()?.len() <= 1048576, "Skin trop volumineux");
    let data = fs::read(file)?;
    ensure!(
        data.starts_with(b"\x89PNG\r\n\x1a\n")
            && data.get(16..20) == Some(&64u32.to_be_bytes()[..])
            && matches!(data.get(20..24), Some([0, 0, 0, 32 | 64])),
        "PNG de skin invalide"
    );
    Ok(data)
}

#[cfg(feature = "gui")]
pub fn upload(job: &net::Job, session: &Session, key: &str, slim: bool) -> Result<()> {
    use reqwest::blocking::multipart::{Form, Part};
    ensure!(
        session
            .expires
            .is_some_and(|t| t > std::time::Instant::now()),
        "Reconnecte ton compte Microsoft."
    );
    let url = "https://api.minecraftservices.com/minecraft/profile/skins";
    let request = if key.is_empty() {
        job.client.delete(format!("{url}/active"))
    } else {
        let file = Part::bytes(png(&job.root, key, slim)?)
            .file_name("skin.png")
            .mime_str("image/png")?;
        let form = Form::new()
            .text("variant", if slim { "slim" } else { "classic" })
            .part("file", file);
        job.client.post(url).multipart(form)
    };
    let response = request.bearer_auth(&session.token).send()?;
    ensure!(
        response.status().is_success(),
        "Minecraft a refusé le changement de skin ({})",
        response.status()
    );
    Ok(())
}

const PACK: &str = "BerserkMC-local-skin";
fn pack_name(s: &Session) -> String {
    format!("{PACK}-{}", s.uuid)
}

pub fn refresh(game: &Path, s: &Session, data: &[u8]) -> Result<()> {
    let dir = game
        .join("resourcepacks")
        .join(pack_name(s))
        .join("assets/minecraft/textures/entity");
    if !dir.is_dir() {
        return Ok(());
    }
    for target in [
        texture(&s.uuid, true)?,
        texture(&s.uuid, false)?,
        "steve".into(),
    ] {
        let path = dir.join(format!("{target}.png"));
        if path.is_file() {
            net::save(&path, data)?;
            break;
        }
    }
    Ok(())
}
fn texture(uuid: &str, modern: bool) -> Result<String> {
    let id = u128::from_str_radix(uuid, 16)?;
    let hash = (id ^ (id >> 32) ^ (id >> 64) ^ (id >> 96)) as i32;
    if !modern {
        return Ok(if hash & 1 == 0 { "steve" } else { "alex" }.into());
    }
    // Ordre de DefaultPlayerSkin, index calculé par UUID.hashCode() et Math.floorMod.
    let index = hash.rem_euclid(18) as usize;
    let names = [
        "alex", "ari", "efe", "kai", "makena", "noor", "steve", "sunny", "zuri",
    ];
    Ok(format!(
        "player/{}/{}",
        if index < 9 { "slim" } else { "wide" },
        names[index % 9]
    ))
}

pub fn apply(
    root: &Path,
    game: &Path,
    client: &Path,
    release: &str,
    cfg: &Settings,
    s: &Session,
) -> Result<()> {
    let name = cfg.skins.get(&s.name).filter(|_| s.expires.is_none());
    let folder = pack_name(s);
    let pack = game.join("resourcepacks").join(&folder);
    let options = game.join("options.txt");
    if name.is_none() && !options.exists() {
        return Ok(());
    }
    let old = match fs::read_to_string(&options) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    if name.is_none() && !old.contains(PACK) {
        return Ok(());
    }
    let line = old.lines().find(|l| l.starts_with("resourcePacks:"));
    let mut list: Vec<String> = serde_json::from_str(
        line.and_then(|l| l.strip_prefix("resourcePacks:"))
            .unwrap_or("[]"),
    )
    .context("Liste des packs de ressources invalide")?;
    list.retain(|p| {
        let key = p.strip_prefix("file/").unwrap_or(p);
        key != "BerserkMC-local-skin.zip"
            && !key
                .strip_prefix("BerserkMC-local-skin-")
                .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
    });
    if let Some(file) = name {
        let mut jar = zip::ZipArchive::new(fs::File::open(client)?)?;
        if jar.index_for_name("mob/char.png").is_some()
            && jar
                .index_for_name("assets/minecraft/textures/entity/steve.png")
                .is_none()
        {
            return Ok(());
        }
        let modern = jar
            .index_for_name("assets/minecraft/textures/entity/player/wide/steve.png")
            .is_some();
        let mut target = texture(&s.uuid, modern)?;
        if !modern
            && jar
                .index_for_name("assets/minecraft/textures/entity/alex.png")
                .is_none()
        {
            target = "steve".into()
        }
        let path = format!("assets/minecraft/textures/entity/{target}.png");
        ensure!(
            jar.index_for_name(&path).is_some(),
            "Cette version ne prend pas en charge les skins locaux par pack."
        );
        let version: Value = match jar.by_name("version.json") {
            Ok(f) => serde_json::from_reader(f)?,
            Err(_) => Value::Null,
        };
        let pv = &version["pack_version"];
        let major = pv["resource_major"]
            .as_u64()
            .or_else(|| pv["resource"].as_u64())
            .or_else(|| pv.as_u64())
            .unwrap_or_else(
                || match release.split('.').take(2).collect::<Vec<_>>().as_slice() {
                    ["1", "6" | "7" | "8"] => 1,
                    ["1", "9" | "10"] => 2,
                    ["1", "13"] => 4,
                    _ => 3,
                },
            );
        let format = [major, pv["resource_minor"].as_u64().unwrap_or(0)];
        let meta = json!({"pack":{"description":"BerserkMC · Skin local","pack_format":major,"min_format":format,"max_format":format}});
        let slim = cfg.preferences.get(&format!("slim:{}", s.name)) == Some(&Value::Bool(true));
        let data = png(
            root,
            file.strip_suffix(".png").context("Nom de skin invalide")?,
            slim,
        )?;
        net::save(&pack.join(path), &data)?;
        net::save(&pack.join("pack.mcmeta"), &serde_json::to_vec(&meta)?)?;
        list.push(if major < 4 {
            folder
        } else {
            format!("file/{folder}")
        });
    }
    let replacement = format!("resourcePacks:{}", serde_json::to_string(&list)?);
    let next = if let Some(l) = line {
        old.replacen(l, &replacement, 1)
    } else {
        format!(
            "{}{}\n",
            if old.is_empty() {
                String::new()
            } else {
                format!("{old}\n")
            },
            replacement
        )
    };
    if next != old {
        net::save(&options, next.as_bytes())?
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_skin_pack() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let jar = root.join("client.jar");
        let mut z = zip::ZipWriter::new(fs::File::create(&jar)?);
        for name in ["alex", "steve"] {
            z.start_file(
                format!("assets/minecraft/textures/entity/{name}.png"),
                zip::write::SimpleFileOptions::default(),
            )?;
        }
        z.finish()?;
        let s = Session::offline("TestLocal")?;
        let mut cfg = Settings::default();
        cfg.skins.insert(s.name.clone(), "Alex.png".into());
        for (ver, format) in [("1.8.9", 1), ("1.10.2", 2), ("1.12.2", 3), ("1.13.2", 4)] {
            apply(root, root, &jar, ver, &cfg, &s)?;
            let folder = pack_name(&s);
            let meta: Value =
                net::load(&root.join("resourcepacks").join(&folder).join("pack.mcmeta"))?;
            assert_eq!(meta["pack"]["pack_format"], format);
            let name = if format < 4 {
                folder
            } else {
                format!("file/{folder}")
            };
            assert_eq!(
                fs::read_to_string(root.join("options.txt"))?.trim(),
                format!("resourcePacks:{}", json!([name]))
            );
        }
        Ok(())
    }
    #[test]
    fn local_pack_switch_and_clear() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let s = Session::offline("TestLocal")?;
        let target = format!(
            "assets/minecraft/textures/entity/{}.png",
            texture(&s.uuid, true)?
        );
        let jar = if let Some(path) = std::env::var_os("BERSERK_TEST_CLIENT") {
            path.into()
        } else {
            let path = root.join("client.jar");
            let mut z = zip::ZipWriter::new(fs::File::create(&path)?);
            for name in [
                "assets/minecraft/textures/entity/player/wide/steve.png",
                &target,
            ] {
                z.start_file(name, zip::write::SimpleFileOptions::default())?;
            }
            z.finish()?;
            path
        };
        let old = "resourcePacks:[\"vanilla\",\"file/other.zip\"]\ngamma:0.7\n";
        let options = root.join("options.txt");
        fs::write(&options, old)?;
        let mut cfg = Settings::default();
        net::save(&root.join("skins/custom.png"), &png(root, "Alex", true)?)?;
        for key in ["Steve", "custom"] {
            cfg.skins.insert(s.name.clone(), format!("{key}.png"));
            apply(root, root, &jar, "1.19.4", &cfg, &s)?;
            assert_eq!(fs::read_to_string(&options)?.matches(PACK).count(), 1);
            let path = root.join("resourcepacks").join(pack_name(&s)).join(&target);
            assert_eq!(fs::read(&path)?, png(root, key, false)?);
            let sunny = png(root, "Sunny", false)?;
            refresh(root, &s, &sunny)?;
            assert_eq!(fs::read(path)?, sunny);
        }
        apply(
            root,
            root,
            &jar,
            "1.19.4",
            &cfg,
            &Session::offline("Other")?,
        )?;
        assert_eq!(fs::read_to_string(&options)?, old);
        Ok(())
    }
}
