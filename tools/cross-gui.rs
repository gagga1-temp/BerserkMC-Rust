fn main(){
 let exe=std::env::current_exe().unwrap();
 let p=exe.parent().unwrap();
 let mut cmd=std::process::Command::new(p.join("zig-windows-x86_64-0.13.0/zig.exe"));
 let name=exe.file_stem().unwrap().to_str().unwrap();
 if name=="zig-ar"{cmd.arg("ar");}
 else{cmd.args([if name.contains("linux") && std::env::args().any(|a| a.ends_with(".cpp")) {"c++"} else {"cc"},"-target",name,"-Wno-unused-command-line-argument"]); }
 for a in std::env::args().skip(1){
  if a.starts_with("--target=")||a=="-lgcc_s"||a=="-lgcc"||a=="-Wl,--as-needed"||a=="-Wl,-z,relro,-z,now"||a=="-Wl,-Bstatic"||a=="-Wl,-Bdynamic" {continue}
  if a=="-lstdc++" {cmd.arg("-lc++");continue;} cmd.arg(a);
 }
 std::process::exit(cmd.status().unwrap().code().unwrap_or(1));
}
