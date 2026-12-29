use crate::{account::{Session,CLIENT_ID},catalog,files::{self,HOST},java,net::{Job,Remote,key},state::{Instance,Settings}};
use anyhow::{bail,ensure,Context,Result};
use serde_json::Value;
use std::{collections::HashMap,env,fs::{self,File},path::Path,process::{Command,Stdio},time::{Duration,Instant}};

fn args(group:&Value)->Vec<String>{
    let mut result=Vec::new();
    for item in group.as_array().into_iter().flatten(){
        if !HOST.allows(item){continue}
        let value=if item.is_object(){&item["value"]}else{item};
        if let Some(s)=value.as_str(){result.push(s.into())}
        else if let Some(list)=value.as_array(){result.extend(list.iter().filter_map(Value::as_str).map(str::to_string))}
    }
    result
}

fn substitute(text:&str,values:&HashMap<&str,String>)->Result<String>{
    let mut out=String::new();
    let mut rest=text;
    while let Some((head,tail))=rest.split_once("\u{24}{"){
        out.push_str(head);
        let (key,after)=tail.split_once('}').context("Argument de lancement incorrect")?;
        out.push_str(values.get(key).with_context(||format!("Argument inconnu : {key}"))?);
        rest=after;
    }
    out.push_str(rest);
    Ok(out)
}

fn path(p:&Path)->String{p.to_string_lossy().into_owned()}

pub enum Action{Prepare,Verify,Play}

