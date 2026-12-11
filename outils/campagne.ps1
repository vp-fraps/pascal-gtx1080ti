param(
  [string[]]$Configs = @('ref|'),
  [string]$Larp = 'C:\Larp',
  [string]$Echelle = 'native',
  [int]$Pose = 30,
  [int]$Mesure = 60,
  [int]$Coupes = 0,
  [string]$Sortie = 'C:\Larp\campagne'
)
# Campagne de mesures : pour chaque config "nom|cle=valeur;cle=valeur", remet la meme sauvegarde, ecrit les cles dans
# settings.ini (ou dans config-gtx10.cmd pour les cles GTX10_*), lance le jeu, passe le selecteur de profil, attend
# l'entree en jeu, laisse poser $Pose s puis releve pendant $Mesure s les lignes "fps" du log. Ferme le jeu, passe a la
# suivante. Resultats : $Sortie\resultats.csv et une capture d'ecran par essai. Remet a la fin la sauvegarde,
# settings.ini et config-gtx10.cmd tels qu'ils etaient. Ne pas toucher au PC pendant la campagne.
# Cle skip=hash+hash d'une config : programmes du jeu coupes des le lancement (ligne skip= d'ambient-live.txt).
# -Coupes N : au lieu de la mesure, coupe en direct les N programmes les plus lourds, un par un (voir Cut-Loop).
$ErrorActionPreference = 'Stop'
$data = Get-ChildItem "$Larp\data" -Directory | Select-Object -First 1 -ExpandProperty FullName
$ini = "$data\settings.ini"; $cfg = "$Larp\config-gtx10.cmd"
$snap = "$Sortie\sauvegarde"; New-Item -ItemType Directory -Force $Sortie | Out-Null
$iniRef = [IO.File]::ReadAllText($ini); $cfgRef = [IO.File]::ReadAllText($cfg)
$live = "$Larp\ambient-live.txt"; $liveRef = [IO.File]::ReadAllText($live)
if (-not (Test-Path "$snap\saves")) {
  robocopy "$data\saves" "$snap\saves" /MIR /NFL /NDL /NJH /NJS | Out-Null
  robocopy "$data\storage" "$snap\storage" /MIR /NFL /NDL /NJH /NJS | Out-Null
  [IO.File]::WriteAllText("$snap\settings.ini", $iniRef); [IO.File]::WriteAllText("$snap\config-gtx10.cmd", $cfgRef)
}
function Restore-Save { robocopy "$snap\saves" "$data\saves" /MIR /NFL /NDL /NJH /NJS | Out-Null; robocopy "$snap\storage" "$data\storage" /MIR /NFL /NDL /NJH /NJS | Out-Null }
function Stop-Game {
  # Ferme larp, puis le powershell et le cmd du lanceur (pas ce script : relancer.ps1 remonterait jusqu'a lui).
  foreach ($lp in Get-Process larp -ErrorAction SilentlyContinue) {
    $p = Get-CimInstance Win32_Process -Filter "ProcessId=$($lp.Id)"; $up = @()
    for ($i = 0; $i -lt 2 -and $p; $i++) { $p = Get-CimInstance Win32_Process -Filter "ProcessId=$($p.ParentProcessId)"; if ($p -and $p.ProcessId -ne $PID -and $p.Name -in 'cmd.exe', 'powershell.exe' -and $p.CommandLine -match 'Jouer-GTX10|larp\.exe') { $up += $p.ProcessId } }
    Stop-Process -Id $lp.Id -Force -ErrorAction SilentlyContinue
    foreach ($id in $up) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
  }
  $t = 0; while ((Get-Process larp -ErrorAction SilentlyContinue) -and $t -lt 60) { Start-Sleep 1; $t++ }
  Start-Sleep 3
}
function Read-Log($p) { $fs = [IO.File]::Open($p, 'Open', 'Read', 'ReadWrite'); try { ((New-Object IO.StreamReader($fs)).ReadToEnd() -replace '\x1b\[[0-9;]*m', '') -split '\r?\n' } finally { $fs.Close() } }
function Get-Fps($lines) {
  foreach ($l in $lines) { if ($l -match 'T(\d\d:\d\d:\d\d)\.\d+Z\s+INFO larp_gpu::host: ([\d.]+) fps, ([\d.]+) ms/frame.*?(\d+) draws/frame') {
      $busy = if ($l -match 'card about (\d+)% busy') { [int]$matches[1] } else { -1 }
      $null = $l -match 'T(\d\d:\d\d:\d\d)\.\d+Z\s+INFO larp_gpu::host: ([\d.]+) fps, ([\d.]+) ms/frame.*?(\d+) draws/frame'
      [pscustomobject]@{ h = $matches[1]; fps = [double]$matches[2]; draws = [int]$matches[4]; busy = $busy } } }
}
function Med($a) { $s = @($a | Sort-Object); if (-not $s.Count) { return 0 }; $s[[int][math]::Floor(($s.Count - 1) / 2)] }
function Keys($seq) { try { & "$PSScriptRoot\touches.ps1" -Seq $seq | Out-Null } catch { } }
function Shot($name) {
  Add-Type -AssemblyName System.Drawing, System.Windows.Forms
  $r = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $b = New-Object Drawing.Bitmap $r.Width, $r.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.X, $r.Y, 0, 0, $b.Size); $g.Dispose()
  $w = 1280; $h = [int]($r.Height * $w / $r.Width)
  $small = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($small); $g.DrawImage($b, 0, 0, $w, $h); $g.Dispose()
  $sig = foreach ($q in @(@(200, 400), @(610, 300), @(700, 480), @(920, 350))) { $s = 0; for ($x = 0; $x -lt 16; $x += 4) { for ($y = 0; $y -lt 16; $y += 4) { $px = $small.GetPixel($q[0] + $x, $q[1] + $y); $s += $px.R + $px.G + $px.B } }; [int]($s / 48 / 16) }
  $small.Save("$Sortie\$name.png", [Drawing.Imaging.ImageFormat]::Png); $b.Dispose(); $small.Dispose()
  $sig -join '-'
}
function Set-Config($kv) {
  # settings.ini : echelle imposee + cles de l'essai avant [picture] ; config-gtx10.cmd : clavier-souris + cles GTX10_*.
  $lines = @($iniRef -split "`r?`n"); $extra = @("upscaler_mode = $Echelle"); $skip = ''
  $c = @($cfgRef -split "`r?`n" | Where-Object { $_ -and $_ -notmatch 'GTX10_MANETTE=|GTX10_OMBRES=|LARP_CARD_TIMES' }) + 'set "GTX10_MANETTE=0"'
  foreach ($p in ($kv -split ';' | Where-Object { $_ })) { $k, $v = $p.Split('=', 2)
    if ($k -like 'GTX10_*' -or $k -like 'LARP_*') { $c += "set `"$k=$v`"" } elseif ($k -eq 'upscaler_mode') { $extra[0] = "upscaler_mode = $v" } elseif ($k -eq 'skip') { $skip = $v -replace '\+', ',' } else { $extra += "$k = $v" } }
  $keys = $extra | ForEach-Object { ($_ -split '=')[0].Trim() }
  $lines = @($lines | Where-Object { $k = ($_ -split '=')[0].Trim(); $k -notin $keys })
  $i = [array]::IndexOf($lines, '[picture]'); if ($i -lt 0) { $i = $lines.Count }
  $out = @($lines[0..($i - 1)] | Where-Object { $_ -ne $null }) + $extra + '' + @($lines[$i..($lines.Count - 1)])
  [IO.File]::WriteAllText($ini, ($out -join "`r`n")); [IO.File]::WriteAllText($cfg, (($c -join "`r`n") + "`r`n"), [Text.Encoding]::ASCII)
  Set-Live $skip
}
function Set-Live($skip) {
  # ambient-live.txt : sa ligne skip= coupe des programmes du jeu (larp relit le fichier toutes les 0,5 s) ; sans elle, rien n'est coupe.
  $l = @($liveRef -split "`r?`n" | Where-Object { $_ -and $_ -notmatch '^\s*skip\s*=' }); if ($skip) { $l += "skip=$skip" }
  [IO.File]::WriteAllText($live, (($l -join "`r`n") + "`r`n"), [Text.Encoding]::ASCII)
}
function Get-Times($lines) {
  # Lignes LARP_CARD_TIMES : temps de carte par image, et par pipeline dessine ("mesh X + pixel Y" -> ms, bandes par image).
  foreach ($l in $lines) { if ($l -match "larp_gpu::cardzones: the card's time by what ran.*?graphics queue ([\d.]+) ms in") {
      $o = [pscustomobject]@{ gfx = [double]$matches[1]; kinds = @{} }
      $part = ($l -split '; the draws of all pipelines')[0]
      foreach ($m in [regex]::Matches($part, 'draws: ([a-z]+ [0-9a-f]{16}(?: \+ [a-z]+ [0-9a-f]{16})*) ([\d.]+) \(')) { $o.kinds[$m.Groups[1].Value] = [double]$m.Groups[2].Value }
      $o } }
}
function Grab($name) {
  # Capture reduite a 160x90 en niveaux de gris, hors panneau de larp (en haut a droite) ; avec $name, l'enregistre aussi en 1280 de large.
  Add-Type -AssemblyName System.Drawing, System.Windows.Forms
  $r = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $b = New-Object Drawing.Bitmap $r.Width, $r.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.X, $r.Y, 0, 0, $b.Size); $g.Dispose()
  if ($name) { $w = 1280; $h = [int]($r.Height * $w / $r.Width); $s = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($s); $g.DrawImage($b, 0, 0, $w, $h); $g.Dispose(); $s.Save("$Sortie\$name.png", [Drawing.Imaging.ImageFormat]::Png); $s.Dispose() }
  $t = New-Object Drawing.Bitmap 160, 90; $g = [Drawing.Graphics]::FromImage($t); $g.DrawImage($b, 0, 0, 160, 90); $g.Dispose(); $b.Dispose()
  $px = New-Object 'int[]' (160 * 90)
  for ($y = 0; $y -lt 90; $y++) { for ($x = 0; $x -lt 160; $x++) { if ($x -ge 112 -and $y -lt 24) { $px[$y * 160 + $x] = -1 } else { $c = $t.GetPixel($x, $y); $px[$y * 160 + $x] = [int](($c.R + $c.G + $c.B) / 3) } } }
  $t.Dispose(); , $px
}
function Get-Change($a, $b) {
  # Part de l'image (en %) dont le gris change de plus de 20 sur 255 entre deux captures.
  $n = 0; $ch = 0; for ($i = 0; $i -lt $a.Count; $i++) { if ($a[$i] -ge 0) { $n++; if ([math]::Abs($a[$i] - $b[$i]) -gt 20) { $ch++ } } }
  [math]::Round(100.0 * $ch / [math]::Max(1, $n), 1)
}
function Wait-Fps($log, $k) {
  # Attend $k nouvelles lignes fps (une toutes les ~5 s) en bougeant la souris toutes les 10 s ; rend les lignes du log.
  $n0 = @(Get-Fps (Read-Log $log)).Count; $t = Get-Date; $j = [datetime]::MinValue
  while ($true) {
    if (((Get-Date) - $j).TotalSeconds -ge 10) { Keys 'm:4:0:1,w:60,m:-4:0:1'; $j = Get-Date }
    Start-Sleep -Milliseconds 800
    $lines = Read-Log $log
    if (@(Get-Fps $lines).Count -ge $n0 + $k -or ((Get-Date) - $t).TotalSeconds -gt (8 * $k + 20) -or -not (Get-Process larp -ErrorAction SilentlyContinue)) { return $lines }
  }
}
function Add-Note {
  # Suivi de l'essai, ligne par ligne ; un fichier lu au meme moment par un autre programme ne doit pas arreter la campagne.
  process { $t = $_; for ($k = 0; $k -lt 5; $k++) { try { [IO.File]::AppendAllText("$Sortie\coupes-suivi.txt", "$t`r`n"); break } catch { Start-Sleep -Milliseconds 300 } } }
}
function Cut-Loop($log, $name) {
  # Coupes en direct : classe les programmes de dessin par temps de carte (LARP_CARD_TIMES=<n> dans la config), puis coupe
  # les $Coupes plus lourds un par un (60 % de programmes pixel, 40 % de programmes mesh) : img/s, draws, temps de carte et
  # part de l'image qui change, sur 3 lignes fps apres une ligne ecartee. Une reference sans coupe tous les 4 essais. A la
  # fin, coupe ensemble ceux qui ne changent presque rien a l'image. Resultats : $Sortie\coupes.csv et une capture par coupe.
  # Attention : en direct, le tampon d'un programme coupe garde sa derniere image ; une coupe "invisible" se confirme par un
  # lancement avec la coupe posee avant (cle skip= d'une config).
  $mes = { param($ls) $f = @(Get-Fps $ls | Select-Object -Last 3); $g = @(Get-Times $ls | Select-Object -Last 3)
    [pscustomobject]@{ fps = [math]::Round(($f | Measure-Object fps -Average).Average, 2); draws = [int]($f | Measure-Object draws -Average).Average; gfx = [math]::Round(($g | Measure-Object gfx -Average).Average, 1) } }
  $lines = Wait-Fps $log 6
  $t = @(Get-Times $lines | Select-Object -Last 5); if (-not $t.Count) { return 'pas de temps de carte dans le log (LARP_CARD_TIMES absent de la config ?)' }
  $cost = @{}
  foreach ($o in $t) { foreach ($k in $o.kinds.Keys) { $ms = $o.kinds[$k] / $t.Count
      foreach ($s in ($k -split ' \+ ' | Where-Object { $_ -match '^(pixel|mesh) ' } | Select-Object -Unique)) { $cost[$s] = [double]$cost[$s] + $ms } } }
  $nPix = [int][math]::Ceiling($Coupes * 0.6)
  $cand = @($cost.GetEnumerator() | Where-Object { $_.Key -like 'pixel *' } | Sort-Object Value -Descending | Select-Object -First $nPix) +
  @($cost.GetEnumerator() | Where-Object { $_.Key -like 'mesh *' } | Sort-Object Value -Descending | Select-Object -First ($Coupes - $nPix))
  $a = Grab $null; Start-Sleep 5; $b = Grab "$name-00-reference"; $bruit = Get-Change $a $b
  $rows = New-Object Collections.ArrayList; $refs = New-Object Collections.ArrayList
  $m = & $mes $lines; [void]$refs.Add([pscustomobject]@{ i = 0; fps = $m.fps; gfx = $m.gfx; draws = $m.draws })
  "{0:HH:mm:ss} reference : {1} img/s, {2} draws, carte {3} ms ; bruit de l'image {4} % ; {5} candidats" -f (Get-Date), $m.fps, $m.draws, $m.gfx, $bruit, $cand.Count | Add-Note
  $i = 0
  foreach ($c in $cand) {
    if (-not (Get-Process larp -ErrorAction SilentlyContinue)) { break }
    $i++; $sorte, $hash = $c.Key -split ' '
    $img0 = Grab $null
    Set-Live $hash; $m = & $mes (Wait-Fps $log 4)
    $img1 = Grab ("{0}-{1:00}-{2}-{3}" -f $name, $i, $sorte, $hash)
    Set-Live ''
    $row = [pscustomobject]@{ i = $i; sorte = $sorte; hash = $hash; ms_base = [math]::Round($c.Value, 2); fps = $m.fps; fps_ref = 0.0; gain_pct = 0.0; draws = $m.draws; carte_ms = $m.gfx; carte_ref = 0.0; image_pct = (Get-Change $img0 $img1) }
    [void]$rows.Add($row)
    "{0:HH:mm:ss} {1,2} {2,-5} {3} : {4} ms au depart ; coupe : {5} img/s, {6} draws, carte {7} ms, image changee a {8} %" -f (Get-Date), $i, $sorte, $hash, $row.ms_base, $m.fps, $m.draws, $m.gfx, $row.image_pct | Add-Note
    if ($i % 4 -eq 0 -or $i -eq $cand.Count) { $m = & $mes (Wait-Fps $log 4); [void]$refs.Add([pscustomobject]@{ i = $i; fps = $m.fps; gfx = $m.gfx; draws = $m.draws })
      "{0:HH:mm:ss} reference : {1} img/s, {2} draws, carte {3} ms" -f (Get-Date), $m.fps, $m.draws, $m.gfx | Add-Note } else { Start-Sleep 4 }
  }
  foreach ($row in $rows) { $p = @($refs | Where-Object { $_.i -lt $row.i } | Select-Object -Last 1) + @($refs | Where-Object { $_.i -ge $row.i } | Select-Object -First 1)
    $row.fps_ref = [math]::Round(($p | Measure-Object fps -Average).Average, 2); $row.carte_ref = [math]::Round(($p | Measure-Object gfx -Average).Average, 1)
    $row.gain_pct = [math]::Round(100 * ($row.fps / $row.fps_ref - 1), 1) }
  # Ensemble : les coupes qui ne changent pas l'image plus que son bruit, et qui ne font pas perdre d'images.
  $seuil = [math]::Max(2 * $bruit, $bruit + 1.0)
  $inv = @($rows | Where-Object { $_.image_pct -le $seuil -and $_.gain_pct -ge 0 })
  if ($inv.Count -ge 2 -and (Get-Process larp -ErrorAction SilentlyContinue)) {
    $img0 = Grab $null; Set-Live (($inv | ForEach-Object { $_.hash }) -join ','); $m = & $mes (Wait-Fps $log 5)
    $img1 = Grab "$name-99-ensemble"; Set-Live ''; $r = & $mes (Wait-Fps $log 4)
    $row = [pscustomobject]@{ i = 99; sorte = 'ensemble'; hash = (($inv | ForEach-Object { $_.hash }) -join '+'); ms_base = [math]::Round(($inv | Measure-Object ms_base -Sum).Sum, 2); fps = $m.fps; fps_ref = $r.fps; gain_pct = [math]::Round(100 * ($m.fps / $r.fps - 1), 1); draws = $m.draws; carte_ms = $m.gfx; carte_ref = $r.gfx; image_pct = (Get-Change $img0 $img1) }
    [void]$rows.Add($row)
    "{0:HH:mm:ss} ensemble de {1} coupes : {2} img/s contre {3} ({4} %), {5} draws, carte {6} ms contre {7}, image changee a {8} %" -f (Get-Date), $inv.Count, $m.fps, $r.fps, $row.gain_pct, $m.draws, $m.gfx, $r.gfx, $row.image_pct | Add-Note
  }
  for ($k = 0; $k -lt 5; $k++) { try { $rows | Export-Csv "$Sortie\coupes.csv" -NoTypeInformation -Force; break } catch { Start-Sleep 1 } }
  "{0} coupes essayees, bruit de l'image {1} %, {2} sans effet visible" -f ($rows | Where-Object { $_.i -lt 99 }).Count, $bruit, $inv.Count
}
function Run($name, $kv) {
  Stop-Game; Restore-Save; Set-Config $kv
  $before = @(Get-ChildItem "$Larp\logs" -Filter 'larp-*.log' | Select-Object -ExpandProperty Name)
  Start-Process -FilePath 'cmd.exe' -ArgumentList '/c', "`"$Larp\Jouer-GTX10.cmd`"" -WorkingDirectory $Larp -WindowStyle Minimized
  $t0 = Get-Date; $log = $null; $state = 'lancement'; $enters = 0; $lastEnter = [datetime]::MinValue; $inGame = $null; $ready = $false
  while (((Get-Date) - $t0).TotalSeconds -lt 420) {
    Start-Sleep 3
    if (-not $log) { $n = Get-ChildItem "$Larp\logs" -Filter 'larp-*.log' | Where-Object { $_.Name -notin $before } | Sort-Object LastWriteTime | Select-Object -Last 1; if ($n) { $log = $n.FullName; $vu = Get-Date } else { continue } }
    if (-not (Get-Process larp -ErrorAction SilentlyContinue) -and ((Get-Date) - $vu).TotalSeconds -gt 15) { return [pscustomobject]@{ nom = $name; etat = "plante ($state)"; log = $log } }
    $lines = Read-Log $log
    if (-not $ready -and ($lines -match 'the title gets its input')) { $ready = $true }
    $f = @(Get-Fps $lines); if (-not $f.Count) { continue }
    $last = $f[-1]
    if ($f.Count -ge 3 -and -not (@($f[-3..-1]) | Where-Object { $_.draws -lt 300 })) { $inGame = Get-Date; break }
    if ($ready -and $last.draws -ge 5 -and $last.draws -le 30 -and ((Get-Date) - $lastEnter).TotalSeconds -gt 20 -and $enters -lt 6) { $state = 'selecteur'; Keys 'd:0D,w:300,u:0D'; $enters++; $lastEnter = Get-Date }
    elseif ($enters -gt 0) { $state = 'chargement' }
  }
  if (-not $inGame) { return [pscustomobject]@{ nom = $name; etat = "pas entre en jeu ($state, $enters Entree)"; log = $log } }
  $charge = [int]((Get-Date) - $t0).TotalSeconds
  # Pose puis mesure ; un petit aller-retour de souris toutes les 12 s evite la camera d'inactivite.
  $end = (Get-Date).AddSeconds($Pose); while ((Get-Date) -lt $end) { Keys 'm:4:0:1,w:60,m:-4:0:1'; Start-Sleep 12 }
  if ($Coupes -gt 0) { $bilan = Cut-Loop $log $name
    return [pscustomobject]@{ nom = $name; etat = 'ok'; n = 0; fps = 0; fps_med = 0; fps_min = 0; draws = 0; carte = 0; p99 = 0; vram = 0; charge_s = $charge; avert = $bilan; vue = ''; log = (Split-Path $log -Leaf); cles = $kv } }
  $n0 = @(Get-Fps (Read-Log $log)).Count
  $end = (Get-Date).AddSeconds($Mesure); while ((Get-Date) -lt $end) { Keys 'm:4:0:1,w:60,m:-4:0:1'; Start-Sleep 12 }
  $lines = Read-Log $log; $f = @(Get-Fps $lines); $m = @($f[$n0..($f.Count - 1)])
  $p99 = @($lines | Where-Object { $_ -match 'times between presents' } | Select-Object -Last ([math]::Max(1, $m.Count)) | ForEach-Object { if ($_ -match '99th ([\d.]+)') { [double]$matches[1] } })
  $vram = @($lines | Where-Object { $_ -match "the card's own in use (\d+) MB" } | Select-Object -Last 1 | ForEach-Object { [int]$matches[1] })
  $set = ($lines | Where-Object { $_ -match 'is not a value of|unknown key' } | Select-Object -First 2) -join ' / '
  $vue = Shot $name
  $alive = [bool](Get-Process larp -ErrorAction SilentlyContinue)
  [pscustomobject]@{ nom = $name; etat = $(if ($alive) { 'ok' } else { 'plante (mesure)' }); n = $m.Count
    fps = [math]::Round((($m | Measure-Object fps -Average).Average), 2); fps_med = (Med $m.fps); fps_min = ($m | Measure-Object fps -Minimum).Minimum
    draws = (Med $m.draws); carte = (Med $m.busy); p99 = (Med $p99); vram = $(if ($vram.Count) { $vram[0] } else { 0 }); charge_s = $charge; avert = $set; vue = $vue; log = (Split-Path $log -Leaf); cles = $kv }
}
try {
  foreach ($c in $Configs) {
    $name, $kv = $c.Split('|', 2)
    $r = Run $name $kv
    if ($r.etat -ne 'ok') { "{0} : {1}, nouvel essai" -f $name, $r.etat; $r | Export-Csv "$Sortie\echecs.csv" -Append -NoTypeInformation -Force; $r = Run $name $kv }
    $r | Add-Member NoteProperty heure (Get-Date -Format 'HH:mm')
    for ($k = 0; $k -lt 5; $k++) { try { $r | Export-Csv "$Sortie\resultats.csv" -Append -NoTypeInformation -Force; break } catch { Start-Sleep 1 } }
    "{0,-22} {1,-10} {2,5} img/s (med {3}, min {4})  draws {5}  carte {6}%  p99 {7} ms  {8}" -f $r.nom, $r.etat, $r.fps, $r.fps_med, $r.fps_min, $r.draws, $r.carte, $r.p99, $r.avert
  }
} finally {
  Stop-Game; Restore-Save
  [IO.File]::WriteAllText($ini, $iniRef); [IO.File]::WriteAllText($cfg, $cfgRef, [Text.Encoding]::ASCII); [IO.File]::WriteAllText($live, $liveRef, [Text.Encoding]::ASCII)
  'Sauvegarde, settings.ini, config-gtx10.cmd et ambient-live.txt remis.'
}
