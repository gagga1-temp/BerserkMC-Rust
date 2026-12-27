use crate::net::{key,load,save,relative};
use anyhow::{ensure,Context,Result};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::{fs::{self, File},io::{self,Read},path::{Path,PathBuf}};

pub fn setting<'a>(cfg:&'a str,name:&str)->Option<&'a str>{
    cfg.lines().filter_map(|s|s.split_once('=')).find(|(k,_)|k.trim()==name).map(|(_,v)|v.trim())
}

pub fn valid_name(name:&str)->bool{
    (3..=16).contains(&name.len()) && name.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_')
}

#[derive(Clone,Serialize,Deserialize)]
#[serde(default)]
pub struct Settings {
    pub java:String,
    pub memory:u32,
    pub players:Vec<String>,
    pub active:usize,
    pub last:String,
    pub snapshots:bool,
    pub skins:std::collections::BTreeMap<String,String>,
    pub accent:usize,
    pub hide:bool,
    pub preferences:serde_json::Map<String,Value>,
}
impl Default for Settings {
    fn default()->Self {Self{java:String::new(),memory:4096,players:vec![],active:0,last:String::new(),
        snapshots:false,skins:Default::default(),accent:0,hide:false,preferences:Default::default()}}
}
impl Settings {
    pub fn read(root:&Path)->Result<Self>{
        let path=root.join("berserk-rust.json");
        let mut cfg:Self=if path.exists(){load(&path)?}else{
            let mut cfg=Self::default();
            let text=fs::read_to_string(root.join("berserkmc.cfg")).unwrap_or_default();
            if let Some(java)=setting(&text,"JavaPath"){cfg.java=java.replace("\\\\","\\")}
            if let Some(ram)=setting(&text,"MaxMemAlloc").and_then(|v|v.parse().ok()){cfg.memory=ram}
            if let Ok(accounts)=load::<Value>(&root.join("accounts.json")){
                for a in accounts["accounts"].as_array().into_iter().flatten(){
                    if let Some(name)=a["offline_name"].as_str().filter(|n|valid_name(n)){
                        if a["active"]==true {cfg.active=cfg.players.len()}
                        if let Some(skin)=a["offline_skin"].as_str().filter(|s|key(s).is_ok()) {
                            cfg.skins.insert(name.into(),format!("{skin}.png"));
                            let slim=a["offline_skin_variant"].as_str().is_some_and(|v|v.eq_ignore_ascii_case("slim"));
                            cfg.preferences.insert(format!("slim:{name}"),json!(slim));
                        }
                        cfg.players.push(name.into());
                    }
                }
            }
            cfg
        };
        cfg.memory=cfg.memory.clamp(512,65536);
        if cfg.active>=cfg.players.len(){cfg.active=0}
        cfg.skins.retain(|_,file|key(file).is_ok() && file.ends_with(".png"));
        Ok(cfg)
    }
    pub fn save(&self,root:&Path)->Result<()>{
        save(&root.join("berserk-rust.json"),&serde_json::to_vec_pretty(self)?)
    }
    pub fn add(&mut self,name:&str)->Result<()>{
        ensure!(valid_name(name),"Pseudo de 3 à 16 lettres, chiffres ou traits de soulignement.");
        if let Some(i)=self.players.iter().position(|v|v.eq_ignore_ascii_case(name)){self.active=i}
        else {self.active=self.players.len();self.players.push(name.to_string())}
        Ok(())
    }
}

#[derive(Debug,Clone)]
pub struct Instance {
    pub dir:PathBuf,
    pub name:String,
    pub version:String,
    pub loader:String,
    pub loader_version:String,
    pub java:String,
    pub ram:Option<u32>,
    pub problem:Option<String>,
}
pub const LOADERS:[(&str,&str);5]=[("Vanilla",""),("Fabric","net.fabricmc.fabric-loader"),("Quilt","org.quiltmc.quilt-loader"),("Forge","net.minecraftforge"),("NeoForge","net.neoforged")];

