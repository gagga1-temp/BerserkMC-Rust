#![cfg_attr(all(windows,not(debug_assertions)), windows_subsystem="windows")]
mod update;
mod account;
mod catalog;
mod files;
#[cfg(any(feature="gui",test))]
mod editor;
mod forge;
mod java;
mod launch;
mod net;
#[cfg(any(feature="gui",test))]
mod projects;
mod storage;
mod state;
mod skin;
#[cfg(feature="gui")]
mod ui;
use anyhow::{bail,Context,Result};
use std::{env,fs,path::PathBuf};
use account::Session;
use state::{Instance,Settings};

fn start()->Result<()>{
    let mut args=env::args_os().skip(1).peekable();
    let dir=if args.peek().is_some_and(|s|s=="--dir" || s=="-d"){
        args.next();
        Some(PathBuf::from(args.next().context("Précise un dossier après --dir")?))
    }else{None};
    let args:Vec<_>=args.map(|v|v.to_string_lossy().into_owned()).collect();
    let action=args.first().map(String::as_str).unwrap_or("");
    if action == "--version" {
        println!("BerserkMC Rust {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if action=="--update" {return update::run()}
    #[cfg(feature="gui")]
    if action.is_empty() {
        match update::apply() {
            Ok(true)=>return Ok(()),
            Err(e)=>eprintln!("Mise à jour différée : {e}"),
            _=>{}
        }
    }
    if action=="--help" {
        println!("BerserkMC [--dir DOSSIER] [--version | --list | --versions | --create NOM VERSION [Vanilla|Fabric|Quilt|Forge|NeoForge] [VERSION_CHARGEUR] | --prepare ID | --verify ID | --launch ID [PSEUDO] | --java VERSION]");
        return Ok(())
    }
    let root=if let Some(dir)=dir{std::path::absolute(dir)?}else{storage::default_root()?};
    fs::create_dir_all(&root)?;
    let cfg=Settings::read(&root)?;
    let instances=Instance::list(&root)?;
    #[cfg(feature="gui")]
    if action.is_empty(){return ui::run(root,cfg,instances)}
    let job=net::Job::new(root.clone(),|msg,_|eprintln!("{msg}"))?;
    let arg=|i:usize|args.get(i).map(String::as_str).context("Argument manquant. Aide : --help");
    match action{
        "--list"=>for i in instances{println!("{}\t{}\t{}\t{}",i.id(),i.name,i.version,i.loader)},
        "--versions"=>for v in catalog::catalogue(&job,true)?.versions{println!("{}\t{}",v.id,v.kind)},
        "--create"=>{
            let instance=Instance::create(&root,arg(1)?,arg(2)?,arg(3).unwrap_or("Vanilla"),arg(4).unwrap_or(""))?;
            println!("{}",instance.id())
        }
        "--java"=>{let major=arg(1)?.parse()?;println!("{}",java::resolve(&job,&cfg.java,major)?.display())}
        "--prepare"|"--launch"|"--verify"=>{
            let id=arg(1)?;
            let inst=instances.iter().find(|i|i.id()==id).context("Instance inconnue. Utilise --list.")?;
            let mode=match action{"--prepare"=>launch::Action::Prepare,"--verify"=>launch::Action::Verify,_=>launch::Action::Play};
            let fallback=if action=="--launch"{""}else{"BerserkMC"};
            let name=arg(2).unwrap_or_else(|_|cfg.players.get(cfg.active).map(String::as_str).unwrap_or(fallback));
            println!("{}",launch::run(&job,inst,&cfg,&Session::offline(name)?,mode)?);
        }
        _=>bail!("Option inconnue. Aide : --help"),
    }
    Ok(())
}
fn main(){
    if let Err(e)=start(){
        eprintln!("{e:#}");
        #[cfg(feature="gui")]
        if env::args_os().len()==1 {ui::error(&format!("{e:#}"));}
        std::process::exit(1)
    }
}
