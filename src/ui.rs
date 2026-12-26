//! Moteur Rust de l'interface QML historique. Les appels Qt restent sur le fil principal.
use crate::{account::{self, Session}, catalog, java, launch::{self,Action}, net::{Job,save},state::{Instance,Settings,setting,valid_name}};
use anyhow::{bail,ensure,Context,Result};
use serde_json::{json,Value};
use std::{collections::{HashMap,BTreeSet},ffi::{CString,CStr,c_char,c_void},fs,path::PathBuf,sync::{Arc,atomic::{AtomicBool,Ordering},mpsc::{self,Sender,Receiver}},thread,time::Instant};

unsafe extern "C" {
    fn qt_run(app:*mut c_void,root:*const c_char,qml:*const u8,images:*const u8)->i32;
    fn qt_error(text:*const c_char);
}

pub fn error(message:&str) {
    if let Ok(text)=CString::new(message){unsafe{qt_error(text.as_ptr())}}
}

pub fn run(root:PathBuf,cfg:Settings,instances:Vec<Instance>)->Result<()> {
    let dir=CString::new(root.to_string_lossy().as_bytes())?;
    let mut app=Bridge::new(root,cfg,instances);
    let status=unsafe{qt_run((&mut app as *mut Bridge).cast(),dir.as_ptr(),
        include_bytes!(concat!(env!("OUT_DIR"),"/qml.rcc")).as_ptr(),
        include_bytes!(concat!(env!("OUT_DIR"),"/images.rcc")).as_ptr())};
    ensure!(status==0,"Le chargement de l’interface Qt a échoué ({status})");
    Ok(())
}

// Les deux pointeurs sont empruntés pour la durée de l'appel. Qt copie la réponse
// avant l'appel suivant, y compris avant toute émission de signal.
#[no_mangle]
unsafe extern "C" fn rust_call(state:*mut c_void, data:*const c_char)->*const c_char {
    let app=unsafe{&mut *state.cast::<Bridge>()};
    let req=unsafe{CStr::from_ptr(data)}.to_bytes();
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||->Result<Value>{
        app.request(serde_json::from_slice(req)?)
    }));
    let reply=match result{
        Ok(Ok(value))=>json!({"value":value}),
        Ok(Err(e))=>json!({"error":format!("{e:#}")}),
        Err(_)=>json!({"error":"Opération interrompue"}),
    };
    app.reply=CString::new(reply.to_string()).unwrap();
    app.reply.as_ptr()
}

fn pack_cover(dir:&std::path::Path)->Option<String>{
    use base64::{engine::general_purpose::STANDARD,Engine};
    let path=dir.join("berserk-pack.png");
    if path.is_symlink() || path.metadata().ok()?.len()>128_000 {return None}
    Some(format!("data:image/png;base64,{}",STANDARD.encode(std::fs::read(path).ok()?)))
}

