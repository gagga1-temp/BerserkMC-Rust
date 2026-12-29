use crate::net::{Job,Remote,load,key,relative};
use anyhow::{ensure,Context,Result};
use serde_json::Value;
use std::{collections::HashSet,env,fs::{self, File},io,path::{Path,PathBuf}};

#[derive(Clone,Copy)]
pub struct Platform {pub os:&'static str, pub arch:&'static str}
pub const HOST:Platform=Platform{os:if cfg!(target_os="macos"){"osx"}else{env::consts::OS},arch:env::consts::ARCH};

impl Platform {
    pub fn allows(&self,item:&Value)->bool{
        let Some(rules)=item["rules"].as_array() else {return true};
        let mut allowed=false;
        for rule in rules{
            let os=&rule["os"];
            if os["name"].as_str().is_some_and(|s|s!=self.os){continue}
            if let Some(arch)=os["arch"].as_str(){
                if arch!=self.arch && !(arch=="amd64" && self.arch=="x86_64") && !(arch=="arm64" && self.arch=="aarch64"){continue}
            }
            if os["version"].is_string() {continue}
            if rule["features"].as_object().is_some_and(|map|map.values().any(|v|v!=false)){continue}
            allowed=rule["action"]=="allow";
        }
        allowed
    }
    fn classifier(&self,name:&str)->bool{
        let Some(c)=name.split(':').nth(3) else{return true};
        let native=c.strip_prefix("natives-").unwrap_or(c);
        let (os,arch)=native.split_once('-').unwrap_or((native,""));
        let os=if os=="macos" {"osx"} else {os};
        if !matches!(os,"linux"|"windows"|"osx"){return true}
        if os!=self.os{return false}
        match arch {
            "arm64"|"aarch_64"|"aarch64"=>self.arch=="aarch64",
            "x86"=>self.arch=="x86",
            "x86_64"|"x64"=>self.arch=="x86_64",
            "" if c.starts_with("natives-")=>self.arch=="x86_64",
            _=>true,
        }
    }
}

fn maven(name:&str)->Result<String>{
    let (coord,ext)=name.split_once('@').unwrap_or((name,"jar"));
    let fields=coord.split(':').collect::<Vec<_>>();
    ensure!((3..=4).contains(&fields.len()),"Coordonnées Maven incorrectes : {name}");
    let base=fields[0].replace('.',"/");
    let (artifact,ver)=(fields[1],fields[2]);
    let suffix=fields.get(3).map_or(String::new(),|c|format!("-{c}"));
    let path=format!("{base}/{artifact}/{ver}/{artifact}-{ver}{suffix}.{ext}");
    relative(&path)?;
    Ok(path)
}

fn artifact(lib:&Value,name:&str)->Result<Remote>{
    let mut remote=if lib["downloads"]["artifact"].is_object(){
        serde_json::from_value::<Remote>(lib["downloads"]["artifact"].clone())?
    } else {
        let path=maven(name)?;
        let base=lib["url"].as_str().unwrap_or("https://libraries.minecraft.net").trim_end_matches('/');
        Remote{url:format!("{base}/{path}"),path,sha1:lib["sha1"].as_str().unwrap_or_default().into(),size:lib["size"].as_u64().unwrap_or(0)}
    };
    if remote.path.is_empty(){remote.path=maven(name)?}
    ensure!(remote.url.starts_with("https://"),"Bibliothèque sans URL sécurisée : {name}");
    Ok(remote)
}

fn game_artifact(lib:&Value,name:&str,version:&str,offline:bool)->Result<Remote>{
    // Authlib 2.1.28 grise le multijoueur des profils locaux en 1.16.5.
    if offline && version=="1.16.5" && name=="com.mojang:authlib:2.1.28" {
        let path=maven("com.mojang:authlib:2.2.30")?;
        return Ok(Remote{
            url:format!("https://libraries.minecraft.net/{path}"),path,
            sha1:"636b02c6b39287da628f577ea93542980cb2d93db7797c00db3afdff682191e4".into(),
            size:87497,
        })
    }
    artifact(lib,name)
}

