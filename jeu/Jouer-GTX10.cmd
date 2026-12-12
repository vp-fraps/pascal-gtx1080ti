@echo off
setlocal
title larp - pack GTX10 (cartes GTX 10 / Pascal)
rem Lanceur du pack GTX10. A placer dans le dossier Larp (a cote de bin\).
rem Premier lancement : demande le dossier du jeu, le clavier (AZERTY / QWERTY), clavier-souris ou manette et la langue (FR / EN),
rem puis les garde dans config-gtx10.cmd (a modifier a la main ou a supprimer pour reposer les questions).
rem "precompile" en argument : compile seulement les pipelines deja vus puis quitte.
rem "dred" en argument : diagnostic de plantage GPU (log plus detaille, ~25 %% d'img/s en moins).
set "LARP_ROOT=%~dp0"
if "%LARP_ROOT:~-1%"=="\" set "LARP_ROOT=%LARP_ROOT:~0,-1%"
if not exist "%LARP_ROOT%\config-gtx10.cmd" call :configurer || exit /b 1
call "%LARP_ROOT%\config-gtx10.cmd"
rem Threads de compilation pendant l'attente au menu (premier lancement) ; en jeu, toujours 2 (voir plus bas).
if not defined GTX10_THREADS_MENU set "GTX10_THREADS_MENU=6"
set "LARP_GAME_EXE=%GTX10_JEU%\game_scarlett_master.exe"
if not exist "%LARP_GAME_EXE%" ( echo Jeu introuvable / game not found : "%LARP_GAME_EXE%" & echo Supprime config-gtx10.cmd et relance / delete config-gtx10.cmd and start again. & pause & exit /b 1 )
rem larp ne connait qu'une version de l'exe du jeu : un autre lanceur (taille de rendu...) a pu le modifier.
set "GTX10_EXE_OK="
for /f %%h in ('powershell.exe -NoProfile -Command "(Get-FileHash -LiteralPath $env:LARP_GAME_EXE -Algorithm SHA256).Hash"') do if /i "%%h"=="E95020B2FA4A721DB3DF59FDECF75621730AC559D8835252F6C3B658D5A08993" set "GTX10_EXE_OK=1"
if not defined GTX10_EXE_OK goto :mauvaisexe
if not exist "%LARP_ROOT%\bin\larp.exe" ( echo bin\larp.exe introuvable / not found : extraire larp puis le pack dans ce dossier / extract larp then the pack here. & pause & exit /b 1 )
if /i "%GTX10_LANGUE%"=="en" (
  echo First start: larp compiles about 60,000 pipelines for your card, counter at the top of the screen.
  echo This takes from 30 minutes to 2.5 hours, only once. Leave it alone, then press Enter at the profile screen.
  echo If every start stays slow: NVIDIA Control Panel, Manage 3D settings, Shader Cache Size: 100 GB or Unlimited.
) else (
  echo Premier lancement : larp compile environ 60 000 pipelines pour ta carte, compteur en haut de l'ecran.
  echo Compte de 30 minutes a 2 h 30, une seule fois. Laisse faire, puis Entree a l'ecran des profils.
  echo Si chaque demarrage reste long : panneau NVIDIA, Gerer les parametres 3D, Taille du cache du shader : 100 Go ou Illimitee.
)

rem Carte : une partie de son nom (GTX 10 par defaut ; "1080", "1070"... si deux cartes GTX 10).
set "LARP_ADAPTER=%GTX10_CARTE%"
rem Langue de larp (menu F10, panneau, messages) : fr ou en.
set "LARP_LANGUAGE=%GTX10_LANGUE%"
rem Commandes : GTX10_MANETTE=1 dans config-gtx10.cmd = manette, ses boutons affiches a l'ecran (Xbox, ou
rem PlayStation avec SDL3.dll) ; sinon clavier-souris et touches du clavier affichees. Le clavier marche dans les deux cas.
if "%GTX10_MANETTE%"=="1" (
  set "LARP_CONTROLS=pad"
  set "LARP_PROMPTS=auto"
) else (
  set "LARP_CONTROLS=mnk"
  set "LARP_PROMPTS=keys"
)
rem Clavier : controls-azerty.ini (ZQSD) ou controls-qwerty.ini (WASD).
set "LARP_CONTROLS_INI=%LARP_ROOT%\controls-%GTX10_CLAVIER%.ini"
set "LARP_MOUSE_CAMERA=direct"
set "LARP_KEYBOARD_DRIVING=1"
set "LARP_VEHICLE_AUTO_CENTER=0"
set "LARP_DISPLAY_MODE=borderless"

