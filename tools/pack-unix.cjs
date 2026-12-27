const fs=require('fs'), z=require('zlib'), assert=require('assert');
process.chdir(require('node:path').resolve(__dirname, '../..'));
for (const dir of ['BerserkMC-Linux', 'BerserkMC-macOS']) fs.mkdirSync(dir, { recursive: true });
const read=fs.readFileSync, save=fs.writeFileSync;
function tar(entries) {
 const out=[];
 for (const [name,content,exec] of entries) {
  const b=Buffer.from(content),h=Buffer.alloc(512);
  assert(name.length<100);h.write(name);
  for(const [offset,n,size] of [[100,exec?493:420,8],[108,0,8],[116,0,8],[124,b.length,12],[136,Math.floor(Date.now()/1000),12]])h.write(n.toString(8).padStart(size-1,'0'),offset);
  h.fill(32,148,156);h.write('0',156);h.write('ustar',257);h.write('00',263);h.write('root',265);h.write('root',297);
  h.write(h.reduce((a,b)=>a+b).toString(8).padStart(6,'0')+'\0 ',148);
  out.push(h,b,Buffer.alloc((512-b.length%512)%512));
 }
 return z.gzipSync(Buffer.concat([...out,Buffer.alloc(1024)]));
}
const version=read(require('node:path').join(__dirname, '../Cargo.toml'),'utf8').match(/^version = "(\d+\.\d+\.\d+)"$/m)[1];
const lic=read('BerserkMC-Rust/COPYING.md');
const linux=read('release-build/x86_64-unknown-linux-gnu/release/berserkmc');
assert(linux.readUInt32BE(0)===0x7f454c46 && linux.readUInt16LE(18)===62 && linux.includes('libQt5Quick.so.5'));
const deb='BerserkMC-Linux/BerserkMC-Linux-amd64.deb';
const control=tar([['./control',`Package: berserkmc
Version: ${version}
Architecture: amd64
Maintainer: BerserkMC <berserkmc@localhost>
Section: games
Priority: optional
Depends: libc6 (>= 2.34), libqt5core5a (>= 5.15.8), libqt5gui5, libqt5widgets5, libqt5svg5, libqt5quickcontrols2-5, qml-module-qtquick2, qml-module-qtquick-controls2, qml-module-qtquick-layouts, qml-module-qtquick-window2, qml-module-qtgraphicaleffects, xdg-utils, pkexec
Description: Lanceur Minecraft BerserkMC avec interface Qt Quick
`]]);
const files=[['./usr/bin/berserkmc',linux,true],['./usr/share/doc/berserkmc/copyright',lic],['./usr/share/pixmaps/berserkmc.png',read('BerserkMC-Rust/assets/logo.png')],['./usr/share/applications/berserkmc.desktop',`[Desktop Entry]
Type=Application
Name=BerserkMC
Exec=/usr/bin/berserkmc
Icon=berserkmc
Terminal=false
Categories=Game;
`]];
const data=tar(files);
const entries=files.map(([name,b,x])=>[name.slice(2),b,x]);
const info=['pkgname = berserkmc','pkgbase = berserkmc','pkgver = '+version+'-1','pkgdesc = Lanceur Minecraft BerserkMC','arch = x86_64','license = Apache-2.0','builddate = '+Math.floor(Date.now()/1000),'size = '+entries.reduce((n,e)=>n+Buffer.byteLength(e[1]),0),...['glibc','qt5-base','qt5-svg','qt5-declarative','qt5-quickcontrols2','qt5-graphicaleffects','xdg-utils','polkit'].map(n=>'depend = '+n)].join('\n')+'\n';
const raw=z.gunzipSync(tar([['.PKGINFO',info],...entries]));
const pkg='BerserkMC-Linux/berserkmc-'+version+'-1-x86_64.pkg.tar.zst';
save(pkg,z.zstdCompressSync(raw));
assert(z.zstdDecompressSync(read(pkg)).equals(raw));
if(process.argv.includes('--arch'))process.exit(0);
save('BerserkMC-Linux/BerserkMC-Linux-x86_64.tar.gz',tar([['berserkmc',linux,true],['COPYING.md',lic]]));
let ar=[Buffer.from('!<arch>\n')];
for(const [name,b] of [['debian-binary',Buffer.from('2.0\n')],['control.tar.gz',control],['data.tar.gz',data]]){
 const hdr=[name.padEnd(16),'0'.padEnd(12),'0'.padEnd(6),'0'.padEnd(6),'100644'.padEnd(8),String(b.length).padEnd(10),'\x60\n'].join('');
 assert(hdr.length===60);ar.push(Buffer.from(hdr),b);if(b.length%2)ar.push(Buffer.from('\n'));
}
save(deb,Buffer.concat(ar));
const intel=read('intel-build/x86_64-apple-darwin/release/berserkmc'),arm=read('release-build/aarch64-apple-darwin/release/berserkmc');
const align=16384,a=align*Math.ceil((align+intel.length)/align),fat=Buffer.alloc(a+arm.length);
fat.writeUInt32BE(0xcafebabe,0);fat.writeUInt32BE(2,4);
for(const [arch,b,i,offset] of [[0x1000007,intel,8,align],[0x100000c,arm,28,a]]){
 assert(b.readUInt32LE(0)===0xfeedfacf && b.readUInt32LE(4)===arch && b.includes('/opt/qt@5/lib/QtCore.framework/') && !b.includes('@@HOMEBREW_PREFIX@@'));
 [arch,b.readUInt32LE(8),offset,b.length,14].forEach((v,j)=>fat.writeUInt32BE(v,i+4*j));b.copy(fat,offset);
 assert(fat.subarray(offset,offset+b.length).equals(b));
}
const app='BerserkMC.app/Contents/';
save('BerserkMC-macOS/BerserkMC-macOS-Universal.tar.gz',tar([[app+'MacOS/BerserkMC',fat,true],[app+'Resources/BerserkMC.icns',read('BerserkMC-Rust/assets/BerserkMC.icns')],[app+'Resources/COPYING.md',lic],[app+'Info.plist',`<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>BerserkMC</string>
<key>CFBundleExecutable</key><string>BerserkMC</string>
<key>CFBundleIconFile</key><string>BerserkMC.icns</string>
<key>CFBundleIdentifier</key><string>org.berserkmc.launcher</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
`]]));
