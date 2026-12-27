$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$qt=$env:QT_HOME
$dst="$PSScriptRoot\..\BerserkMC-Windows"
New-Item -ItemType Directory -Force $dst | Out-Null
Copy-Item ..\release-build\release\berserkmc.exe "$dst\BerserkMC.exe"
# Notices embedded in the executable to support older updaters.
"[Paths]","Prefix=.","Plugins=plugins","Qml2Imports=qml" | Set-Content -Encoding ascii "$dst\qt.conf"
foreach($dll in 'Qt5Core','Qt5Gui','Qt5Network','Qt5Widgets','Qt5Svg','Qt5Qml','Qt5QmlModels','Qt5QmlWorkerScript','Qt5Quick','Qt5QuickControls2','Qt5QuickTemplates2','Qt5QuickShapes','Qt5Concurrent','libEGL','libGLESv2'){
 Copy-Item "$qt\bin\$dll.dll" $dst
}
foreach($p in 'platforms\qwindows','imageformats\qsvg','imageformats\qjpeg','imageformats\qico','iconengines\qsvgicon'){
 New-Item -ItemType Directory -Force (Split-Path "$dst\plugins\$p") | Out-Null
 Copy-Item "$qt\plugins\$p.dll" "$dst\plugins\$p.dll"
}
foreach($m in 'QtQuick.2','QtQml','QtQuick\Controls.2','QtQuick\Templates.2','QtQuick\Layouts','QtQuick\Window.2','QtGraphicalEffects'){
 robocopy "$qt\qml\$m" "$dst\qml\$m" /E /XJ /XF *d.dll *.pdb /NFL /NDL /NJH /NJS /NP /R:1 /W:1 | Out-Null
 if($LASTEXITCODE -ge 8){throw $m}
}
$vs = if($env:VSINSTALLDIR){$env:VSINSTALLDIR}else{"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"}
$crt=Get-ChildItem (Join-Path $vs 'VC\Redist\MSVC\*\x64\Microsoft.VC143.CRT') | Select-Object -Last 1
if($crt){Copy-Item "$($crt.FullName)\*.dll" $dst}
$global:LASTEXITCODE=0