rem Sortie 1920x1080 : jamais 1280x720 (le FSR4 du jeu exige 1920x1080 et le jeu plante).
set "LARP_RESOLUTION=1920x1080"
rem v1.2 : toute la vegetation est dessinee (feuillages des arbres, haies, buissons ; environ -10 % d'img/s sur une GTX 1080 Ti).
rem GTX10_FEUILLES=0 dans config-gtx10.cmd ecarte comme la v1.1 ces 34 programmes mesh les plus lourds (arbres, traces ; leurs ombres restent).
set "LARP_LEAVE_OUT="
if "%GTX10_FEUILLES%"=="0" set "LARP_LEAVE_OUT=731a39171b568298,0689ff63c4110813,0bd4d80ad23b106b,0f50af1be3633c5d,0f879447719307b5,1b452f915a65af31,1da5c48360826443,1fa93fcea4869fa8,21bd00836e1dfae5,2261729d62078bd2,2eae3bf926b79044,42b6510162772158,43f1eb1e02831859,45f081396c2c59ba,5611868d96681884,65f77591e75b781c,66516eaaae261850,89a622617919c92a,93b71ecaee341239,969b0dc13fe4d6a0,99f5de5ca3f68845,adc5c689b0552cc2,b70dfc8aaa0649f6,cf9a75aeef0b1088,d1851dbae229da40,d62bc405f614313a,d9b6b0349db3f236,e448056c76f7cba9,e4bb2bfc0f37588a,f607be37ee4fba77,f9c79a2d484bd75a,fca4fd326dbece4d,fcb7cd662bb7c0fb,ff2afa5e9a460ff0"
rem Essai : GTX10_FEUILLES_SANS=hash,hash dans config-gtx10.cmd remplace la liste ci-dessus (ne retire que ceux-la).
if defined GTX10_FEUILLES_SANS set "LARP_LEAVE_OUT=%GTX10_FEUILLES_SANS%"
rem Upscaler FSR 3.1 d'AMD (bin\fsr) a la place du FSR4 du jeu (image noire). Echelle : F10 > Image > Upscaler mode.
set "LARP_FSR_PATH=%LARP_ROOT%\bin\fsr"
set "LARP_UPSCALER=fsr"
set "LARP_SHARPENING=0.5"
rem Nettete de FSR (off, 0.1 a 1 ; 0.5 ici) : GTX10_NETTETE=0.2 dans config-gtx10.cmd pour une image plus douce.
if defined GTX10_NETTETE set "LARP_SHARPENING=%GTX10_NETTETE%"
rem Runtime D3D12 : l'Agility SDK 1.620 du zip larp (bin\D3D12), indispensable sous Windows 10 (son runtime n'a pas les
rem barrieres "enhanced"). Le plantage "a host command list did not close" qu'il donnait venait de meshemu (listes non
rem accrochees : DispatchMesh partait au pilote), corrige dans le d3d12.dll du pack d'origine v1.1. LARP_AGILITY=0 reprend le
rem runtime de Windows (Windows 11 seulement).
set "LARP_AGILITY="
rem Sans ray tracing materiel : chaque rayon rate (pas de taches arc-en-ciel).
set "LARP_RT_MISS=1"
rem 3 programmes d'eclairage indirect qui parcourent des structures RT que rien ne construit (grain blanc en interieur).
set "LARP_SKIP_PIPELINES=f22a76fcb967ee59,b58eb3ca6ee46427,f607780aa8e502d0"
rem Programmes de plus a sauter, pour un essai : GTX10_SAUTER_PLUS=hash,hash dans config-gtx10.cmd (ajoutes a la liste).
if defined GTX10_SAUTER_PLUS set "LARP_SKIP_PIPELINES=%LARP_SKIP_PIPELINES%,%GTX10_SAUTER_PLUS%"
set "LARP_CACHE_DIR=%LARP_ROOT%\cache"
set "LARP_DATA_DIR=%LARP_ROOT%\data"
set "LARP_SHADER_REPLACE=%LARP_ROOT%\bin\shader-replace"
rem Panneau de performance (F9 le masque / le remet).
set "LARP_PERF_OVERLAY=1"
rem Coin du panneau : pas impose ici, pour qu'on le choisisse dans F10 > HUD et stats > Coin du panneau
rem (en haut a gauche par defaut ; en haut a droite, il cachait l'argent du jeu).
rem Panneau court par defaut. GTX10_MEMOIRE=1 dans config-gtx10.cmd : il montre en plus la memoire de la carte par
rem categorie (textures, geometrie, copies de la memoire du jeu, tas graphique...), une barre chacune, et le nombre
rem de pipelines. Affichage seulement. (LARP_PERF_OVERLAY_COMPACT=0 pose dans config-gtx10.cmd fait de meme.)
if "%GTX10_MEMOIRE%"=="1" set "LARP_PERF_OVERLAY_COMPACT=0"
if not defined LARP_PERF_OVERLAY_COMPACT set "LARP_PERF_OVERLAY_COMPACT=1"
rem En jeu, 2 threads de compilation : au-dela, le pilote des GTX 10 a plante (nvwgf2umx.dll).
rem Pendant l'attente au menu (premier lancement), GTX10_THREADS_MENU (6 ; 2 si ce premier lancement plante).
set "LARP_PRELOAD_THREADS=2"
set "LARP_PRELOAD_THREADS_MENU=%GTX10_THREADS_MENU%"
rem Un pipeline mesh neuf ne fige plus l'image : l'objet apparait quelques images plus tard.
set "LARP_ASYNC_MESH=20"
rem === Reglages du pack v1.1, tous allumes par defaut (ceux d'une GTX 1080 Ti qui tourne) ===
rem Pour en couper un : la ligne indiquee dans config-gtx10.cmd (supprimer la ligne pour revenir au defaut).
rem Une ligne "set X=" vide ne coupe rien : elle rend le defaut. Mettre 0 (ou off, quand c'est dit).
rem
rem Ombres lointaines du soleil (2 cascades sur 4), comme F10 > Ombres lointaines :
rem   GTX10_OMBRES=optimisees (defaut) : redessinees une image sur 3, gelees avec l'atlas entre deux ;
rem   GTX10_OMBRES=far : allegees, sans les objets mesh ; GTX10_OMBRES=off : completes, a chaque image.
rem Un choix fait dans F10 passe avant le lanceur (garde dans settings.ini) ; F10 > "defaut" rend la main au lanceur.
rem En ville, si le gel ne reconnait pas l'image, les ombres sont dessinees en entier (pas de clignotement, pas de gain).
if not defined GTX10_OMBRES set "GTX10_OMBRES=optimisees"
if /i "%GTX10_OMBRES%"=="far" set "LARP_SKIP_SHADOW_MESH=far"
if /i "%GTX10_OMBRES%"=="optimisees" if not defined LARP_SHADOW_FAR_EVERY if not defined GTX10_OMBRES_RYTHME set "LARP_SHADOW_FAR_EVERY=3"
rem Rythme a la main, pour un essai : GTX10_OMBRES_RYTHME=2 ("3,keep=1" : a partir de la 2e cascade).
rem LARP_SHADOW_FAR_EVERY pose directement dans config-gtx10.cmd reste valable.
if defined GTX10_OMBRES_RYTHME set "LARP_SHADOW_FAR_EVERY=%GTX10_OMBRES_RYTHME%"
rem Avec un rythme, le gel (8e version) suit l'atlas : sans lui elles clignotent. LARP_SHADOW_FAR_FREEZE=0 pour le couper.
if defined LARP_SHADOW_FAR_EVERY if not defined LARP_SHADOW_FAR_FREEZE set "LARP_SHADOW_FAR_FREEZE=1"
rem
rem NVIDIA Reflex coupe : +5 %%. Pour le remettre : LARP_REFLEX=on.
if not defined LARP_REFLEX set "LARP_REFLEX=off"
rem Une seule file de commandes pour la carte : +4 a 5 %%. Pour revenir : LARP_ONE_QUEUE=0.
if not defined LARP_ONE_QUEUE set "LARP_ONE_QUEUE=1"
rem Shaders "corner" de meshemu alleges (bin\meshemu-corner-maj.ps1 les fait avant le lancement), image identique.
rem Pour revenir aux shaders d'origine : MESHEMU_CORNER_SET=off.
if not defined MESHEMU_CORNER_SET set "MESHEMU_CORNER_SET=lite"
if /i "%MESHEMU_CORNER_SET%"=="off" set "MESHEMU_CORNER_SET="
rem Memoire du son tenue en RAM (~250 Mo) : moins de crepitements en longue partie. Pour couper : LARP_AUDIO_LOCK=0.
if not defined LARP_AUDIO_LOCK set "LARP_AUDIO_LOCK=1"
rem
rem Repris de VODKA, d'opex et de PR de larp (detail : docs\NOTES.md du depot). Cote processeur : gain non prouve
rem sur GTX 1080 Ti (la carte y est le plafond), aucun plantage vu avec. En cas de plantage, couper d'abord
rem LARP_DEFER_LISTS, puis les autres un par un.
rem Listes de commandes traduites par des fils de larp (PR larp #3863). PREMIER SUSPECT si le jeu plante :
rem combinaison neuve avec larp 1.3.1 (#4219). Pour couper : LARP_DEFER_LISTS=0.
if not defined LARP_DEFER_LISTS set "LARP_DEFER_LISTS=1"
rem Tas de textures vides gardes, contre les pertes de la carte en longue partie. Pour couper : LARP_KEEP_EMPTY_HEAPS=0.
if not defined LARP_KEEP_EMPTY_HEAPS set "LARP_KEEP_EMPTY_HEAPS=1"
rem Barrieres autour des listes de tuiles de l'eclairage (PR larp #4576) : plus de tuiles noires. Pour couper : LARP_TILES_BARRIER=0.
if not defined LARP_TILES_BARRIER set "LARP_TILES_BARRIER=1"
rem Verrous des tas de descripteurs repartis sur 1 024 au lieu de 64. Pour couper : LARP_DESCRIPTOR_STRIPES=0.
if not defined LARP_DESCRIPTOR_STRIPES set "LARP_DESCRIPTOR_STRIPES=1"
rem Textures retrouvees par un cache propre a chaque fil. Pour couper : LARP_TEXTURE_AT_CACHE=0.
if not defined LARP_TEXTURE_AT_CACHE set "LARP_TEXTURE_AT_CACHE=1"
rem Tas graphique alimente en 8 morceaux, hors verrou (PR larp #3859). Pour couper : LARP_OPT_FEED_UNLOCKED=0.
if not defined LARP_OPT_FEED_UNLOCKED set "LARP_OPT_FEED_UNLOCKED=1"
rem Copies de tampons deja cherchees retenues, liste par liste. Pour couper : LARP_COPY_MEMO=0.
if not defined LARP_COPY_MEMO set "LARP_COPY_MEMO=1"
rem Liaison d'un pipeline sous un seul verrou (PR larp #2416). Pour couper : LARP_ONE_LOCK_BIND=0.
if not defined LARP_ONE_LOCK_BIND set "LARP_ONE_LOCK_BIND=1"
rem Tampons de chaque dessin gardes d'un dessin a l'autre (PR larp #2606). Pour couper : LARP_SCRATCH_REUSE=0.
if not defined LARP_SCRATCH_REUSE set "LARP_SCRATCH_REUSE=1"
rem Memoire des mips regardee une fois par image (PR larp #3035). Pour couper : LARP_MIPS_TRIM_ONCE=0.
if not defined LARP_MIPS_TRIM_ONCE set "LARP_MIPS_TRIM_ONCE=1"
rem Attentes du jeu : 50 microsecondes de boucle avant de dormir. Pour couper : LARP_WAIT_SPIN_US=0.
if not defined LARP_WAIT_SPIN_US set "LARP_WAIT_SPIN_US=50"
rem === Ajouts de la v1.2 ===
rem Contre la perte de la carte (Xid 13), allumes dans larp.exe : copies "alias" refaites quand la texture a change
rem (PR larp #1998), envois FSR plus grands que leur contexte ecartes (repris de pascalvodka). Pour couper :
rem LARP_ALIAS_RECHECK=0, LARP_FSR_CHECK=0. Le journal dit quand l'un d'eux agit.
rem Processeur a beaucoup de coeurs : GTX10_COEURS=1 donne 16 fils a la traduction des listes et 12 aux ombres
rem (8 et 6 sinon). Coupe par defaut : aucun gain mesure sur une GTX 1080 Ti a l'arret ; a essayer en ville.
if "%GTX10_COEURS%"=="1" if not defined LARP_LIST_THREADS set "LARP_LIST_THREADS=16"
if "%GTX10_COEURS%"=="1" if not defined LARP_WIDE_THREADS set "LARP_WIDE_THREADS=12"
rem Generation d'images (F10), a l'essai : LARP_FG_TURN_RESET=8 dans config-gtx10.cmd. Quand la camera tourne de plus
rem de 8 degres entre deux vraies images, les images generees montrent la vraie image au lieu d'une image etiree
rem (blocs etires sur un coup de souris ou un virage serre). Coupe par defaut ; sans effet sans generation d'images.
if /i "%~1"=="precompile" set "LARP_PRELOAD=1"
if /i "%~1"=="dred" set "LARP_D3D12_DRED=1"
rem Lumiere indirecte de substitution (sans RT materiel, les interieurs seraient noirs). Reglages en direct dans
rem ambient-live.txt (relu quand il change, sans relancer) : voir docs\REGLAGES.md.
set "LARP_AMBIENT=0.8"
set "LARP_AMBIENT_ASIDE=1"
set "LARP_AMBIENT_LIVE=%LARP_ROOT%\ambient-live.txt"
if not exist "%LARP_ROOT%\ambient-live.txt" copy /y "%LARP_ROOT%\ambient-live-defaut.txt" "%LARP_ROOT%\ambient-live.txt" >nul
rem Reglages graphiques conseilles pour une GTX 10, poses seulement s'il n'y a pas encore de settings.ini.
if not exist "%LARP_ROOT%\data\7952987A\settings.ini" (
  mkdir "%LARP_ROOT%\data\7952987A" 2>nul
  copy /y "%LARP_ROOT%\settings-gtx10.ini" "%LARP_ROOT%\data\7952987A\settings.ini" >nul
)
if not exist "%LARP_ROOT%\logs" mkdir "%LARP_ROOT%\logs"
rem Paires mesh vues aux parties precedentes converties en voie rapide "corner", puis leurs shaders alleges
rem (MESHEMU_CORNER_SET=lite) : quelques secondes, plusieurs minutes la premiere fois apres une mise a jour.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%LARP_ROOT%\bin\meshemu-corner-maj.ps1"
pushd "%LARP_ROOT%"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$log = Join-Path $env:LARP_ROOT ('logs\larp-{0:yyyyMMdd-HHmmss}.log' -f (Get-Date)); Write-Host ('Log : ' + $log); & (Join-Path $env:LARP_ROOT 'bin\larp.exe') run $env:LARP_GAME_EXE --console series-s --execute 2>&1 | ForEach-Object -Begin { $w = New-Object IO.StreamWriter($log, $false, (New-Object Text.UTF8Encoding($false))); $w.AutoFlush = $true } -Process { $s = [string]$_; $w.WriteLine($s); $s } -End { $w.Close() }; exit $LASTEXITCODE"
set "RC=%ERRORLEVEL%"
popd
if not "%RC%"=="0" pause
exit /b %RC%

:mauvaisexe
echo.
if /i "%GTX10_LANGUE%"=="en" (
  echo This game_scarlett_master.exe is not the version larp knows: another tool, AMRIATO for instance, modified it.
  echo If a game_scarlett_master.exe.stock sits next to it, that one is the original.
  echo Use a game folder whose exe is the original, then delete config-gtx10.cmd and start again.
  echo Folder given: "%GTX10_JEU%"
) else (
  echo Ce game_scarlett_master.exe n'est pas la version que larp connait : un autre outil, AMRIATO par exemple, l'a modifie.
  echo S'il y a un game_scarlett_master.exe.stock a cote, c'est lui l'original.
  echo Utilise un dossier du jeu avec l'exe d'origine, puis supprime config-gtx10.cmd et relance.
  echo Dossier donne : "%GTX10_JEU%"
)
echo.
pause
exit /b 1

:configurer
echo.
echo  === Pack GTX10 : premiere configuration / first setup ===
echo.
choice /c FE /t 15 /d F /m "Langue / language : [F]rancais, [E]nglish (F dans 15 s / F in 15 s)"
if errorlevel 2 ( set "LANGUE=en" ) else ( set "LANGUE=fr" )
if "%LANGUE%"=="en" (
  set "Q_JEU=Game folder, the one with game_scarlett_master.exe - you can drag it here: "
  set "Q_RIEN=No folder given."
  set "Q_PAS=game_scarlett_master.exe not found in"
  set "Q_CLAVIER=Keyboard: [A]ZERTY, [Q]WERTY - QWERTY in 15 s"
  set "Q_DEF=Q"
  set "Q_MANETTE=Controls: [K]eyboard and mouse, [G]amepad - keyboard in 15 s"
  set "Q_TOUCHES=KG"
  set "Q_FAIT=Setup saved in config-gtx10.cmd - delete it to answer again."
) else (
  set "Q_JEU=Dossier du jeu, celui qui contient game_scarlett_master.exe - tu peux le glisser ici : "
  set "Q_RIEN=Aucun dossier donne."
  set "Q_PAS=game_scarlett_master.exe introuvable dans"
  set "Q_CLAVIER=Clavier : [A]ZERTY, [Q]WERTY - AZERTY dans 15 s"
  set "Q_DEF=A"
  set "Q_MANETTE=Commandes : [C]lavier-souris, [M]anette - clavier dans 15 s"
  set "Q_TOUCHES=CM"
  set "Q_FAIT=Configuration gardee dans config-gtx10.cmd - le supprimer pour reposer les questions."
)
echo.
set "JEU="
set /p "JEU=%Q_JEU%"
if not defined JEU ( echo %Q_RIEN% & pause & exit /b 1 )
set "JEU=%JEU:"=%"
if "%JEU:~-1%"=="\" set "JEU=%JEU:~0,-1%"
if not exist "%JEU%\game_scarlett_master.exe" ( echo %Q_PAS% "%JEU%" & pause & exit /b 1 )
echo.
choice /c AQ /t 15 /d %Q_DEF% /m "%Q_CLAVIER%"
if errorlevel 2 ( set "CLAVIER=qwerty" ) else ( set "CLAVIER=azerty" )
echo.
choice /c %Q_TOUCHES% /t 15 /d %Q_TOUCHES:~0,1% /m "%Q_MANETTE%"
if errorlevel 2 ( set "MANETTE=1" ) else ( set "MANETTE=0" )
> "%LARP_ROOT%\config-gtx10.cmd" (
  echo rem Configuration du pack GTX10 ^(supprimer ce fichier pour reposer les questions^).
  echo set "GTX10_JEU=%JEU%"
  echo set "GTX10_CLAVIER=%CLAVIER%"
  echo rem Manette : 1 = boutons de la manette a l'ecran, 0 = touches du clavier / gamepad: 1 = pad buttons on screen, 0 = keyboard keys
  echo set "GTX10_MANETTE=%MANETTE%"
  echo set "GTX10_LANGUE=%LANGUE%"
  echo set "GTX10_CARTE=GTX 10"
  echo rem Threads de compilation au premier lancement : 2 si celui-ci plante / 2 if the first start crashes.
  echo set "GTX10_THREADS_MENU=6"
  echo rem Ombres lointaines : optimisees, far ^(allegees^) ou off ^(completes^) ; F10 passe avant / far shadows: optimisees, far ^(light^) or off ^(full^); F10 comes first
  echo set "GTX10_OMBRES=optimisees"
  echo rem Les autres reglages du pack sont allumes par Jouer-GTX10.cmd ; pour en couper un, ajouter ici la ligne donnee dans ses commentaires, par exemple :
  echo rem The pack's other settings are on in Jouer-GTX10.cmd; to turn one off, add here the line given in its comments, for instance:
  echo rem set "LARP_DEFER_LISTS=0"
  echo rem Processeur a plus de 8 coeurs : retirer "rem" pour plus de fils / more than 8 cores: remove "rem" for more threads
  echo rem set "GTX10_COEURS=1"
)
echo %Q_FAIT%
exit /b 0