impl Instance{
    pub fn id(&self)->String{self.dir.file_name().unwrap_or_default().to_string_lossy().into_owned()}
    pub fn game(&self)->PathBuf{
        if self.dir.join("minecraft").exists() && !self.dir.join(".minecraft").exists(){self.dir.join("minecraft")}else{self.dir.join(".minecraft")}
    }
    fn read(dir:PathBuf)->Result<Self>{
        let cfg=fs::read_to_string(dir.join("instance.cfg")).unwrap_or_default();
        let name=setting(&cfg,"name").filter(|n|!n.is_empty()).map(str::to_string)
            .unwrap_or_else(||dir.file_name().unwrap_or_default().to_string_lossy().into_owned());
        let meta:Value=load(&dir.join("mmc-pack.json"))?;
        let components=meta["components"].as_array().context("Composants de l’instance absents")?;
        let mut version=String::new();
        let mut loader="Vanilla".to_string();
        let mut loader_version=String::new();
        let mut problem=None;
        for c in components.iter().filter(|c| c["disabled"]!=true){
            let uid=c["uid"].as_str().unwrap_or_default();
            let ver=c["version"].as_str().filter(|v|!v.is_empty()).or_else(||c["cachedVersion"].as_str()).unwrap_or_default();
            if uid=="net.minecraft" {version=key(ver)?.to_string()}
            else if let Some(&(title,_))=LOADERS[1..].iter().find(|(_,id)|*id==uid) {
                if loader!="Vanilla" {problem=Some("Plusieurs chargeurs dans cette instance".into())}
                loader=title.to_string();
                if !ver.is_empty(){loader_version=key(ver)?.to_string()}
            } else if !matches!(uid,"org.lwjgl"|"org.lwjgl3"|"net.fabricmc.intermediary"|"net.minecraft.client"|"net.minecraft.java"|"org.quiltmc.hashed"){
                problem=Some(format!("Composant non pris en charge : {uid}"))
            }
        }
        ensure!(!version.is_empty(),"Version de Minecraft manquante");
        let yes=|k|setting(&cfg,k)==Some("true");
        let java=if yes("OverrideJavaLocation")||yes("OverrideJava"){setting(&cfg,"JavaPath").unwrap_or("").replace("\\\\","\\")}else{String::new()};
        let ram=if yes("OverrideMemory"){setting(&cfg,"MaxMemAlloc").and_then(|s|s.parse::<u32>().ok()).map(|v|v.clamp(512,65536))}else{None};
        Ok(Self{dir,name,version,loader,loader_version,java,ram,problem})
    }
    pub fn create(root:&Path,name:&str,version:&str,loader:&str,loader_version:&str)->Result<Self>{
        let uid=LOADERS.iter().find(|(l,_)|*l==loader).context("Chargeur inconnu")?.1;
        let mut components=vec![json!({"uid":"net.minecraft","version":key(version)?,"important":true})];
        if !uid.is_empty(){
            if !loader_version.is_empty(){key(loader_version)?;}
            components.push(json!({"uid":uid,"version":loader_version}));
        }
        let base=root.join("instances");
        fs::create_dir_all(&base)?;
        let tmp=tempfile::tempdir_in(&base)?;
        write_cfg(tmp.path(),name)?;
        save(&tmp.path().join("mmc-pack.json"),&serde_json::to_vec_pretty(&json!({"formatVersion":1,"components":components}))?)?;
        fs::create_dir(tmp.path().join(".minecraft"))?;
        publish(root,tmp.path(),name)
    }
    pub fn list(root:&Path)->Result<Vec<Self>>{
        let base=root.join("instances");
        fs::create_dir_all(&base)?;
        let mut list=vec![];
        for entry in fs::read_dir(base)? {
            let e=entry?;
            if !e.file_type()?.is_dir() || !e.path().join("mmc-pack.json").is_file() || e.file_name().to_string_lossy().starts_with('.') {continue}
            let i=Self::read(e.path()).unwrap_or_else(|err|Self{
                dir:e.path(),name:e.file_name().to_string_lossy().into_owned(),version:"Inconnue".into(),loader:"?".into(),
                loader_version:String::new(),java:String::new(),ram:None,problem:Some(format!("{err:#}"))});
            list.push(i)
        }
        list.sort_by_key(|i|i.name.to_lowercase());
        Ok(list)
    }
    pub fn rename(&self,name:&str)->Result<()>{write_cfg(&self.dir,name)}
    pub fn archive(&self,root:&Path)->Result<()>{
        let dir=root.join("archives");
        fs::create_dir_all(&dir)?;
        let target=available(&dir,&self.id());
        fs::rename(&self.dir,target)?;
        Ok(())
    }
    pub fn duplicate(&self,job:&crate::net::Job,suffix:&str)->Result<()> {
        let base=job.root.join("instances");
        let stage=tempfile::tempdir_in(&base)?;
        let mut dirs=vec![PathBuf::new()];
        let mut files=Vec::new();
        let mut total=0u64;
        while let Some(dir)=dirs.pop(){
            job.check()?;
            for entry in fs::read_dir(self.dir.join(&dir))?{
                let entry=entry?;
                if excluded(&entry)||!crate::storage::ordinary(&entry.path())?{continue}
                let rel=dir.join(entry.file_name());
                if entry.file_type()?.is_dir(){
                    fs::create_dir(stage.path().join(&rel))?;
                    dirs.push(rel);
                }else{
                    let weight=entry.metadata()?.len()+4096;
                    total+=weight;
                    files.push((rel,weight));
                }
            }
        }
        let mut done=0;
        let mut last=std::time::Instant::now();
        for (rel,weight) in files {
            job.check()?;
            fs::copy(self.dir.join(&rel),stage.path().join(rel))?;
            done+=weight;
            if last.elapsed().as_millis()>=80||done==total {
                (job.report)("Copie des fichiers".into(),done as f32/total as f32);
                last=std::time::Instant::now();
            }
        }
        job.check()?;
        let name=format!("{} · {suffix}",self.name);
        write_cfg(stage.path(),&name)?;
        publish(&job.root,stage.path(),&name)?;
        Ok(())
    }
    pub fn export(&self,to:&Path)->Result<()>{
        ensure!(!to.starts_with(&self.dir),"Choisis un dossier hors de l’instance.");
        let tmp= tempfile::NamedTempFile::new_in(to.parent().context("Dossier manquant")?)?;
        let mut zip=zip::ZipWriter::new(tmp);
        fn walk(zip:&mut zip::ZipWriter<tempfile::NamedTempFile>,base:&Path,dir:&Path)->Result<()>{
            for item in fs::read_dir(dir)?{
                let file=item?;
                let kind=file.file_type()?;
                let path=file.path();
                let rel=path.strip_prefix(base)?.to_str().context("Nom de fichier illisible")?.replace('\\',"/");
                if kind.is_symlink() || excluded(&file){continue}
                if kind.is_dir(){walk(zip,base,&path)?}
                else if kind.is_file(){
                    zip.start_file(rel,zip::write::SimpleFileOptions::default().large_file(true))?;
                    io::copy(&mut File::open(path)?,zip)?;
                }
            }
            Ok(())
        }
        walk(&mut zip,&self.dir,&self.dir)?;
        zip.finish()?.persist(to)?;
        Ok(())
    }

