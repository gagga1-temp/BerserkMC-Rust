use std::{env,path::PathBuf,process::Command};

fn main() {
    if env::var_os("CARGO_FEATURE_GUI").is_none(){return}
    println!("cargo:rerun-if-env-changed=QMAKE");
    println!("cargo:rerun-if-changed=qt");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-env-changed=BERSERK_RES");
    if let Ok(resource)=env::var("BERSERK_RES"){println!("cargo:rustc-link-arg={resource}");}
    let qmake=env::var("QMAKE").unwrap_or_else(|_|"qmake".into());
    let query=|name:&str|{
        let out=Command::new(&qmake).args(["-query",name]).output().expect("Qt 5.15 requis : configure QMAKE");
        assert!(out.status.success(),"qmake -query {name}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    assert!(query("QT_VERSION").starts_with("5.15."),"Utilise qmake de Qt 5.15");
    let bin=PathBuf::from(query("QT_HOST_BINS"));
    println!("cargo:rerun-if-env-changed=QT_TARGET_HEADERS");
    println!("cargo:rerun-if-env-changed=QT_TARGET_LIBS");
    let inc=PathBuf::from(env::var("QT_TARGET_HEADERS").unwrap_or_else(|_|query("QT_INSTALL_HEADERS")));
    let lib=PathBuf::from(env::var("QT_TARGET_LIBS").unwrap_or_else(|_|query("QT_INSTALL_LIBS")));
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
    assert!(Command::new(bin.join("moc")).args(["qt/bridge.cpp","-o"]).arg(out.join("bridge.moc")).status().unwrap().success());
    for name in ["images","qml/qml"]{
        let file=out.join(format!("{}.rcc",name.split('/').next().unwrap()));
        assert!(Command::new(bin.join("rcc")).arg("--binary").arg(format!("qt/{name}.qrc")).arg("-o").arg(file).status().unwrap().success());
    }
    let mut cc=cc::Build::new();
    cc.cpp(true).std("c++17").include(&inc).include(&out).include("qt/qr").define("QT_NO_DEBUG",None)
        .files(["qt/bridge.cpp","qt/skins/SkinTypes.cpp","qt/skins/TextureMappings.cpp",
                "qt/qr/QrCodeGenerator.cpp","qt/qr/qrcodegen.cpp"]);
    if env::var("PROFILE").unwrap()=="debug"{cc.define("BERSERK_TESTS",None);}
    if cc.get_compiler().is_like_msvc(){cc.flag("/utf-8").flag("/EHsc").flag("/Zc:__cplusplus");}
    let frameworks=lib.join("QtCore.framework").exists();
    let modules=["QuickControls2","Quick","Qml","Network","Widgets","Svg","Gui","Core"];
    if frameworks{cc.flag(format!("-F{}",lib.display()));}
    for m in modules{
        if frameworks{cc.include(lib.join(format!("Qt{m}.framework/Headers")));}
        else{cc.include(inc.join(format!("Qt{m}")));}
    }
    cc.compile("berserkqt");
    if env::var("CARGO_CFG_TARGET_OS").unwrap()=="windows" {println!("cargo:rustc-link-lib=ole32");println!("cargo:rustc-link-lib=uuid");}
    if frameworks{
        println!("cargo:rustc-link-search=framework={}",lib.display());
        if env::var("HOST")==env::var("TARGET"){println!("cargo:rustc-link-arg=-Wl,-rpath,{}",lib.display());}
        for m in modules{println!("cargo:rustc-link-lib=framework=Qt{m}");}
    }else{
        println!("cargo:rustc-link-search=native={}",lib.display());
        for m in modules{println!("cargo:rustc-link-lib=Qt5{m}");}
    }
}
