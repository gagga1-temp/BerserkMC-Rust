use anyhow::{bail, ensure, Context, Result};
use reqwest::blocking::Client;
use serde::{de::DeserializeOwned, Deserialize};
use sha1::{Digest, Sha1};
use sha2::Sha256;
use std::{
    fs::{self, File}, io::{self, BufReader, Read, Write},
    path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool,AtomicUsize,Ordering}},
    thread, time::Duration,
};
use tempfile::NamedTempFile;

#[derive(Clone)]
pub struct Job {
    pub client: Client,
    pub root: PathBuf,
    pub cancel: Arc<AtomicBool>,
    pub report: Arc<dyn Fn(String, f32) + Send + Sync>,
}

pub fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("Dossier manquant")?;
    fs::create_dir_all(dir)?;
    let mut tmp = NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.persist(path).with_context(|| format!("Écriture de {}",path.display()))?;
    Ok(())
}

pub fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_reader(BufReader::new(File::open(path)
        .with_context(|| format!("Ouverture de {}",path.display()))?))
        .with_context(||format!("JSON invalide dans {}",path.display()))
}

pub fn key(s: &str) -> Result<&str> {
    ensure!(!s.is_empty() && s.len() <= 150 && !s.starts_with('.') && !s.ends_with('.') &&
        s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.+".contains(&c)), "Identifiant incorrect : {s}");
    Ok(s)
}

pub fn relative(s: &str) -> Result<&str> {
    ensure!(!s.is_empty() && !s.contains(['\\',':','\0']) &&
        s.split('/').all(|c| !matches!(c,""|"."|"..") && !c.ends_with(['.',' '])),
        "Chemin non autorisé : {s}");
    Ok(s)
}

#[derive(Clone, Debug, Deserialize)]
pub struct Remote {
    pub url: String,
    #[serde(default, alias="hash", alias="checksum")]
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub path: String,
}

impl Remote {
    pub(crate) fn verify(&self, path: &Path) -> Result<bool> {
        let n = fs::metadata(path)?.len();
        if n == 0 || (self.size != 0 && n != self.size) {return Ok(false)}
        if self.sha1.is_empty() {return Ok(true)}
        let mut file = File::open(path)?;
        let digest = match self.sha1.len() {
            40 => { let mut h = Sha1::new(); io::copy(&mut file,&mut h)?; format!("{:x}",h.finalize()) },
            64 => { let mut h = Sha256::new(); io::copy(&mut file,&mut h)?; format!("{:x}",h.finalize()) },
            _ => bail!("Empreinte invalide"),
        };
        Ok(self.sha1.eq_ignore_ascii_case(&digest))
    }
}

impl Job {
    pub fn new(root: PathBuf, report: impl Fn(String,f32)+Send+Sync+'static) -> Result<Self> {
        let client=Client::builder().user_agent(concat!("BerserkMC/",env!("CARGO_PKG_VERSION")))
            .https_only(true).connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(300)).build()?;
        Ok(Self{client,root,cancel:Arc::default(),report:Arc::new(report)})
    }
    pub fn check(&self)->Result<()> {
        ensure!(!self.cancel.load(Ordering::Relaxed),"Opération annulée");
        Ok(())
    }
    pub fn tell(&self, text: impl Into<String>) { (self.report)(text.into(), -1.0); }

    pub fn json<T: DeserializeOwned>(&self,url:&str)->Result<T> {
        self.check()?;
        let r=self.client.get(url).timeout(Duration::from_secs(25)).send()?.error_for_status()?;
        Ok(serde_json::from_reader(r.take(32*1024*1024))?)
    }

    pub fn cached<T: DeserializeOwned + serde::Serialize>(&self,url:&str, path:&Path, refresh:bool)->Result<T> {
        if !refresh && path.is_file() {
            if let Ok(v)=load(path) {return Ok(v)}
        }
        let v = match self.json(url) {
            Ok(data)=>data,
            Err(e) if path.is_file()=>{self.tell("Catalogue local utilisé");return load(path).context(e)},
            Err(e)=>return Err(e),
        };
        save(path,&serde_json::to_vec(&v)?)?;
        Ok(v)
    }

    pub fn stage(&self,label:&str,start:f32,end:f32)->Self {
        let report=self.report.clone();
        report(label.into(),start);
        let mut job=self.clone();
        job.report=Arc::new(move|s,p|if p>=0. { report(s,start+(end-start)*p.min(1.)); });
        job
    }
    pub fn file(&self, src:&Remote, dst:&Path)->Result<()> {
        self.download(src,dst,true)
    }
    fn download(&self, src:&Remote, dst:&Path,progress:bool)->Result<()> {
        self.check()?;
        if dst.is_file() && src.verify(dst)? {return Ok(())}
        let dir = dst.parent().context("Chemin de téléchargement invalide")?;
        fs::create_dir_all(dir)?;
        for attempt in 0..3 {
            self.check()?;
            let download = || -> Result<()> {
                let mut temp=NamedTempFile::new_in(dir)?;
                let mut response=self.client.get(&src.url).send()?.error_for_status()?;
                let expected=if src.size>0 {src.size} else {response.content_length().unwrap_or(0)};
                let mut buf=vec![0u8;128*1024];
                let mut total=0;
                let mut shown=0;
                loop {
                    self.check()?;
                    let n=response.read(&mut buf)?;
                    if n==0 {break}
                    total+=n as u64;
                    ensure!(expected==0 || total<=expected, "Taille inattendue");
                    temp.write_all(&buf[..n])?;
                    if progress && expected>15_000_000 && total-shown>2_000_000 {
                        shown=total;
                        (self.report)(format!("{} · {} / {} Mo", dst.file_name().unwrap_or_default().to_string_lossy(),total/1_000_000,expected/1_000_000),total as f32/expected as f32);
                    }
                }
                ensure!(src.verify(temp.path())?, "Taille ou empreinte incorrecte");
                temp.persist(dst)?;
                Ok(())
            };
            match download() {
                Ok(())=>return Ok(()),
                Err(e) if attempt==2=>return Err(e).with_context(||format!("Téléchargement de {}",dst.display())),
                Err(_)=>thread::sleep(Duration::from_millis(300*(attempt+1))),
            }
        }
        unreachable!()
    }

    pub fn many(&self, label:&str, files:&[(Remote,PathBuf)])->Result<()> {
        let next=AtomicUsize::new(0);
        let done=AtomicUsize::new(0);
        let failed=AtomicBool::new(false);
        thread::scope(|scope| {
            let workers:Vec<_>=(0..files.len().min(12)).map(|_|scope.spawn(||->Result<()> {
                while !failed.load(Ordering::Relaxed) {
                    let i=next.fetch_add(1,Ordering::Relaxed);
                    let Some((src,dst))=files.get(i) else {break};
                    if let Err(e)=self.download(src,dst,false){failed.store(true,Ordering::Relaxed);return Err(e)}
                    let n=done.fetch_add(1,Ordering::Relaxed)+1;
                    if n==files.len() || n%((files.len()/200).max(1))==0 {
                        (self.report)(format!("{label} · {n} / {}",files.len()),n as f32/files.len() as f32);
                    }
                }
                Ok(())
            })).collect();
            for w in workers {w.join().map_err(|_|anyhow::anyhow!("Téléchargement interrompu"))??}
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn safe_paths(){
        for n in ["../x","/x","x/../../a","a\\b","D:/x","a/.. ","a//b"] {assert!(relative(n).is_err(),"{n}")}
        assert!(relative("org/example/x-1.0.jar").is_ok());
        assert!(key("26.1-snapshot-1").is_ok());
        assert!(key("..").is_err());
    }
    #[test] fn verified_cache(){
        let dir=tempfile::tempdir().unwrap();
        let path=dir.path().join("test");
        save(&path,b"abc").unwrap();
        let mut src=Remote{url:String::new(),sha1:"a9993e364706816aba3e25717850c26c9cd0d89d".into(),size:3,path:String::new()};
        assert!(src.verify(&path).unwrap());
        src.sha1=format!("{:x}",Sha256::digest(b"abc"));
        assert!(src.verify(&path).unwrap());
        save(&path,b"def").unwrap();
        assert!(!src.verify(&path).unwrap());
    }
}
