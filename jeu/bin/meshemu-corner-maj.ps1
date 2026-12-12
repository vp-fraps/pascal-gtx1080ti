# Avant le lancement (Jouer-GTX10.cmd) : conversion "corner" (voie rapide, un DrawInstanced sans passe compute)
# des paires mesh vues aux parties precedentes qui n'en ont pas encore. Le patch mesh convertit les nouvelles paires
# en jeu (meshemu-conv convert) mais ne fait jamais leur "corner" : sans ce passage elles restent sur la voie lente
# (passe compute + barriere + draw). N'ecrit que des fichiers .cv11.* / .meta11 dans bin\meshemu\cache.
# Puis, si MESHEMU_CORNER_SET=lite (defaut du lanceur), les memes shaders "corner" alleges (meshemu-conv lite),
# dans bin\meshemu\cache\lite : chacun est compare au shader d'origine, un shader qui differe n'est pas garde.
# En cas d'erreur, le lancement continue.
$ErrorActionPreference = 'Stop'
$me = Join-Path $PSScriptRoot 'meshemu'
$dump = Join-Path $me 'dump'; $cache = Join-Path $me 'cache'; $conv = Join-Path $me 'tools\meshemu-conv.exe'
if (-not (Test-Path $conv) -or -not (Test-Path $dump)) { Write-Host 'meshemu corner : rien a faire (premier lancement)'; return }
try {
  $todo = foreach ($p in Get-ChildItem $dump -Filter *.pair -File) {
    $full = $p.BaseName
    $parts = $full -split '_'
    if ($parts.Count -ne 2) { continue }
    if (-not (Test-Path (Join-Path $cache "$full.meta10"))) { continue }
    if ((Test-Path (Join-Path $cache "$full.cv11.dxil")) -or (Test-Path (Join-Path $cache "$full.cv11.no"))) { continue }
    if (-not (Test-Path (Join-Path $dump "$($parts[0]).ms.dxil")) -or -not (Test-Path (Join-Path $dump "$($parts[1]).ps.dxil"))) { continue }
    $full
  }
  $todo = @($todo)
  if ($todo.Count -eq 0) {
    Write-Host 'meshemu corner : rien a faire'
  } else {
    $tmp = Join-Path $env:TEMP ('meshemu-corner-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory $tmp | Out-Null
    try {
      foreach ($full in $todo) {
        $ms, $ps = $full -split '_'
        Copy-Item (Join-Path $dump "$ms.ms.dxil"), (Join-Path $dump "$ps.ps.dxil") $tmp -Force
        New-Item -ItemType File (Join-Path $tmp "$full.pair") -Force | Out-Null
      }
      if (Test-Path (Join-Path $me 'wave-reads-all.txt')) { $env:MESHEMU_WAVE_READS = 'all' }
      $out = & $conv corner $tmp $cache 2>&1 | Select-Object -Last 1
      Write-Host ('meshemu corner : {0} paire(s) : {1}' -f $todo.Count, $out)
    } finally {
      Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
  }
} catch {
  Write-Host ('meshemu corner : ignore (' + $_.Exception.Message + ')')
}

# Shaders "corner" alleges : seulement le jeu "lite" (reglages par defaut de meshemu-conv lite). Un autre nom dans
# MESHEMU_CORNER_SET est un jeu fait a la main : rien n'y est ajoute ici.
if ($env:MESHEMU_CORNER_SET -ne 'lite') { return }
try {
  $set = Join-Path $cache 'lite'
  $made = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
  if (Test-Path $set) { foreach ($f in [IO.Directory]::EnumerateFiles($set, '*.cv11.*')) { [void]$made.Add([IO.Path]::GetFileName($f) -replace '\.cv11\.(dxil|no)$', '') } }
  $n = 0
  foreach ($p in [IO.Directory]::EnumerateFiles($dump, '*.pair')) {
    $full = [IO.Path]::GetFileNameWithoutExtension($p)
    if (-not $made.Contains($full) -and (Test-Path (Join-Path $cache "$full.cv11.dxil"))) { $n++ }
  }
  if ($n -eq 0) { Write-Host 'meshemu lite : rien a faire'; return }
  Write-Host ('meshemu lite : {0} paire(s) a alleger (plusieurs minutes la premiere fois, ensuite quelques secondes)...' -f $n)
  $env:MESHEMU_LITE = ''
  $out = & $conv lite $dump $cache --set lite 2>&1 | Where-Object { "$_" -match '^lite |^\s+pairs:' }
  foreach ($l in $out) { Write-Host ('meshemu lite : ' + "$l".Trim()) }
} catch {
  Write-Host ('meshemu lite : ignore (' + $_.Exception.Message + ')')
}
