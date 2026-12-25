use crate::{net::Job,state::valid_name};
use anyhow::{bail,ensure,Context,Result};
use md5::{Digest,Md5};
use serde_json::{json,Value};
use std::time::{Duration,Instant};

pub const CLIENT_ID:&str=match option_env!("BERSERK_MSA_CLIENT_ID"){
    Some(id)=>id,None=>"04551822-629a-4d28-a8ee-00b92eac50b4",
};
#[derive(Clone)]
pub struct Session {
    pub name:String,
    pub uuid:String,
    pub token:String,
    pub xuid:String,
    pub expires:Option<Instant>,
}

impl Session{
    pub fn offline(name:&str)->Result<Self>{
        ensure!(valid_name(name),"Choisis un pseudo de 3 à 16 lettres, chiffres ou traits de soulignement.");
        let mut bytes=Md5::digest(format!("OfflinePlayer:{name}"));
        bytes[6]=(bytes[6]&0x0f)|0x30;
        bytes[8]=(bytes[8]&0x3f)|0x80;
        Ok(Self{name:name.to_string(),uuid:format!("{bytes:x}"),token:"0".into(),xuid:"0".into(),expires:None})
    }
}

fn field<'a>(obj:&'a Value,k:&str)->Result<&'a str>{
    obj[k].as_str().filter(|s|!s.is_empty()).with_context(||format!("Réponse de connexion incomplète ({k})"))
}

// Les jetons restent en mémoire, uniquement pendant la session du lanceur.
pub fn microsoft(job:&Job,code:impl FnOnce(String,String))->Result<Session>{
    let auth="https://login.microsoftonline.com/consumers/oauth2/v2.0";
    let client=&job.client;
    let device:Value=client.post(format!("{auth}/devicecode"))
        .form(&[("client_id",CLIENT_ID),("scope","XboxLive.signin")]).send()?.error_for_status()?.json()?;
    let link=field(&device,"verification_uri")?;
    ensure!(link.starts_with("https://www.microsoft.com/")||link.starts_with("https://microsoft.com/")||link.starts_with("https://aka.ms/"),"Lien Microsoft incorrect");
    code(link.into(),field(&device,"user_code")?.into());
    let mut interval=device["interval"].as_u64().unwrap_or(5).clamp(2,30);
    let deadline=Instant::now()+Duration::from_secs(device["expires_in"].as_u64().unwrap_or(900).min(1800));
    let token=loop{
        for _ in 0..interval{job.check()?;std::thread::sleep(Duration::from_secs(1))}
        ensure!(Instant::now()<deadline,"Code de connexion expiré");
        let body:Value=client.post(format!("{auth}/token")).form(&[
            ("grant_type","urn:ietf:params:oauth:grant-type:device_code"),("client_id",CLIENT_ID),
            ("device_code",field(&device,"device_code")?)]).send()?.json()?;
        match body["error"].as_str(){
            Some("authorization_pending")=>continue,
            Some("slow_down")=>interval+=5,
            Some(_)=>bail!("Connexion Microsoft refusée ou expirée."),
            None=>break field(&body,"access_token")?.to_owned(),
        }
    };
    job.tell("Vérification du compte Xbox…");
    let post=|url:&str,body:Value|->Result<Value>{
        job.check()?;
        Ok(client.post(url).json(&body).send()?.error_for_status()?.json()?)
    };
    let xbox=post("https://user.auth.xboxlive.com/user/authenticate",json!({
        "Properties":{"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={token}")},
        "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"
    }))?;
    let xsts=post("https://xsts.auth.xboxlive.com/xsts/authorize",json!({
        "Properties":{"SandboxId":"RETAIL","UserTokens":[field(&xbox,"Token")?]},
        "RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"
    }))?;
    let claims=&xsts["DisplayClaims"]["xui"][0];
    let uhs=field(claims,"uhs")?;
    ensure!(uhs==field(&xbox["DisplayClaims"]["xui"][0],"uhs")?,"Compte Xbox incohérent");
    job.tell("Chargement du profil Minecraft…");
    let login=post("https://api.minecraftservices.com/launcher/login",json!({
        "xtoken":format!("XBL3.0 x={uhs};{}",field(&xsts,"Token")?), "platform":"PC_LAUNCHER"
    }))?;
    let token=field(&login,"access_token")?.to_owned();
    let profile:Value=client.get("https://api.minecraftservices.com/minecraft/profile").bearer_auth(&token).send()?
        .error_for_status().context("Aucun profil Minecraft Java accessible pour ce compte")?.json()?;
    Ok(Session{name:field(&profile,"name")?.into(),uuid:field(&profile,"id")?.into(),token,
        xuid:claims["xid"].as_str().unwrap_or("0").into(),
        expires:Some(Instant::now()+Duration::from_secs(login["expires_in"].as_u64().unwrap_or(3600).min(86400)))})
}

#[cfg(test)]
mod tests{
    #[test] fn offline_uuid(){
        assert_eq!(super::Session::offline("Steve").unwrap().uuid,"5627dd98e6be3c21b8a8e92344183641");
        assert!(super::Session::offline("bad name").is_err());
    }
}