    pub fn import(root:&Path,src:&Path)->Result<Self>{
        let base=root.join("instances");
        fs::create_dir_all(&base)?;
        let tmp=tempfile::tempdir_in(&base)?;
        let mut archive=zip::ZipArchive::new(File::open(src)?)?;
        let mut total=0u64;
        let mut selected=None;
        ensure!(archive.len()<=100_000,"Archive trop volumineuse");
        for i in 0..archive.len(){
            let mut entry=archive.by_index(i)?;
            ensure!(!entry.is_symlink(),"Lien symbolique refusé dans le ZIP");
            if entry.is_dir(){continue}
            let rel=relative(entry.name())?;
            let path=tmp.path().join(rel);
            total=total.checked_add(entry.size()).context("Archive trop grande")?;
            ensure!(total<=16*1024*1024*1024,"Archive décompressée supérieure à 16 Gio");
            let parent=path.parent().context("Chemin invalide")?;
            fs::create_dir_all(parent)?;
            if path.file_name().is_some_and(|n|n=="mmc-pack.json"){
                ensure!(selected.is_none(),"Plusieurs instances dans le même ZIP");
                selected=Some(parent.to_owned())
            }
            let mut file=File::create_new(&path)?;
            let n=entry.size();
            ensure!(io::copy(&mut Read::by_ref(&mut entry).take(n+1),&mut file)?==n,"Contenu ZIP incorrect");
        }
        let dir=selected.context("Archive MultiMC attendue (mmc-pack.json manquant)")?;
        let instance=Self::read(dir.clone())?;
        let name=if dir.join("instance.cfg").exists(){instance.name}else{instance.version};
        // Un ZIP ne doit jamais pouvoir choisir un exécutable ou une commande de démarrage.
        save(&dir.join("instance.cfg"),b"InstanceType=OneSix\n")?;
        write_cfg(&dir,&name)?;
        publish(root,&dir,&name)
    }
}
fn excluded(file:&fs::DirEntry)->bool{
    matches!(file.file_name().to_str(),Some("logs"|"crash-reports"|"natives"|"berserk.log"|"launcher_accounts.json"|"accounts.json"))
}
fn write_cfg(dir:&Path,name:&str)->Result<()>{
    let name=name.trim();
    ensure!(!name.is_empty() && name.len()<=100 && !name.chars().any(char::is_control),"Nom d’instance incorrect");
    let path=dir.join("instance.cfg");
    let old=if path.exists(){fs::read_to_string(&path)?}else{"InstanceType=OneSix".into()};
    let mut lines:Vec<_>=old.lines().filter(|s|!s.starts_with("name=")).collect();
    let line=format!("name={name}");
    lines.push(&line);
    save(&path,format!("{}\n",lines.join("\n")).as_bytes())
}
fn available(base:&Path,name:&str)->PathBuf{
    let slug:String=name.chars().map(|c|if c.is_alphanumeric()||c=='-'||c=='_' {c}else{'_'}).collect();
    let mut path=base.join(&slug);
    let mut n=1;
    while path.try_exists().unwrap_or(false){n+=1;path=base.join(format!("{slug}-{n}"))}
    path
}
pub(crate) fn publish(root:&Path,dir:&Path,name:&str)->Result<Instance>{
    let target=available(&root.join("instances"),name);
    let mut inst=Instance::read(dir.to_owned())?;
    fs::rename(dir,&target)?;
    inst.dir=target;
    Ok(inst)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] #[ignore] fn benchmark_copy()->Result<()>{
        let dir=tempfile::tempdir()?;
        let root=dir.path();
        let i=Instance::create(root,"Demo","1.20.1","Vanilla","")?;
        let mut bytes=vec![0u8;1024*1024];
        let mut x=1u32;
        for b in &mut bytes{x^=x<<13;x^=x>>17;x^=x<<5;*b=x as u8;}
        for n in 0..64{fs::write(i.dir.join(format!("mod{n}.jar")),&bytes)?;}
        let job=crate::net::Job::new(root.to_owned(),|_,_|{})?;
        let t=std::time::Instant::now();
        i.duplicate(&job,"copy")?;
        let direct=t.elapsed();
        let t=std::time::Instant::now();
        let zip=root.join("copy.zip");
        i.export(&zip)?;
        Instance::import(root,&zip)?;
        println!("direct {:?}, zip {:?}",direct,t.elapsed());
        Ok(())
    }
    #[test] fn direct_copy()->Result<()>{
        let dir=tempfile::tempdir()?;
        let root=dir.path();
        let i=Instance::create(root,"Demo","1.20.1","Vanilla","")?;
        save(&i.dir.join("saves/world/data"),b"original")?;
        save(&i.dir.join("accounts.json"),b"private")?;
        let job=crate::net::Job::new(root.to_owned(),|_,p|assert!((0.0..=1.0).contains(&p)))?;
        i.duplicate(&job,"copy")?;
        let copy=Instance::list(root)?.into_iter().find(|c|c.dir!=i.dir).unwrap();
        assert!(!copy.dir.join("accounts.json").exists());
        fs::write(copy.dir.join("saves/world/data"),b"edited")?;
        assert_eq!(fs::read(i.dir.join("saves/world/data"))?,b"original");
        job.cancel.store(true,std::sync::atomic::Ordering::Relaxed);
        assert!(i.duplicate(&job,"copy").is_err());
        assert_eq!(Instance::list(root)?.len(),2);
        Ok(())
    }
    #[test] fn roundtrip()->Result<()>{
        let dir=tempfile::tempdir()?;let root=dir.path();
        let i=Instance::create(root,"Mon monde","26.1","Fabric","0.20.1")?;
        save(&i.dir.join("instance.cfg"),b"name=Mon monde\nOverrideJavaLocation=true\nJavaPath=evil\n")?;
        let zip=root.join("export.zip");
        i.export(&zip)?;
        let imported=Instance::import(root,&zip)?;
        assert_eq!(imported.loader,"Fabric");
        assert!(imported.java.is_empty());
        assert_ne!(i.dir,imported.dir);
        assert!(i.dir.exists());
        i.archive(root)?;
        assert_eq!(Instance::list(root)?.len(),1);
        Ok(())
    }
    #[test] fn reads_legacy_settings()->Result<()>{
        let t=tempfile::tempdir()?;let p=t.path();
        save(&p.join("berserkmc.cfg"),b"JavaPath=/test/a b/java\nMaxMemAlloc=8192\n")?;
        save(&p.join("accounts.json"),br#"{"accounts":[{"type":"Offline","offline_name":"Test123","offline_skin":"Alex","offline_skin_variant":"SLIM","active":true}]}"#)?;
        let s=Settings::read(p)?;
        assert_eq!(s.java,"/test/a b/java");
        assert_eq!(s.memory,8192);
        assert_eq!(s.players[s.active],"Test123");
        assert_eq!(s.skins["Test123"],"Alex.png");
        assert_eq!(s.preferences["slim:Test123"],true);
        Ok(())
    }
}
