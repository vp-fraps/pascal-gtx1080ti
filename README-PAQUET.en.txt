GTX10 pack for larp - GTX 1080 Ti edition (fork), v1.2
======================================================
(Francais : LISEZ-MOI-GTX10.txt)

This package comes from the fork https://github.com/vp-fraps/pascal-gtx1080ti, not from the original pack
(https://github.com/cicicitroen/pascal-gtx10). The fork's v1.2 goes with larp 1.3.1, like v1.1
(v1.0 with larp 1.3.0; the original pack v1.2, a different package, with 1.2.6).
New in v1.2: all vegetation is drawn (tree leaves, hedges, bushes), about -10 % fps;
set "GTX10_FEUILLES=0" in config-gtx10.cmd gives back the v1.1 trees without leaves. The first
time, these programs compile while playing (short freezes). And two guards against "losing the card" (game closes, "device removed"): "alias" copies
redone when the texture changed (larp PR #1998) and FSR dispatches larger than expected skipped (taken
from pascalvodka). They ran in game with no change to the picture or the speed; that they prevent this
crash is not proven yet. GTX10_COEURS=1 option for CPUs with more than 8 cores (off by default, no gain
measured).
On top of the original pack, all on by default: "optimized" far shadows (one frame in three, frozen in
between; F10 > Far shadows line), sound against crackling, settings taken from VODKA and larp PRs, Reflex
off, one queue, lighter meshemu shaders, launcher with gamepad and FSR sharpening (GTX10_NETTETE), crowd
and traffic density in F10. Details: the fork's README.

Cards
- Measured on a GTX 1080 Ti only (1920x1080 output, balanced scale).
- Original pack tested on a GTX 1080 8 GB: 15-22 fps.
- GTX 1070 Ti, 1070: should work in theory, no guarantee.
- GTX 1060 6 GB: unlikely. GTX 1060 3 GB, 1050 Ti, 1050: will not work
  (the game uses about 5 GB of video memory).

Install (step-by-step guide: GUIDE.en.md on the pack's page)
1. Download larp-v1.3.1-windows-FULL.zip (https://github.com/larpcity/larp/releases/tag/v1.3.1,
   the Windows NVIDIA one) and extract it to C:\ (it already holds a Larp folder -> C:\Larp).
   An SSD preferably; another drive works too (D:\Larp...: use its letter instead of C: from then on).
2. Extract this zip INTO C:\Larp (replace files: bin\larp.exe, bin\d3d12.dll and bin\shader-replace are replaced).
3. Run Jouer-GTX10.cmd ("Jouer" means "Play"). The first run asks for:
   - the language: F = French (default), E = English;
   - the game folder (the one with game_scarlett_master.exe): open it in File Explorer and drag it
     into the black window, then press Enter. The game must be original, not modified by AMRIATO
     (its launcher changes the exe and leaves the original as .stock): otherwise larp refuses it;
   - the keyboard: A = AZERTY, Q = QWERTY;
   - the controls: K = keyboard and mouse, G = gamepad (its buttons on screen).
   Answers are kept in config-gtx10.cmd (delete it to be asked again).

Updating from v1.1
1. With the game closed, extract this zip into C:\Larp, replacing files. config-gtx10.cmd, data\ and
   ambient-live.txt are not touched.
2. If you had put your own FSR 4 DLL in bin\fsr: copy it back (the zip puts the FSR 3.1 one back).
3. The first launch remakes pipelines in the background: about 3 min before being in game on a
   GTX 1080 Ti, and a few small hitches at first.

Updating from v1.0
1. With the game closed, rename C:\Larp to C:\Larp-old.
2. Do steps 1 and 2 again (larp 1.3.1, then this zip).
3. Copy from C:\Larp-old into C:\Larp: data\ (saves, settings), cache\, config-gtx10.cmd and
   ambient-live.txt. Optional: bin\meshemu\dump and bin\meshemu\cache.
4. In config-gtx10.cmd, remove set "GTX10_OMBRES=far" if it is there (otherwise: light shadows).

First launch
- larp compiles about 60,000 pipelines for the card (counter at the top of the screen): 30 min to 2.5 hours,
  only once (and again after a driver update). Then the profile screen: Enter.
- After updating from v1.0, larp 1.3.1 translates everything again: as long as a first launch, sometimes
  longer. "Jouer-GTX10.cmd precompile" does it without entering the game.
- During that wait 6 threads compile, in game 2. If the first launch crashes: set
  GTX10_THREADS_MENU=2 in config-gtx10.cmd and run again (what is compiled is kept).
- Hitches of a few seconds in game go away once the scenery has been seen once.
- If EVERY start stays long: the NVIDIA driver's shader cache is full (8 GB). With the game closed:
  NVIDIA Control Panel > 3D Settings > Manage 3D settings > Global Settings > Shader Cache Size:
  100 GB or Unlimited, then Apply.
- No game files are shipped or modified.
- Gamepad: GTX10_MANETTE=1 in config-gtx10.cmd (add the line if missing) = the pad's buttons on
  screen. PlayStation pad: add SDL3.dll (SDL 3) to bin\. Xbox pad: nothing else to do.

In game
- F10: larp menu (graphics, render scale, far shadows, language, controls). After F10, press F6 to give
  the mouse back to the game.
- F10 > Far shadows: optimized (default), full or light (the fastest, mostly in the city: there, when the
  freeze does not recognise the frame, optimized shadows are redrawn every frame, with no gain).
- F9: performance panel.
- ambient-live.txt: lighting settings, applied without restarting (see docs\REGLAGES.md in the repository).
- To quit: close the game window.

Turning a pack setting off: add its line to config-gtx10.cmd (list in the comments of Jouer-GTX10.cmd
and in the README). If the game crashes, first:  set "LARP_DEFER_LISTS=0"
Recommended scale: balanced (F10 > Picture). Lower gains little.
Requirements: Windows 10/11 64-bit, recent NVIDIA driver, CPU with AVX2 (d3d12.dll),
tested with 32 GB of RAM and driver 581.80 (original pack), about 8 GB free on the drive (the pipelines
grow as you play).

Sources, build scripts and measurements: https://github.com/vp-fraps/pascal-gtx1080ti
(fork of https://github.com/cicicitroen/pascal-gtx10)
Licenses: larp and meshemu are GPL-3.0 (LICENSE-larp.txt, bin\meshemu\LICENSE);
FSR 3.1: AMD license (bin\fsr\license.md); DXC: bin\meshemu\tools\dxc-licenses.