pub fn run(job:&Job,inst:&Instance,cfg:&Settings,session:&Session,action:Action)->Result<String>{
    if let Some(problem)=&inst.problem{bail!("{problem}")}
    job.tell(format!("Préparation de Minecraft {}…",inst.version));
    let meta=catalog::minecraft(job,&inst.version)?;
    let needed=java::required(&inst.version,meta["javaVersion"]["majorVersion"].as_u64());
    let explicit=if cfg.java.trim().is_empty(){&inst.java}else{&cfg.java};
    let java=java::resolve(job,explicit,needed)?;
    job.tell(format!("Java sélectionné · {}",java.display()));
    let game=inst.game();
    fs::create_dir_all(&game)?;
    let loader=catalog::loader(job,inst)?;
    let mut libs=files::libraries(job,&meta,&loader,&inst.dir,&game,session.expires.is_none())?;
    let legacy=loader["+traits"].as_array().is_some_and(|v|v.iter().any(|t|t=="legacyFML"));
    if legacy{
        let helper=libs.natives.path().join("NewLaunch.jar");
        fs::write(&helper,include_bytes!("../assets/NewLaunch.jar"))?;
        libs.classpath.insert(0,helper);
    }
    let virtual_dir=files::assets(job,&meta,&game)?;
    job.check()?;
    let native_dir=path(libs.natives.path());
    let classpath=env::join_paths(&libs.classpath).context("Séparateur de classpath présent dans un chemin")?
        .into_string().map_err(|_|anyhow::anyhow!("Chemin illisible"))?;
    let values=HashMap::from([
        ("auth_player_name",session.name.clone()),("auth_uuid",session.uuid.clone()),
        ("auth_access_token",session.token.clone()),("auth_xuid",session.xuid.clone()),
        ("auth_session",if session.expires.is_some(){format!("token:{}:{}",session.token,session.uuid)}else{"-".into()}),
        ("clientid",CLIENT_ID.into()),("user_properties","{}".into()),
        ("user_type",if session.expires.is_some(){"msa"}else{"legacy"}.into()),
        ("version_name",inst.version.clone()),("version_type",meta["type"].as_str().unwrap_or("release").into()),
        ("game_directory",path(&game)),("assets_root",path(&job.root.join("assets"))),
        ("assets_index_name",meta["assetIndex"]["id"].as_str().unwrap_or_default().into()),
        ("game_assets",path(&virtual_dir)),("natives_directory",native_dir.clone()),
        ("library_directory",path(&job.root.join("libraries"))),("classpath",classpath),
        ("classpath_separator",if cfg!(windows){";"}else{":"}.into()),
        ("launcher_name","BerserkMC".into()),("launcher_version",env!("CARGO_PKG_VERSION").into()),
        ("profile_name",inst.name.clone()),
    ]);
    let mut jvm=args(&meta["arguments"]["jvm"]);
    if jvm.is_empty(){
        if cfg!(target_os="macos"){jvm.push("-XstartOnFirstThread".into())}
        jvm.extend(["-Djava.library.path=\u{24}{natives_directory}","-cp","\u{24}{classpath}"].map(String::from));
    }
    if let Some(installer)=&libs.installer{
        jvm.push(format!("-Dforgewrapper.librariesDir={}",job.root.join("libraries").display()));
        jvm.push(format!("-Dforgewrapper.minecraft={}",libs.client.display()));
        jvm.push(format!("-Dforgewrapper.installer={}",installer.display()));
    }
    let logging=&meta["logging"]["client"];
    if let Some(id)=logging["file"]["id"].as_str(){
        let log=job.root.join("assets/log_configs").join(key(id)?);
        let remote:Remote=serde_json::from_value(logging["file"].clone())?;
        job.file(&remote,&log)?;
        jvm.push(format!("-Dlog4j.configurationFile={}",log.display()));
    }
    jvm.extend(args(&loader["arguments"]["jvm"]));
    let max=inst.ram.unwrap_or(cfg.memory).clamp(512,65536);
    jvm.push(format!("-Xmx{max}M"));
    jvm.push("-Dlog4j2.formatMsgNoLookups=true".into());
    let mut game_args=if let Some(line)=loader["minecraftArguments"].as_str().or_else(||meta["minecraftArguments"].as_str()){
        line.split_whitespace().map(str::to_owned).collect()
    }else{args(&meta["arguments"]["game"])};
    game_args.extend(args(&loader["arguments"]["game"]));
    for tweak in loader["+tweakers"].as_array().into_iter().flatten().filter_map(Value::as_str){
        game_args.extend(["--tweakClass".into(),tweak.into()]);
    }
    if let Some(maximized)=cfg.preferences.get("LaunchMaximized").and_then(Value::as_bool){
        if maximized {
            game_args.push("--fullscreen".into());
        } else if let (Some(w),Some(h))=(cfg.preferences.get("MinecraftWinWidth").and_then(Value::as_u64),cfg.preferences.get("MinecraftWinHeight").and_then(Value::as_u64)) {
            game_args.extend(["--width".into(),w.to_string(),"--height".into(),h.to_string()]);
        }
    }
    let main=if legacy{"org.berserkmc.EntryPoint"}else{loader["mainClass"].as_str().or_else(||meta["mainClass"].as_str()).context("Classe de démarrage absente")?};
    let mut cmd=java::command(&java);
    cmd.current_dir(&game);
    if matches!(action,Action::Verify){
        ensure!(java::probe(&java)?>=9,"Le contrôle JVM nécessite Java 9 ou ultérieur");
        cmd.arg("--dry-run");
    }
    for a in jvm{cmd.arg(substitute(&a,&values)?);}
    cmd.arg(main);
    let mut input=None;
    if legacy {
        let session_id=&values["auth_session"];
        let w=cfg.preferences.get("MinecraftWinWidth").and_then(Value::as_u64).unwrap_or(854);
        let h=cfg.preferences.get("MinecraftWinHeight").and_then(Value::as_u64).unwrap_or(480);
        let size=if cfg.preferences.get("LaunchMaximized")==Some(&Value::Bool(true)){"max".into()}else{format!("{w}x{h}")};
        ensure!(!session_id.contains(['\n','\r']) && !session.name.contains(['\n','\r']) && !native_dir.contains(['\n','\r']),"Paramètre de lancement invalide");
        input=Some(format!("launcher onesix\ntraits legacyLaunch\ncp minecraft.jar\nnatives {native_dir}\nuserName {}\nsessionId {session_id}\nwindowParams {size}\nlaunch\n",session.name));
    }else{
        for a in game_args{cmd.arg(substitute(&a,&values)?);}
    }
    if matches!(action,Action::Prepare){return Ok(format!("{} est prête · {}",inst.name,java.display()))}
    if let Some(expiry)=session.expires{ensure!(Instant::now()<expiry,"Session expirée. Reconnecte ton compte Microsoft.")}
    job.check()?;
    if matches!(action,Action::Play){
        // Le skin local est facultatif et ne doit pas bloquer le démarrage.
        let _ = crate::skin::apply(&job.root,&game,&libs.client,&inst.version,cfg,session);
    }
    let log=inst.dir.join("berserk.log");
    let file=File::create(&log)?;
    cmd.stdin(if input.is_some(){Stdio::piped()}else{Stdio::null()}).stdout(Stdio::from(file.try_clone()?)).stderr(Stdio::from(file));
    let verify=matches!(action,Action::Verify);
    let status=run_child(job,cmd,input,if verify {"Contrôle de la JVM…"}else{"Jeu en cours"})?;
    ensure!(status.success(),"Minecraft s’est arrêté ({status}). Journal : {}",log.display());
    Ok(if verify{format!("JVM vérifiée · {main} · {}",java.display())}else{"Partie terminée".into()})
}

fn run_child(job:&Job,mut cmd:Command,input:Option<String>,status:&str)->Result<std::process::ExitStatus>{
    let mut child=cmd.spawn().context("Démarrage de Java impossible")?;
    if let (Some(mut pipe),Some(text))=(child.stdin.take(),input){
        use std::io::Write;
        if let Err(e)=pipe.write_all(text.as_bytes()){
            let _=child.kill();
            let _=child.wait();
            return Err(e.into())
        }
    }
    job.tell(status);
    loop{
        if let Some(exit)=child.try_wait()?{return Ok(exit)}
        if job.check().is_err(){
            child.kill()?;
            child.wait()?;
            bail!("Jeu arrêté")
        }
        std::thread::sleep(Duration::from_millis(300))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn arguments(){
        let map=HashMap::from([("game_directory","C:/Dossier avec espaces/été".into())]);
        assert_eq!(substitute("-Dpath=\u{24}{game_directory}",&map).unwrap(),"-Dpath=C:/Dossier avec espaces/été");
        assert!(substitute("\u{24}{absent}",&map).is_err());
        let v=serde_json::json!(["hello",{"rules":[{"action":"allow","features":{"is_demo_user":true}}],"value":"--demo"},{"value":["a","b"]}]);
        assert_eq!(args(&v),["hello","a","b"])
    }
}