pub struct Libraries{
    pub classpath:Vec<PathBuf>,
    pub client:PathBuf,
    pub installer:Option<PathBuf>,
    pub natives:tempfile::TempDir,
}

pub fn libraries(job:&Job,meta:&Value,loader:&Value,dir:&Path,game:&Path,offline:bool)->Result<Libraries>{
    let base=job.root.join("libraries");
    let id=key(meta["id"].as_str().context("Version absente")?)?;
    let client=base.join(format!("com/mojang/minecraft/{id}/minecraft-{id}-client.jar"));
    let mut downloads=vec![(serde_json::from_value(meta["downloads"]["client"].clone())?,client.clone())];
    let mut classpath=vec![];
    let mut native_jars=vec![];
    let mut installer=None;
    let mut seen=HashSet::new();
    let mut shadowed=HashSet::new();
    for (group,cp,overrides) in [(&loader["libraries"],true,true),(&meta["libraries"],true,false),(&loader["mavenFiles"],false,false)]{
        for lib in group.as_array().into_iter().flatten(){
            let name=lib["name"].as_str().context("Bibliothèque sans nom")?;
            if !HOST.allows(lib) || !HOST.classifier(name){continue}
            let fields:Vec<_>=name.split(':').collect();
            ensure!(fields.len()>=3,"Bibliothèque incorrecte : {name}");
            let module=(fields[0],fields[1],fields.get(3).copied());
            if overrides {shadowed.insert(module);}
            else if cp && shadowed.contains(&module){continue}
            if !lib["downloads"].is_object() || lib["downloads"]["artifact"].is_object(){
                let file=game_artifact(lib,name,id,offline && cp)?;
                let dest=base.join(relative(&file.path)?);
                if name.ends_with(":installer"){installer=Some(dest.clone())}
                if cp && !classpath.contains(&dest){classpath.push(dest.clone())}
                if seen.insert(dest.clone()){downloads.push((file,dest))}
            }
            if let Some(class)=lib["natives"][HOST.os].as_str(){
                let class=class.replace("\u{24}{arch}",if HOST.arch=="x86"{"32"}else{"64"});
                let native:Remote=serde_json::from_value(lib["downloads"]["classifiers"][class].clone())
                    .with_context(||format!("Bibliothèque native absente : {name}"))?;
                let dest=base.join(relative(&native.path)?);
                native_jars.push(dest.clone());
                if seen.insert(dest.clone()){downloads.push((native,dest))}
            }
        }
    }
    if HOST.arch=="aarch64" && !classpath.iter().any(|p|p.to_string_lossy().contains("lwjgl-") && p.to_string_lossy().contains("arm64")) {
        anyhow::bail!("Cette version ne publie pas les bibliothèques LWJGL ARM64 nécessaires pour {}.",HOST.os)
    }
    let mut overlays=vec![];
    for lib in loader["jarMods"].as_array().into_iter().flatten(){
        let remote=artifact(lib,lib["name"].as_str().context("Nom de module Forge absent")?)?;
        let path=base.join(relative(&remote.path)?);
        overlays.push(path.clone());
        downloads.push((remote,path));
    }
    job.many("Jeu et bibliothèques",&downloads)?;
    let natives=tempfile::Builder::new().prefix("natives-").tempdir_in(dir)?;
    if loader["+traits"].as_array().is_some_and(|v|v.iter().any(|t|t=="legacyFML")){
        ensure!(!overlays.is_empty(),"Archive Forge absente du profil");
        crate::forge::fml(job,game,id)?;
    }
    if overlays.is_empty(){classpath.push(client.clone())}else{
        let merged=natives.path().join("minecraft.jar");
        crate::forge::merge(&client,&overlays,&merged)?;
        classpath.push(merged);
    }
    for jar in native_jars{
        let mut zip=zip::ZipArchive::new(File::open(jar)?)?;
        for i in 0..zip.len(){
            let mut entry=zip.by_index(i)?;
            if entry.is_dir() || entry.name().starts_with("META-INF/"){continue}
            let rel=relative(entry.name())?;
            let ext=Path::new(rel).extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            if !matches!((HOST.os,ext.as_str()),("windows","dll")|("osx","dylib"|"jnilib")|("linux","so")){continue}
            let dst=natives.path().join(rel);
            fs::create_dir_all(dst.parent().unwrap())?;
            io::copy(&mut entry,&mut File::create(dst)?)?;
        }
    }
    Ok(Libraries{classpath,client,installer,natives})
}

