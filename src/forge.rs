use crate::net::{Job, Remote};
use anyhow::{ensure, Result};
use std::{
    collections::HashSet,
    fs::File,
    path::{Path, PathBuf},
};
use zip::{ZipArchive, ZipWriter};

// Même liste et mêmes empreintes que VersionFilterData.cpp.
pub fn fml(job: &Job, game: &Path, id: &str) -> Result<()> {
    let mut libs = vec![];
    if id == "1.3.2" || id == "1.4" || id.starts_with("1.4.") {
        libs.extend([
            ("argo-2.25.jar", "bb672829fde76cb163004752b86b0484bd0a7f4b"),
            (
                "guava-12.0.1.jar",
                "b8e78b9af7bf45900e14c6f958486b6ca682195f",
            ),
            (
                "asm-all-4.0.jar",
                "98308890597acb64047f7e896638e0d98753ae82",
            ),
        ]);
        if id != "1.3.2" {
            libs.push((
                "bcprov-jdk15on-147.jar",
                "b6f5d9926b0afbde9f4dbe3db88c5247be7794bb",
            ))
        }
    } else if matches!(id, "1.5" | "1.5.1" | "1.5.2") {
        libs.extend([
            (
                "argo-small-3.2.jar",
                "58912ea2858d168c50781f956fa5b59f0f7c6b51",
            ),
            (
                "guava-14.0-rc3.jar",
                "931ae21fa8014c3ce686aaa621eae565fefb1a6a",
            ),
            (
                "asm-all-4.1.jar",
                "054986e962b88d8660ae4566475658469595ef58",
            ),
            (
                "bcprov-jdk15on-148.jar",
                "960dea7c9181ba0b17e8bab0c06a43f0a5f04e65",
            ),
            (
                "scala-library.jar",
                "458d046151ad179c85429ed7420ffb1eaf6ddf85",
            ),
            match id {
                "1.5" => (
                    "deobfuscation_data_1.5.zip",
                    "5f7c142d53776f16304c0bbe10542014abad6af8",
                ),
                "1.5.1" => (
                    "deobfuscation_data_1.5.1.zip",
                    "22e221a0d89516c1f721d6cab056a7e37471d0a6",
                ),
                _ => (
                    "deobfuscation_data_1.5.2.zip",
                    "446e55cd986582c70fcf12cb27bc00114c5adfd9",
                ),
            },
        ]);
    }
    for (name, hash) in libs {
        let file = Remote {
            url: format!("https://files.multimc.org/fmllibs/{name}"),
            sha1: hash.into(),
            size: 0,
            path: String::new(),
        };
        job.file(&file, &game.join("lib").join(name))?;
    }
    Ok(())
}

// Les classes de Forge remplacent les classes vanilla dans un JAR temporaire propre à la partie.
pub fn merge(client: &Path, mods: &[PathBuf], dest: &Path) -> Result<()> {
    let mut out = ZipWriter::new(File::create(dest)?);
    let mut names = HashSet::new();
    for path in mods.iter().rev().map(PathBuf::as_path).chain([client]) {
        let mut jar = ZipArchive::new(File::open(path)?)?;
        for i in 0..jar.len() {
            let file = jar.by_index(i)?;
            let name = file.name();
            if file.is_dir() || name.starts_with("META-INF/") || !names.insert(name.to_owned()) {
                continue;
            }
            ensure!(
                file.enclosed_name().is_some() && !file.is_symlink(),
                "Entrée de JAR invalide"
            );
            out.raw_copy_file(file)?;
        }
    }
    out.finish()?;
    Ok(())
}

#[test]
fn overlay_wins() -> Result<()> {
    use std::io::{Read, Write};
    let temp = tempfile::tempdir()?;
    let base = temp.path().join("client.jar");
    let patch = temp.path().join("forge.jar");
    let dest = temp.path().join("merged.jar");
    for (file, content) in [(&base, "vanilla"), (&patch, "forge")] {
        let mut z = ZipWriter::new(File::create(file)?);
        z.start_file("Test.class", zip::write::SimpleFileOptions::default())?;
        z.write_all(content.as_bytes())?;
        z.finish()?;
    }
    merge(&base, &[patch], &dest)?;
    let mut zip = ZipArchive::new(File::open(dest)?)?;
    let mut text = String::new();
    zip.by_name("Test.class")?.read_to_string(&mut text)?;
    assert_eq!(text, "forge");
    assert_eq!(zip.len(), 1);
    Ok(())
}
