param(
  [Parameter(Mandatory)][string]$Fsr,            # dossier des DLL AMD FSR 3.1 (FidelityFX SDK 2.4.0 : amd_fidelityfx_*_dx12.dll + license.md)
  [Parameter(Mandatory)][string]$MeshemuOutils,  # dossier tools d'une release meshemu (dxcompiler.dll, dxc-licenses, meshemu-conv-licenses.txt)
  [string]$Version = '1.1'
)
# Assemble le zip a publier en Release : les binaires compiles (compiler-larp.ps1, compiler-meshemu.ps1 -> paquet\bin),
# les fichiers de jeu\ du depot, FSR et les DLL de DXC. Rien du jeu, aucun cache de pipelines.
# Puis scan des infos personnelles sur tout le contenu (binaires compris) : le zip n'est fait que si rien n'est trouve.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
$p = Join-Path $root 'paquet'
foreach ($need in "$p\bin\larp.exe", "$p\bin\d3d12.dll", "$p\bin\meshemu\tools\meshemu-conv.exe", "$root\larp\target\shader-replace") { if (-not (Test-Path $need)) { throw "manque $need : lancer compiler-larp.ps1 et compiler-meshemu.ps1" } }
$stage = Join-Path $p 'Larp'
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force "$stage\bin\meshemu\tools", "$stage\bin\fsr" | Out-Null
robocopy "$root\jeu" $stage /E /NFL /NDL /NJH /NJS /NP | Out-Null
Copy-Item "$p\bin\larp.exe", "$p\bin\d3d12.dll" "$stage\bin\"
# Shaders de remplacement de larp compiles avec le patch (build.rs -> larp\target\shader-replace) : ils remplacent
# ceux du zip larp d'origine, faits pour l'exe d'origine (sinon : « a host command list did not close » en jeu).
New-Item -ItemType Directory -Force "$stage\bin\shader-replace" | Out-Null
Copy-Item "$root\larp\target\shader-replace\*" "$stage\bin\shader-replace\"
Copy-Item "$p\bin\meshemu\tools\meshemu-conv.exe" "$stage\bin\meshemu\tools\"
foreach ($f in 'LICENSE', 'README.md', 'THIRD_PARTY_NOTICES.md', 'CHANGELOG.md') { Copy-Item "$root\meshemu\$f" "$stage\bin\meshemu\" }
Copy-Item "$MeshemuOutils\dxcompiler.dll", "$MeshemuOutils\meshemu-conv-licenses.txt" "$stage\bin\meshemu\tools\"
Copy-Item "$MeshemuOutils\dxc-licenses" "$stage\bin\meshemu\tools\" -Recurse
Copy-Item "$Fsr\amd_fidelityfx_*_dx12.dll", "$Fsr\license.md" "$stage\bin\fsr\"
Copy-Item "$root\larp\LICENSE" "$stage\LICENSE-larp.txt"
Copy-Item "$root\LISEZ-MOI-PAQUET.txt" "$stage\LISEZ-MOI-GTX10.txt"
Copy-Item "$root\README-PAQUET.en.txt" "$stage\README-GTX10.txt"
& "$PSScriptRoot\scan-perso.ps1" -Chemins $stage -Binaires
if ($LASTEXITCODE) { throw 'infos personnelles trouvees : zip non fait' }
$zip = Join-Path $p "GTX10-pack-v$Version.zip"
if (Test-Path $zip) { Remove-Item $zip }
# Pas Compress-Archive : sous PowerShell 5.1 il ecrit des chemins avec \ dans le zip (hors norme, casse 7-Zip/Linux/macOS).
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$za = [System.IO.Compression.ZipFile]::Open($zip, 'Create')
try {
  Get-ChildItem $stage -Recurse -File | ForEach-Object {
    $nom = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($za, $_.FullName, $nom, 'Optimal') | Out-Null
  }
} finally { $za.Dispose() }
'{0}  {1:N1} Mo' -f $zip, ((Get-Item $zip).Length / 1MB)
Get-ChildItem $stage -Recurse -File | Where-Object { $_.Extension -in '.exe', '.dll' } | ForEach-Object { '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash, $_.FullName.Substring($stage.Length + 1) }
