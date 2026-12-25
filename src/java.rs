use crate::net::{Job,Remote};
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use std::{collections::HashSet,env,fs::{self,File},path::{Path,PathBuf},process::Command};

pub fn command(program: impl AsRef<std::ffi::OsStr>)->Command{
    let mut cmd=Command::new(program);
    cmd.env_remove("BERSERK_GITHUB_TOKEN");
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.env_remove("JAVA_TOOL_OPTIONS").env_remove("_JAVA_OPTIONS").env_remove("JDK_JAVA_OPTIONS");
    cmd
}
fn binary()->&'static str { if cfg!(windows){"java.exe"}else{"java"} }

pub fn required(id:&str, metadata:Option<u64>)->u32 {
    if id.starts_with("26.") {return 25}
    if let Some(n)=metadata {return n as u32}
    let mut parts=id.split('.').skip(1).map(|p|p.parse::<u32>().unwrap_or(0));
    match (parts.next().unwrap_or(0),parts.next().unwrap_or(0)) {
        (21..,_)|(20,5..)=>21,
        (18..,_)=>17,
        (17,_)=>16,
        _=>8,
    }
}

fn parse_version(out:&str)->Result<u32>{
    let ver=out.lines().find_map(|s| s.trim().strip_prefix("java.version = "))
        .or_else(||out.split("version \"").nth(1))
        .context("Version de Java introuvable")?;
    Ok(ver.strip_prefix("1.").unwrap_or(ver).split(|c:char|!c.is_ascii_digit()).next().unwrap_or_default().parse()?)
}

pub fn probe(path:&Path)->Result<u32>{
    ensure!(path.is_file(),"Exécutable absent : {}",path.display());
    let filename=path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    ensure!(cfg!(windows) || !filename.ends_with(".exe"),"Ce Java est destiné à Windows");
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        ensure!(path.metadata()?.permissions().mode() & 0o111 != 0, "Fichier Java non exécutable");
    }
    let out=command(path).args(["-XshowSettings:properties","-version"]).output()?;
    ensure!(out.status.success(),"Java ne démarre pas ({})",path.display());
    parse_version(&format!("{}\n{}",String::from_utf8_lossy(&out.stderr),String::from_utf8_lossy(&out.stdout)))
}

fn java_in(dir:&Path)->Option<PathBuf>{
    let direct=dir.join("bin").join(binary());
    if direct.is_file(){return Some(direct)}
    let mac=dir.join("Contents/Home/bin/java");
    if cfg!(target_os="macos") && mac.is_file(){return Some(mac)}
    None
}

pub fn managed(root:&Path,major:u32)->Option<PathBuf> {
    let dir=crate::storage::java_dir(root).join(format!("temurin-{major}"));
    java_in(&dir).or_else(||fs::read_dir(dir).ok()?.flatten().find_map(|e|java_in(&e.path())))
}

fn system_candidates()->Vec<PathBuf>{
    let mut paths=Vec::new();
    if let Some(home)=env::var_os("JAVA_HOME").filter(|p|!p.is_empty()){
        paths.push(PathBuf::from(home).join("bin").join(binary()));
    }
    if let Some(path)=env::var_os("PATH"){
        for dir in env::split_paths(&path).filter(|p|p.is_absolute()) {
            if cfg!(target_os="macos") && dir==Path::new("/usr/bin"){continue}
            paths.push(dir.join(binary()));
        }
    }
    let mut dirs=Vec::<PathBuf>::new();
    if cfg!(windows){
        for pf in ["ProgramFiles","ProgramW6432","LOCALAPPDATA"].into_iter().filter_map(env::var_os) {
            for name in ["Eclipse Adoptium","Java","Microsoft","Zulu","Amazon Corretto","Programs/Eclipse Adoptium"]{
                dirs.push(Path::new(&pf).join(name));
            }
        }
    } else if cfg!(target_os="macos") {
        dirs.push("/Library/Java/JavaVirtualMachines".into());
        if let Some(home)=env::var_os("HOME"){dirs.push(PathBuf::from(home).join("Library/Java/JavaVirtualMachines"))}
        for prefix in ["/opt/homebrew/opt","/usr/local/opt"]{
            for version in ["openjdk","openjdk@25","openjdk@21","openjdk@17","openjdk@8"]{
                paths.push(Path::new(prefix).join(version).join("bin/java"));
            }
        }
    } else {
        dirs.extend(["/usr/lib/jvm","/usr/lib64/jvm","/usr/java","/opt/jdk","/opt/jdks"].map(PathBuf::from));
    }
    for dir in dirs{
        if let Ok(entries)=fs::read_dir(dir){
            paths.extend(entries.flatten().filter_map(|e|java_in(&e.path())));
        }
    }
    paths
}

fn compatible(found:u32,needed:u32)->bool{
    found==needed || (needed==16 && found==17)
}

