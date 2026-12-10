param(
  [string[]]$Configs = @('ref|'),
  [string]$Larp = 'C:\Larp',
  [string]$Echelle = 'native',
  [int]$Pose = 30,
  [int]$Mesure = 60,
  [string]$Sortie = 'C:\Larp\campagne'
)
# Campagne de mesures : pour chaque config "nom|cle=valeur;cle=valeur", remet la meme sauvegarde, ecrit les cles dans
# settings.ini (ou dans config-gtx10.cmd pour les cles GTX10_*), lance le jeu, passe le selecteur de profil, attend
# l'entree en jeu, laisse poser $Pose s puis releve pendant $Mesure s les lignes "fps" du log. Ferme le jeu, passe a la
# suivante. Resultats : $Sortie\resultats.csv et une capture d'ecran par essai. Remet a la fin la sauvegarde,
# settings.ini et config-gtx10.cmd tels qu'ils etaient. Ne pas toucher au PC pendant la campagne.
$ErrorActionPreference = 'Stop'
$data = Get-ChildItem "$Larp\data" -Directory | Select-Object -First 1 -ExpandProperty FullName
$ini = "$data\settings.ini"; $cfg = "$Larp\config-gtx10.cmd"
$snap = "$Sortie\sauvegarde"; New-Item -ItemType Directory -Force $Sortie | Out-Null
$iniRef = [IO.File]::ReadAllText($ini); $cfgRef = [IO.File]::ReadAllText($cfg)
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
  $lines = @($iniRef -split "`r?`n"); $extra = @("upscaler_mode = $Echelle")
  $c = @($cfgRef -split "`r?`n" | Where-Object { $_ -and $_ -notmatch 'GTX10_MANETTE=|GTX10_OMBRES=|LARP_CARD_TIMES' }) + 'set "GTX10_MANETTE=0"'
  foreach ($p in ($kv -split ';' | Where-Object { $_ })) { $k, $v = $p.Split('=', 2)
    if ($k -like 'GTX10_*' -or $k -like 'LARP_*') { $c += "set `"$k=$v`"" } elseif ($k -eq 'upscaler_mode') { $extra[0] = "upscaler_mode = $v" } else { $extra += "$k = $v" } }
  $keys = $extra | ForEach-Object { ($_ -split '=')[0].Trim() }
  $lines = @($lines | Where-Object { $k = ($_ -split '=')[0].Trim(); $k -notin $keys })
  $i = [array]::IndexOf($lines, '[picture]'); if ($i -lt 0) { $i = $lines.Count }
  $out = @($lines[0..($i - 1)] | Where-Object { $_ -ne $null }) + $extra + '' + @($lines[$i..($lines.Count - 1)])
  [IO.File]::WriteAllText($ini, ($out -join "`r`n")); [IO.File]::WriteAllText($cfg, (($c -join "`r`n") + "`r`n"), [Text.Encoding]::ASCII)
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
    $r | Add-Member NoteProperty heure (Get-Date -Format 'HH:mm') -PassThru | Export-Csv "$Sortie\resultats.csv" -Append -NoTypeInformation -Force
    "{0,-22} {1,-10} {2,5} img/s (med {3}, min {4})  draws {5}  carte {6}%  p99 {7} ms  {8}" -f $r.nom, $r.etat, $r.fps, $r.fps_med, $r.fps_min, $r.draws, $r.carte, $r.p99, $r.avert
  }
} finally {
  Stop-Game; Restore-Save
  [IO.File]::WriteAllText($ini, $iniRef); [IO.File]::WriteAllText($cfg, $cfgRef, [Text.Encoding]::ASCII)
  'Sauvegarde, settings.ini et config-gtx10.cmd remis.'
}