enum Event{
    Progress(String,String,f32),
    Finished(String,Result<Value>),
    Login(Session),
    Code(String,String),
    Started(String),
    Status(String,String)
}
struct Bridge{
    root:PathBuf,
    cfg:Settings,
    instances:Vec<Instance>,
    online:Option<Session>,
    online_skin:(String,bool),
    use_online:bool,
    tx:Sender<Event>,
    rx:Receiver<Event>,
    active:HashMap<String,Arc<AtomicBool>>,
    starts:HashMap<String,Instant>,
    reply:CString,
}
impl Bridge{
    fn new(root:PathBuf,cfg:Settings,instances:Vec<Instance>)->Self{
        let (tx,rx)=mpsc::channel();
        Self{root,cfg,instances,online:None,online_skin:Default::default(),use_online:false,tx,rx,active:HashMap::new(),starts:HashMap::new(),reply:CString::default()}
    }
    fn spawn(&mut self,tag:String,task:impl FnOnce(&Job)->Result<Value>+Send+'static)->Result<()>{
        ensure!(!self.active.contains_key(&tag),"Cette opération est déjà en cours.");
        let tx=self.tx.clone();
        let kind=tag.clone();
        let job=Job::new(self.root.clone(),move|s,p|{
            if kind.starts_with("install:"){let _=tx.send(Event::Progress(kind.clone(),s,p));return;}
            if s=="Jeu en cours"{let _=tx.send(Event::Started(kind.clone()));}
            if p<0. && (kind=="login" || kind.starts_with("java:") || s.starts_with("Téléchargement de Temurin")){
                let _=tx.send(Event::Status(kind.clone(),s));
            }
        })?;
        self.active.insert(tag.clone(),job.cancel.clone());
        let tx=self.tx.clone();
        thread::spawn(move||{
            let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||task(&job)))
                .unwrap_or_else(|_|Err(anyhow::anyhow!("Opération interrompue")));
            let _=tx.send(Event::Finished(tag,result));
        });
        Ok(())
    }
    fn poll(&mut self)->Result<Value>{
        let mut events=vec![];
        while let Ok(event)=self.rx.try_recv(){
            let entry=match event{
                Event::Code(url,code)=>json!(["code",url,code]),
                Event::Progress(tag,s,p)=>json!(["progress",tag,s,p]),
                Event::Status(tag,status)=>json!(["status",tag,status]),
                Event::Started(tag)=>{
                    self.starts.insert(tag.clone(),Instant::now());
                    json!(["started",tag])
                },
                Event::Login(s)=>{
                    let name=s.name.clone();self.online_skin=Default::default();self.online=Some(s);self.use_online=true;
                    json!(["connected",name])
                },
                Event::Finished(tag,result)=>{
                    self.active.remove(&tag);
                    if let Some(start)=self.starts.remove(&tag){
                        let elapsed=start.elapsed().as_secs();
                        let prev=self.cfg.preferences.get(&tag).and_then(|v|v["seconds"].as_u64()).unwrap_or(0);
                        let ts=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
                        self.cfg.preferences.insert(tag.clone(),json!({"seconds":prev+elapsed,"time":ts}));
                        if let Err(e)=self.cfg.save(&self.root){events.push(json!(["error","save",e.to_string()]))}
                    }
                    match result{
                        Ok(v) if tag=="skin"=>{
                            if self.online.as_ref().is_some_and(|s|v[0]==s.uuid){
                                self.online_skin=(v[1].as_str().unwrap_or_default().into(),v[2]==true);
                            }
                            json!(["ok",tag,"Skin Minecraft mis à jour. Relance le jeu."])
                        }
                        Ok(v)=>json!(["ok",tag,v]),
                        Err(e)=>json!(["error",tag,format!("{e:#}")]),
                    }
                }
            };events.push(entry);
        }
        Ok(Value::Array(events))
    }

    fn accounts(&self)->Result<Value>{
        let mut list=vec![];
        for (index,name) in self.cfg.players.iter().enumerate(){
            let id=Session::offline(name)?.uuid;
            let skin=self.cfg.skins.get(name).map(|s|s.strip_suffix(".png").unwrap_or(s)).unwrap_or("");
            let slim=self.cfg.preferences.get(&format!("slim:{name}"))==Some(&Value::Bool(true));
            list.push(json!({"internalId":id,"displayName":name,"profileName":name,"offlineUuid":id,
                "kind":"Offline","isDefault":!self.use_online && index==self.cfg.active,
                "skinKey":skin,"skinVariant":if slim{"slim"}else{"classic"},"hasSkin":!skin.is_empty()}));
        }
        if let Some(session)=&self.online{
            list.push(json!({"internalId":session.uuid,"displayName":session.name,"profileName":session.name,
                "offlineUuid":session.uuid,"kind":"Microsoft","isDefault":self.use_online,"skinKey":self.online_skin.0,"skinVariant":if self.online_skin.1{"slim"}else{"classic"},"hasSkin":!self.online_skin.0.is_empty()}));
        }
        Ok(Value::Array(list))
    }
    fn account_index(&self,id:&str)->Result<usize>{
        self.cfg.players.iter().position(|n|Session::offline(n).is_ok_and(|s|s.uuid==id)).context("Profil introuvable")
    }
    fn skin(&mut self,name:&str,key:&str,variant:&str)->Result<()>{
        if key.is_empty(){
            self.cfg.skins.remove(name);
        }else{
            let data=crate::skin::png(&self.root,key,variant=="slim")?;
            let session=Session::offline(name)?;
            for inst in &self.instances{let _=crate::skin::refresh(&inst.game(),&session,&data);}
            self.cfg.skins.insert(name.into(),format!("{key}.png"));
        }
        self.cfg.preferences.insert(format!("slim:{name}"),json!(variant=="slim"));
        Ok(())
    }

    fn library(&mut self)->Result<Value>{
        self.instances=Instance::list(&self.root)?;
        let mut list=vec![];
        for i in &self.instances{
            let cfg=fs::read_to_string(i.dir.join("instance.cfg")).unwrap_or_default();
            let stat=self.cfg.preferences.get(&format!("game:{}",i.id()));
            let total=setting(&cfg,"totalTimePlayed").and_then(|v|v.parse::<u64>().ok()).unwrap_or(0);
            let last=setting(&cfg,"lastLaunchTime").and_then(|v|v.parse::<u64>().ok()).unwrap_or(0);
            let mods=fs::read_dir(i.game().join("mods")).into_iter().flatten().flatten().filter(|e|{
                let name=e.file_name().to_string_lossy().to_lowercase();
                [".jar",".jar.disabled",".litemod"].iter().any(|s|name.ends_with(s))
            }).count();
            let label=if i.loader=="Vanilla"{format!("{} Minecraft",i.version)}else{
                format!("{} · {} {}",i.version,i.loader,i.loader_version).trim_end().to_owned()
            };
            list.push(json!({"id":i.id(),"name":i.name,"packCover":pack_cover(&i.dir),"iconKey":setting(&cfg,"iconKey").unwrap_or("default"),
                "mcVersion":label,"group":setting(&cfg,"Group").unwrap_or(""),
                "mods":mods,"totalPlayed":total+stat.and_then(|s|s["seconds"].as_u64()).unwrap_or(0),
                "lastPlayed":stat.and_then(|s|s["time"].as_u64()).unwrap_or(last),
                "javaPath":i.java,"ram":i.ram,"gameDir":i.game(),"dir":i.dir,"loader":i.loader,"version":i.version}));
        }
        Ok(Value::Array(list))
    }

    fn request(&mut self,a:Value)->Result<Value>{
        let op=a[0].as_str().context("Action absente")?;
        let id=a[1].as_str().unwrap_or_default();
        let arg=a[2].as_str().unwrap_or_default();
        let mut save_cfg=false;
        match op{
            "poll"=>return self.poll(),
            "accounts"=>return self.accounts(),
            "instances"=>return self.library(),
            "projects"=>{
                let query=a[2].clone();
                self.spawn(id.to_owned(),move|job|crate::projects::search(job,&query))?
            }
            "installProject"=>{
                let query=a[2].clone();
                let inst=if query["pack"]==true {None}else{
                    ensure!(!self.active.contains_key(&format!("game:{id}")),"Ferme cette instance avant l’installation.");
                    Some(self.instances.iter().find(|i|i.id()==id).context("Instance inconnue")?.clone())
                };
                self.spawn(format!("install:{id}"),move|job|crate::projects::install(job,&query,inst))?
            }
            "version"=>return Ok(json!(env!("CARGO_PKG_VERSION"))),
            "packIcon"=>{
                let name=a[3].as_str().unwrap_or_default();
                let icon=self.instances.iter().find(|i|i.id()==id)
                    .map(|i|crate::editor::preview(i,arg,name));
                return Ok(json!(icon))
            }
            "get"=>return Ok(match id{
                "JavaPath"=>json!(self.cfg.java),
                "MaxMemAlloc"=>json!(self.cfg.memory),
                _=>self.cfg.preferences.get(id).cloned().unwrap_or_else(||a[2].clone())
            }),
            "set"=>{
                match id{
                    "JavaPath"=>self.cfg.java=arg.to_owned(),
                    "MaxMemAlloc"=>self.cfg.memory=a[2].as_u64().context("Mémoire invalide")?.clamp(512,65536) as u32,
                    _=>{self.cfg.preferences.insert(id.to_owned(),a[2].clone());}
                }
                save_cfg=true
            }
            "add"=>{
                let name=id.trim();
                ensure!(!self.cfg.players.iter().any(|p|p.eq_ignore_ascii_case(name)),"Ce profil existe déjà.");
                let old=self.cfg.active;
                self.cfg.add(name)?;
                self.cfg.active=old;
                self.skin(name,arg,a[3].as_str().unwrap_or_default())?;
                save_cfg=true
            }
            "select"|"rename"|"remove"|"skin"=>{
                if self.online.as_ref().is_some_and(|s|s.uuid==id){
                    match op{
                        "remove"=>{self.online=None;self.use_online=false;}
                        "select"=>self.use_online=true,
                        "skin"=>{
                            let session=self.online.clone().unwrap();
                            let key=arg.to_owned();
                            let slim=a[3]=="slim";
                            self.spawn("skin".into(),move|job|{
                                crate::skin::upload(job,&session,&key,slim)?;
                                Ok(json!([session.uuid,key,slim]))
                            })?;
                        }
                        _=>bail!("Cette action est réservée aux profils locaux."),
                    }
                }else{
                    let n=self.account_index(id)?;
                    let name=self.cfg.players[n].clone();
                    match op{
                        "select"=>{self.cfg.active=n;self.use_online=false}
                        "remove"=>{
                            self.cfg.players.remove(n);
                            self.skin(&name,"","")?;
                            if n<self.cfg.active || self.cfg.active>=self.cfg.players.len(){self.cfg.active=self.cfg.active.saturating_sub(1)}
                            if self.cfg.players.is_empty(){self.use_online=self.online.is_some()}
                        }
                        "rename"=>{
                            let new=arg.trim();
                            ensure!(valid_name(new),"Pseudo invalide");
                            ensure!(!self.cfg.players.iter().enumerate().any(|(i,p)|i!=n && p.eq_ignore_ascii_case(new)),"Pseudo déjà utilisé");
                            self.cfg.players[n]=new.into();
                            if let Some(s)=self.cfg.skins.remove(&name){self.cfg.skins.insert(new.into(),s);}
                            if let Some(s)=self.cfg.preferences.remove(&format!("slim:{name}")){self.cfg.preferences.insert(format!("slim:{new}"),s);}
                        }
                        _=>self.skin(&name,arg,a[3].as_str().unwrap_or_default())?,
                    }
                    save_cfg=true
                }
            }
            "login"=>{
                let tx=self.tx.clone();
                self.spawn("login".into(),move|job|{
                    let session=account::microsoft(job,|link,code|{let _=tx.send(Event::Code(link,code));})?;
                    job.check()?;
                    let _=tx.send(Event::Login(session));Ok(Value::Null)
                })?;
            }
            "cancel"=>{if let Some(token)=self.active.get(id){token.store(true,Ordering::Relaxed);}}
            "java"=>{
                let n=a[1].as_u64().context("Version Java manquante")? as u32;
                return Ok(json!(java::managed(&self.root,n)))
            }
            "install"=>{
                let n=a[1].as_u64().context("Version Java manquante")? as u32;
                self.spawn(format!("java:{n}"),move|job|{
                    java::install(job,n,true)?;Ok(json!(format!("Java {n} installé.")))
                })?
            }
            "catalogue"=>{
                let refresh=a[1].as_bool().unwrap_or(false);
                self.spawn("catalogue".into(),move|job|{
                    let list=catalog::catalogue(job,refresh)?;
                    Ok(Value::Array(list.versions.iter().map(|v|json!({"id":v.id,"type":v.kind,"date":v.date})).collect()))
                })?
            }
            "filter"=>{
                let uid=match id{"Forge"=>"net.minecraftforge","NeoForge"=>"net.neoforged",_=>return Ok(json!(true))};
                self.spawn(format!("filter:{id}"),move|job|{
                    let data:Value=job.cached(&format!("https://meta.prismlauncher.org/v1/{uid}/index.json"),
                        &job.root.join("meta/berserk-loaders").join(uid).join("index.json"),false)?;
                    let versions:BTreeSet<_>=data["versions"].as_array().into_iter().flatten()
                        .flat_map(|v|v["requires"].as_array().into_iter().flatten()).filter(|v|v["uid"]=="net.minecraft")
                        .filter_map(|v|v["equals"].as_str()).collect();
                    Ok(json!(versions))
                })?
            }
            "create"=>{
                let loader=match a[3].as_str(){None|Some(""|"Aucun")=>"Vanilla",Some(v)=>v};
                Instance::create(&self.root,id,arg,loader,"")?;
            }
            "import"=>{
                let file=PathBuf::from(id);
                self.spawn("import".into(),move|job|{
                    let inst=Instance::import(&job.root,&file)?;
                    Ok(json!(format!("« {} » importée.",inst.name)))
                })?
            }
            _=>{
                let inst=self.instances.iter().find(|i|i.id()==id).context("Instance inconnue")?.clone();
                let tag=format!("game:{id}");
                ensure!(!self.active.contains_key(&tag) && !self.active.contains_key(&format!("install:{id}")),"L’instance est en cours d’utilisation.");
                match op{
                    "launch"=>{
                        ensure!(!self.use_online || !self.active.contains_key("skin"),"Attends la fin du changement de skin.");
                        let session=if self.use_online{self.online.clone().context("Connexion requise")?}
                            else{Session::offline(self.cfg.players.get(self.cfg.active).context("Choisis un profil.")?)?};
                        let cfg=self.cfg.clone();
                        self.spawn(tag,move|job|Ok(json!(launch::run(job,&inst,&cfg,&session,Action::Play)?)))?
                    }
                    "choices"=>{
                        let uid=arg.to_owned();
                        self.spawn(format!("choices:{id}:{uid}"),move|job|Ok(json!(crate::editor::choices(job,&uid,&inst.version)?)))?
                    }
                    "runtime"=>crate::editor::runtime(&inst,arg,a[3].as_str().unwrap_or(""))?,
                    "component"=>crate::editor::change(&inst,arg,a[3].as_str().context("Composant manquant")?,a[4].as_str().unwrap_or_default())?,
                    "prepare"=>{
                        let cfg=self.cfg.clone();
                        self.spawn(tag,move|job|Ok(json!(launch::run(job,&inst,&cfg,&Session::offline("BerserkMC")?,Action::Prepare)?)))?
                    }
                    "edit"=>inst.rename(arg)?,
                    "archive"=>inst.archive(&self.root)?,
                    "export"=>{
                        let dst=PathBuf::from(arg);
                        self.spawn("export".into(),move|_|{inst.export(&dst)?;Ok(json!("Export terminé."))})?
                    }
                    "duplicate"=>self.spawn("duplicate".into(),move|job|{
                        let tmp=tempfile::tempdir_in(&job.root)?;
                        let zip=tmp.path().join("copie.zip");
                        inst.export(&zip)?;
                        let copy=Instance::import(&job.root,&zip)?;
                        copy.rename(&format!("{} · copie",inst.name))?;
                        Ok(json!("Instance dupliquée."))
                    })?,
                    "notes"=>save(&inst.dir.join("notes.txt"),arg.as_bytes())?,
                    _=>bail!("Action inconnue : {op}"),
                }
            }
        }
        if save_cfg{self.cfg.save(&self.root)?}
        Ok(json!(true))
    }
}

#[test]
fn offline_skin_survives_reopening() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir(root.join("skins"))?;
    fs::write(root.join("skins/Custom.png"), crate::skin::png(root, "Alex", true)?)?;
    let mut app = Bridge::new(root.into(), Settings::default(), vec![]);
    app.request(json!(["add", "First", "Steve", "classic"]))?;
    app.request(json!(["add", "Second", "Custom", "classic"]))?;
    let id = Session::offline("Second")?.uuid;
    app.request(json!(["select", id]))?;
    app.request(json!(["skin", id, "Custom", "slim"]))?;
    assert!(app.request(json!(["skin", id, "Missing", "classic"])).is_err());
    let saved = Bridge::new(root.into(), Settings::read(root)?, vec![]).accounts()?;
    assert_eq!(saved, app.accounts()?);
    assert_eq!(saved[0]["skinKey"], "Steve");
    assert_eq!(saved[1]["isDefault"], true);
    assert_eq!(saved[1]["skinKey"], "Custom");
    assert_eq!(saved[1]["skinVariant"], "slim");
    Ok(())
}