pub fn resolve(job:&Job,explicit:&str,required:u32)->Result<PathBuf>{
    if !explicit.trim().is_empty() {
        let path=Path::new(explicit.trim().trim_matches('"'));
        let abs=if path.is_absolute(){path.to_owned()}else{job.root.join(path)};
        let version=probe(&abs).with_context(||format!("Chemin Java incorrect : {}. Corrige-le ou vide le champ pour passer en mode automatique.",abs.display()))?;
        ensure!(if required==25 {version==25} else {version>=required},
            "Java {version} est configuré. Cette version de Minecraft nécessite Java {required}. Corrige le chemin ou vide le champ pour le mode automatique.");
        return Ok(abs)
    }
    let wanted=if required==16 {17} else {required};
    job.tell(format!("Recherche de Java {wanted}…"));
    let mut seen=HashSet::new();
    let installed=managed(&job.root,wanted);
    for path in installed.into_iter().chain(system_candidates()){
        job.check()?;
        if !path.is_file() || !seen.insert(path.canonicalize().unwrap_or_else(|_|path.clone())) {continue}
        if probe(&path).is_ok_and(|v|compatible(v,required)){return Ok(path)}
    }
    install(job,wanted,false)
}

pub fn install(job:&Job,major:u32,force:bool)->Result<PathBuf>{
    if let Some(path)=managed(&job.root,major) {
        if !force && probe(&path).ok()==Some(major){return Ok(path)}
    }
    let os=match env::consts::OS {"macos"=>"mac","windows"=>"windows","linux"=>"linux",_=>bail!("Système non reconnu")};
    let arch=match env::consts::ARCH {"aarch64"=>"aarch64","x86_64"=>"x64",_=>bail!("Processeur non pris en charge")};
    job.tell(format!("Téléchargement de Temurin {major} · {os} {arch}"));
    let url=format!("https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={arch}&image_type=jdk&os={os}&vendor=eclipse");
    let list:Value=job.json(&url)?;
    let package=&list[0]["binary"]["package"];
    let remote=Remote {
        url:package["link"].as_str().context("Aucune archive Temurin disponible pour cette plateforme")?.into(),
        sha1:package["checksum"].as_str().context("Empreinte Temurin absente")?.into(),
        size:package["size"].as_u64().unwrap_or(0), path:String::new(),
    };
    ensure!(remote.sha1.len()==64 && remote.url.starts_with("https://github.com/adoptium/"),"Archive Temurin non reconnue");
    let root=crate::storage::java_dir(&job.root);
    fs::create_dir_all(&root)?;
    let stage=tempfile::Builder::new().prefix("installation-").tempdir_in(&root)?;
    let archive=stage.path().join(if cfg!(windows){"Temurin.zip"}else{"Temurin.tar.gz"});
    job.file(&remote,&archive)?;
    job.tell(format!("Installation de Java {major}…"));
    let unpack=stage.path().join("jdk");
    fs::create_dir(&unpack)?;
    let f=File::open(archive)?;
    if cfg!(windows){
        zip::ZipArchive::new(f)?.extract(&unpack)?;
    }else{
        tar::Archive::new(flate2::read::GzDecoder::new(f)).unpack(&unpack)?;
    }
    let path=fs::read_dir(&unpack)?.flatten().find_map(|e|java_in(&e.path())).context("Java absent de l’archive")?;
    ensure!(probe(&path)?==major,"Le Java fourni ne correspond pas à la version requise");
    job.check()?;
    let dst=root.join(format!("temurin-{major}"));
    let backup=stage.path().join("ancien");
    if dst.exists(){fs::rename(&dst,&backup).context("Ferme les instances qui utilisent cette installation Java")?}
    if let Err(e)=fs::rename(&unpack,&dst){
        if backup.exists() && fs::rename(&backup,&dst).is_err(){
            let kept=stage.keep();
            bail!("Impossible de restaurer Java, sauvegarde conservée dans {}",kept.display())
        }
        return Err(e.into())
    }
    Ok(dst.join(path.strip_prefix(&unpack)?))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn versions(){
        assert_eq!(parse_version("openjdk version \"25.0.2\"").unwrap(),25);
        assert_eq!(parse_version("  java.version = 1.8.0_342").unwrap(),8);
        for id in ["26.1","26.2.1","26.3-snapshot-1"]{assert_eq!(required(id,Some(21)),25)}
        assert_eq!(required("1.20.4",None),17);
        assert_eq!(required("1.20.5",None),21);
        assert_eq!(required("1.16.5",None),8);
    }
    #[test] fn explicit_never_falls_back(){
        let root=tempfile::tempdir().unwrap();
        let job=Job::new(root.path().to_owned(),|_,_|panic!("recherche automatique interdite")).unwrap();
        assert!(resolve(&job,"absent/bin/java",25).unwrap_err().to_string().contains("Chemin Java"));
        assert!(!root.path().join("java").exists());
    }
}