pub fn assets(job:&Job,meta:&Value,game:&Path)->Result<PathBuf>{
    let assets=job.root.join("assets");
    let id=key(meta["assetIndex"]["id"].as_str().context("Index de ressources absent")?)?;
    let index=assets.join(format!("indexes/{id}.json"));
    job.file(&serde_json::from_value(meta["assetIndex"].clone())?,&index)?;
    let data:Value=load(&index)?;
    let virtual_dir=if data["map_to_resources"]==true {game.join("resources")}else{assets.join("virtual").join(id)};
    let mut downloads=Vec::new();
    let mut links=Vec::new();
    let mut seen=HashSet::new();
    for (name,item) in data["objects"].as_object().context("Liste des ressources absente")?{
        let hash=item["hash"].as_str().context("Empreinte absente")?;
        ensure!(hash.len()==40 && hash.bytes().all(|c|c.is_ascii_hexdigit()),"Empreinte de ressource invalide");
        let suffix=format!("{}/{hash}",&hash[..2]);
        let dest=assets.join("objects").join(&suffix);
        if data["virtual"]==true || data["map_to_resources"]==true {
            links.push((dest.clone(),virtual_dir.join(relative(name)?)));
        }
        if seen.insert(hash){
            downloads.push((Remote{url:format!("https://resources.download.minecraft.net/{suffix}"),size:item["size"].as_u64().unwrap_or(0),sha1:hash.into(),path:String::new()},dest))
        }
    }
    job.many("Ressources",&downloads)?;
    for (from,to) in links{
        if !to.exists(){
            fs::create_dir_all(to.parent().unwrap())?;
            fs::copy(from,to)?;
        }
    }
    Ok(virtual_dir)
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test] fn offline_authlib_165()->Result<()>{
        let original="com.mojang:authlib:2.1.28";
        let lib=json!({"downloads":{"artifact":{"path":"original.jar","url":"https://libraries.minecraft.net/original.jar"}}});
        let fixed=game_artifact(&lib,original,"1.16.5",true)?;
        assert_eq!(fixed.path,"com/mojang/authlib/2.2.30/authlib-2.2.30.jar");
        assert_eq!(fixed.url,format!("https://libraries.minecraft.net/{}",fixed.path));
        assert_eq!(fixed.sha1.len(),64);
        assert_eq!(game_artifact(&lib,original,"1.16.5",false)?.path,"original.jar");
        assert_eq!(game_artifact(&lib,original,"1.16.4",true)?.path,"original.jar");
        assert_eq!(game_artifact(&lib,"com.mojang:authlib:3.0.0","1.16.5",true)?.path,"original.jar");
        Ok(())
    }
    #[test] fn native_platforms(){
        let linux=Platform{os:"linux",arch:"x86_64"};
        let mac=Platform{os:"osx",arch:"aarch64"};
        let win=Platform{os:"windows",arch:"x86_64"};
        let rule=json!({"rules":[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]});
        assert!(linux.allows(&rule) && !mac.allows(&rule));
        assert!(linux.classifier("g:a:1:natives-linux"));
        assert!(!linux.classifier("g:a:1:natives-windows"));
        assert!(mac.classifier("g:a:1:natives-macos-arm64"));
        assert!(!mac.classifier("g:a:1:natives-macos"));
        assert!(win.classifier("g:a:1:natives-windows"));
        assert!(!win.classifier("g:a:1:natives-windows-arm64"));
        assert!(!win.classifier("g:a:1:linux-aarch_64"));
        assert!(!win.allows(&json!({"rules":[{"action":"allow","features":{"is_demo_user":true}}]})));
    }
    #[test] fn coordinates(){
        assert_eq!(maven("a.b:c:1.2:client@zip").unwrap(),"a/b/c/1.2/c-1.2-client.zip");
        assert!(maven("x:../x:1").is_err())
    }
}
