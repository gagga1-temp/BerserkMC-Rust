use crate::{net::{Job, Remote, key,load},state::{Instance,LOADERS}};
use anyhow::{ensure,bail,Context,Result};
use serde::{Deserialize,Serialize};
use serde_json::Value;

const MANIFEST:&str="https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
#[derive(Serialize,Deserialize)]
pub struct Catalogue {pub versions:Vec<Version>}
#[derive(Serialize,Deserialize,Clone)]
pub struct Version {pub id:String,#[serde(rename="type")]pub kind:String,url:String,sha1:String,#[serde(rename="releaseTime")]pub date:String}

pub fn catalogue(job:&Job,refresh:bool)->Result<Catalogue>{
    job.cached(MANIFEST,&job.root.join("meta/catalogue.json"),refresh)
}
pub fn minecraft(job:&Job,id:&str)->Result<Value>{
    key(id)?;
    let mut list=catalogue(job,false)?;
    if !list.versions.iter().any(|e|e.id==id){list=catalogue(job,true)?}
    let v=list.versions.into_iter().find(|e|e.id==id).context("Version Minecraft inconnue")?;
    let path=job.root.join("meta/berserk-vanilla").join(format!("{id}.json"));
    job.file(&Remote{url:v.url,sha1:v.sha1,size:0,path:String::new()},&path)?;
    let meta:Value=load(&path)?;
    ensure!(meta["id"]==id,"Version incohérente");
    Ok(meta)
}
pub fn supports(v:&Value,id:&str)->bool{
    v["requires"].as_array().is_some_and(|a|a.iter().any(|r|r["uid"]=="net.minecraft" && r["equals"]==id))
}
pub fn loader(job:&Job,inst:&Instance)->Result<Value>{
    let id=key(&inst.version)?;
    let name=inst.loader.as_str();
    if name=="Vanilla"{return Ok(Value::Null)}
    job.tell(format!("Préparation de {name}…"));
    let uid=LOADERS.iter().find(|l|l.0==name).context("Chargeur inconnu")?.1;
    let base=job.root.join("meta/berserk-loaders").join(uid);
    let mut version=inst.loader_version.clone();
    if matches!(name,"Fabric"|"Quilt"){
        let host=if name=="Fabric" {"https://meta.fabricmc.net/v2"}else{"https://meta.quiltmc.org/v3"};
        let url=format!("{host}/versions/loader/{id}");
        if version.is_empty(){
            let list:Vec<Value>=job.cached(&url,&base.join(format!("{id}-versions.json")),false)?;
            let entry=list.iter().find(|v|v["loader"]["stable"]==true)
                .or_else(||list.iter().find(|v|v["loader"]["version"].as_str().is_some_and(|s|!s.contains('-'))))
                .or_else(||list.first()).with_context(||format!("{name} indisponible pour {id}"))?;
            version=entry["loader"]["version"].as_str().context("Version de chargeur absente")?.into();
        }
        key(&version)?;
        let data:Value=job.cached(&format!("{url}/{version}/profile/json"),&base.join(format!("{id}-{version}.json")),false)?;
        ensure!(data["inheritsFrom"]==id,"Profil {name} incompatible");
        return Ok(data)
    }
    let repo=format!("https://meta.prismlauncher.org/v1/{uid}");
    let index:Value=job.cached(&format!("{repo}/index.json"),&base.join("index.json"),false)?;
    let mut versions=index["versions"].as_array().context("Index de chargeur incorrect")?.iter()
        .filter(|v|supports(v,id));
    let chosen=if version.is_empty(){
        versions.clone().find(|v|v["recommended"]==true).or_else(||versions.next())
    }else{versions.find(|v|v["version"]==version)};
    let Some(entry)=chosen else {bail!("{name} {version} indisponible pour Minecraft {id}")};
    let v=key(entry["version"].as_str().context("Version de chargeur absente")?)?;
    let path=base.join(format!("{v}.json"));
    let remote=Remote{url:format!("{repo}/{v}.json"),sha1:entry["sha256"].as_str().context("Empreinte du chargeur absente")?.into(),size:0,path:String::new()};
    job.file(&remote,&path)?;
    let data:Value=load(&path)?;
    ensure!(data["uid"]==uid && data["version"]==v,"Profil incohérent");
    Ok(data)
}
