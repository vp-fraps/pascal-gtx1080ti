# GTX10 pack for the GTX 1080 Ti

*[Français](README.md)*

Fork of [cicicitroen/pascal-gtx10](https://github.com/cicicitroen/pascal-gtx10), the pack that makes the game playable with [larp](https://github.com/larpcity/larp) on NVIDIA GTX 10 cards. This fork is about the **GTX 1080 Ti**: settings measured on that card, and what goes with them.

## Install

**Ready-to-use package, v1.2** (larp 1.3.1, the GTX10 patch, "optimized" far shadows, the settings taken from VODKA, two guards against losing the card, the launcher and the rest): in this fork's [Releases](../../releases), with its SHA-256. It goes on top of larp **1.3.1**; the release page gives the steps. Built by `outils/paquet.ps1`, measured on a GTX 1080 Ti only. v1.1 (larp 1.3.1) and v1.0 (larp 1.3.0) stay in the Releases.

It installs in three steps: [step by step below](#install-step-by-step); from v1.1, [one step](#updating-from-v11); from v1.0, see [updating](#updating-from-v10). With the original pack, you can also take only part of it:
- **Recommended settings only** ([below](#recommended-settings-on-a-gtx-1080-ti)): `GTX10_OMBRES=far`, `LARP_REFLEX` and `LARP_ONE_QUEUE` already work with the original pack v1.2. Nothing to build: add the lines to `config-gtx10.cmd`.
- **Launcher** (gamepad, sharpening): replace `C:\Larp\Jouer-GTX10.cmd` with [`jeu/Jouer-GTX10.cmd`](jeu/Jouer-GTX10.cmd), then delete `config-gtx10.cmd` so the launcher asks its questions again. It turns on settings only this fork's exe knows; an exe that does not know them ignores them.
- **larp 1.3.1 and the rest**: build (`outils/compiler-larp.ps1`, `outils/compiler-meshemu.ps1`, see [docs/COMPILER.md](docs/COMPILER.md)), then replace `bin\larp.exe`, `bin\d3d12.dll` **and the `bin\shader-replace` folder** (rebuilt by the build in `larp\target\shader-replace`: another exe's folder makes some game programs refused). `outils/paquet.ps1` gathers it all. You need Rust, the Visual Studio C++ Build Tools and a recent DXC (Windows SDK 10.0.22621 or later; an older SDK rejects HLSL 2021: then point `$env:DXC` to a recent [DXC](https://github.com/microsoft/DirectXShaderCompiler/releases)). On first start larp translates its shaders again, then compiles its pipelines again (larp 1.3.1 changed their format).

## What this fork adds

Everything is in the `main` branch. Since v1.1, **everything below is on by default** in the launcher, unless stated; each setting is turned off by one line in `config-gtx10.cmd`, given as a comment in [`jeu/Jouer-GTX10.cmd`](jeu/Jouer-GTX10.cmd) (and [below](#turning-a-setting-off)).

**Full vegetation** (v1.2): tree foliage, hedges and bushes are drawn, where v1.0 and v1.1 left out the 34 heaviest programs (trees without leaves, issues #7 and #8). Cost measured on a GTX 1080 Ti: about 10 % of frames per second (19.0 against 21 fps; 3 to 6 ms of card time per frame). The first time, these programs compile while playing (short freezes). `set "GTX10_FEUILLES=0"` gives the v1.1 behaviour back.

**Launcher**
- **Gamepad**: the launcher asks "Keyboard and mouse or Gamepad"; with the gamepad, its buttons are shown on screen (offered to the original pack).
- **FSR sharpening**: `GTX10_NETTETE=0.2` (from `off` to `1`, 0.5 by default) for a softer picture (offered to the original pack).

**larp 1.3.1** (instead of 1.2.6 in the original pack, 1.3.0 in v1.0), GTX10 patch ported, plus:
- **"Optimized" far shadows**: the sun's two far shadow cascades redrawn one frame in three, their constants frozen with the atlas in between (8th version of the freeze). **F10 > Far shadows** line, live: full, optimized, light (without mesh objects, the former `GTX10_OMBRES=far`). The choice made in F10 comes before the launcher's.
- **Sound**: XMA decoded ahead, decoder at high priority, Opus and reverb on their own threads (taken from VODKA and larp PR #3858), sound memory kept in RAM (`LARP_AUDIO_LOCK`): against crackling when many sounds start.
- **Settings taken from VODKA, opex and larp PRs still open**, for the processor and stability: command lists translated on worker threads (`LARP_DEFER_LISTS`), empty texture heaps kept, barriers around the lighting tiles, descriptor locks spread out, per-thread texture cache, heap feed outside the lock, copies remembered, pipeline binding under one lock, draw buffers kept, mips checked once a frame, short spin before waiting. Their gain is not proven on a 1080 Ti, where the card stays the limit; measurements and sources: [docs/NOTES.md](docs/NOTES.md) (in French).
- **Crowd and traffic density** adjustable in game (F10), denormals flushed to zero (taken from VODKA).
- **Against losing the card** (v1.2; the game closes on "device removed", Xid 13 in the Windows event log): "alias" copies redone when the texture behind them changed (larp PR [#1998](https://github.com/larpcity/larp/pull/1998)), FSR dispatches larger than the sizes given when it was created skipped instead of being passed to FSR (taken from [pascalvodka](https://github.com/CheatoOfficial/pascalvodka)). These are guards: they only act if the case comes up, and larp's log says so. They ran in game with no change to the picture or the speed; that they prevent this crash is **not proven yet** (it does not happen on demand).
- **CPUs with more than 8 cores** (v1.2, option, off): `set "GTX10_COEURS=1"` gives 16 threads to list translation and 12 to shadows (8 and 6 otherwise). No gain measured standing still on a GTX 1080 Ti, where the card stays the limit; worth a try in the city if the CPU is busy.
- **Off** (on trial, see the notes): split or early submissions (`LARP_SPLIT_LATE`, `LARP_SUBMIT_AHEAD`), shader translator passes (`LARP_SHADER_RAW_LOADS`, `LARP_HOST_FLOAT`, fp16); each pass needs its own pipeline compilation.

**meshemu**: lighter "corner" shaders (`MESHEMU_CORNER_SET=lite`), checked on screen, made before each start by `bin\meshemu-corner-maj.ps1` for the pairs already seen.

**Measuring tools**: [`outils/campagne.ps1`](outils/campagne.ps1) starts the game again on the same save and view, records the frame rate, takes a screenshot, and can cut the game's programs one by one. `LARP_CARD_TIMES=300` gives the card time per frame and per program.

**Trial branch**: [`essai-1112`](../../tree/essai-1112): two fp16 roundings for shaders (dropped: black cars), five larp stability fixes.

## Recommended settings on a GTX 1080 Ti

All **on by default** in the v1.1 launcher (list and how to turn them off: [below](#turning-a-setting-off)). With the original pack, add the three lines of the table to `config-gtx10.cmd` (its exe does not know "optimized" shadows: `GTX10_OMBRES=far` gives light shadows there).

Measured on a GTX 1080 Ti, 1920x1080 output, `balanced` scale (0.58), same save and same view, 60 s per run, references redone every 4 to 5 runs (details: [docs/NOTES.md](docs/NOTES.md), runs of 10 to 11 December):

| Setting, in `config-gtx10.cmd` | Gain |
|---|---|
| `set "GTX10_OMBRES=far"` (far sun shadows without mesh objects) | +6 to +8 % |
| `set "LARP_REFLEX=off"` | +5 % |
| `set "LARP_ONE_QUEUE=1"` | +4 to +5 % |
| **all three together** | **+10 %** (19.6 → 21.6 fps) |

- **Scale**: `upscaler_mode = balanced` (F10 > Picture). Lower gains little: the card is limited by the number of objects drawn more than by pixels. Scale 0.5 with `GTX10_NETTETE=0.2` adds about +12 %, with a softer picture.
- **1280x720 output**: +12 %, but the picture is much blurrier.
- **Lens flares** (F10 > Picture): off in the settings v1.2 writes at install; they draw a star and a rainbow patch around lamps, blinding at night. After an update, turn them off by hand.
- **Frame generation** (F10): smoother to the eye, but a trail behind the car when driving fast.

Measured **with no effect** on this card: the game's "untested" settings (distances, grass, vehicles, global illumination…), textures one level down, processor thread settings, cutting more shadows than `far`, cutting the game's programs (whatever weighs shows on screen), larp 1.3.1 at 0.58. No crash in more than 110 measuring launches.

"Optimized" far shadows, the v1.1 default, keep objects in the far shadows: standing still outside the city, they run as fast as `far` (measured on the same view). **In the city**, the freeze does not always recognise the frame; to be safe, the far shadows are then redrawn every frame: no continuous flicker (at worst one or two wrong frames when it loses track), but no gain either, it is the cost of full shadows. For more fps in the city: F10 > Far shadows > light.

Sound crackling when many sounds start at once is not fully fixed.

### Turning a setting off

The launcher turns the pack's settings on only if they are not set already. To turn one off, add its line to `config-gtx10.cmd` (remove it to go back to the default). An empty line (`set "LARP_DEFER_LISTS="`) turns nothing off: it gives the default back.

| Setting (default) | To turn it off |
|---|---|
| full vegetation (v1.2) | `set "GTX10_FEUILLES=0"` (trees without leaves, as in v1.1: about +10 % fps) |
| "optimized" far shadows | `set "GTX10_OMBRES=off"` (full) or `far` (light), or F10 > Far shadows |
| Reflex off, one queue | `set "LARP_REFLEX=on"`, `set "LARP_ONE_QUEUE=0"` |
| meshemu's lighter "corner" shaders | `set "MESHEMU_CORNER_SET=off"` |
| sound kept in RAM | `set "LARP_AUDIO_LOCK=0"` |
| **lists translated on worker threads**: first suspect if the game crashes (new combination with larp 1.3.1) | `set "LARP_DEFER_LISTS=0"` |
| texture heaps kept, tile barriers | `set "LARP_KEEP_EMPTY_HEAPS=0"`, `set "LARP_TILES_BARRIER=0"` |
| spread locks, per-thread texture cache, heap feed outside the lock | `set "LARP_DESCRIPTOR_STRIPES=0"`, `set "LARP_TEXTURE_AT_CACHE=0"`, `set "LARP_OPT_FEED_UNLOCKED=0"` |
| copies remembered, one lock, buffers kept, mips once a frame | `set "LARP_COPY_MEMO=0"`, `set "LARP_ONE_LOCK_BIND=0"`, `set "LARP_SCRATCH_REUSE=0"`, `set "LARP_MIPS_TRIM_ONCE=0"` |
| short spin (50 µs) | `set "LARP_WAIT_SPIN_US=0"` |
| guards against losing the card (v1.2): alias copies redone, FSR dispatches checked | `set "LARP_ALIAS_RECHECK=0"`, `set "LARP_FSR_CHECK=0"` |

If the game crashes where it held with v1.0: turn `LARP_DEFER_LISTS` off first, then the others one by one.

### FSR 4 through HelixSR (optional, install it yourself)

[HelixSR](https://github.com/lonewolf0622/HelixSR) runs FSR 4 on cards that lack it. On the 1080 Ti it works with this pack: its log says "tier 1", and the image is at least as good as with FSR 3.1 (judged by eye, speed not measured). It is not in the zip: its license only allows redistributing its complete official zip, and its DLL is closed (no published source), from an independent author. Take it only from [its releases page](https://github.com/lonewolf0622/HelixSR/releases) (tried with v3.4.1, `HelixSR-3.4.1.zip`, SHA-256 `31ab3fcee0aa385712c123c6717dc579c60aeaeff40f705dbe91753f96ac46da`). Run neither its setup nor HelixSR Desktop: only one DLL is used.

1. In `C:\Larp\bin\fsr\`, rename `amd_fidelityfx_upscaler_dx12.dll` to `amd_fidelityfx_upscaler_dx12.amd.dll` (HelixSR falls back to it if it cannot start).
2. Copy `HLX-FSR4\amd_fidelityfx_upscaler_dx12.dll` from the HelixSR zip there.
3. Start the game with the upscaler on FSR (F10). `bin\fsr\HLX_FSR.log` must say "HLX-FSR-4 loaded" and "tier 1".

Back to FSR 3.1: delete the HelixSR file and rename `.amd.dll` back to `.dll`.

---

## Security

> [!CAUTION]
> Download this package only from this fork's [Releases](../../releases), the original pack from [its own](https://github.com/cicicitroen/pascal-gtx10/releases), and larp from [its releases](https://github.com/larpcity/larp/releases). Check the SHA-256 listed in the release.
>
> **Do not run anything that comes from someone else** unless you know exactly what it does: scripts (`.ps1`, `.cmd`, `.bat`), `.exe`, `.dll` or zips offered in a *Pull Request*, an *Issue*, a comment, another fork, Discord or anywhere else, even if they claim to "fix" the pack.

## Cards

This fork is measured on a **GTX 1080 Ti**: **20–22 fps** in town, 1920x1080 output, `balanced` scale, recommended settings on. The rest of the table comes from the [original pack](https://github.com/cicicitroen/pascal-gtx10), with its larp version.

| Card | Status |
|---|---|
| GTX 1080 8 GB | tested by the original pack: 15-22 fps at render scale 0.4 |
| GTX 1080 Ti | **this fork**: 20-22 fps measured; 22-30 fps for players of the original pack (its issue #3) |
| GTX 1070 Ti | renders correctly at 15-23 fps, but a driver crash (`DEVICE_HUNG`) after 9-20 min for one player (original pack, issue #4) |
| GTX 1070, Quadro P3000/P4000 and other Pascal cards with 6 GB or more | not tested: should work in theory, no guarantee |
| GTX 1060 6 GB | not tested: unlikely (video memory too tight, very slow) |
| GTX 1060 3 GB, 1050 Ti, 1050 | will not work: the game uses about 5 GB of video memory |

> No game files are shipped or modified. Pipeline caches (compiled shaders) are not shared: they are derived from the game and specific to each card and driver. larp builds them on first launch.

## Requirements

- Windows 10 or 11, 64-bit.
- A GTX 10 card (see the table), with a recent NVIDIA driver.
- A CPU with **AVX2** (required by the mesh patch, `d3d12.dll`).
- RAM: the original pack is tested with 32 GB.
- About **8 GB free** on the drive holding `C:\Larp`: larp and the pack (~0.5 GB), plus the compiled pipelines, which grow as you play (5 GB after several days of play).
- The game, **original** (the exe larp knows, see below).
- Nothing else to install: the Visual C++ DLLs are in larp's zip.

## Install step by step

1. Download `larp-v1.3.1-windows-FULL.zip` from the [larp v1.3.1 release](https://github.com/larpcity/larp/releases/tag/v1.3.1) (the Windows NVIDIA one) and extract it to `C:\` (the zip already holds a `Larp` folder → `C:\Larp`). An SSD preferably; a drive other than `C:` works too (`D:\Larp`...).
2. Download the package `GTX10-pack-v1.2.zip` from [**this fork's Releases**](../../releases) and extract it **into `C:\Larp`** (replace files: `bin\larp.exe`, `bin\d3d12.dll` and `bin\shader-replace` are replaced). Each package only goes with the larp version named in its release: v1.2 and v1.1 with larp 1.3.1, v1.0 with larp 1.3.0.
3. Run **`Jouer-GTX10.cmd`**. First run asks for:
   - language: **F**rench (default) or **E**nglish;
   - the game folder (the one with `game_scarlett_master.exe`): **open it in File Explorer and drag it into the black window**, then press Enter;
   - this game must be **original**, not modified by AMRIATO: its launcher changes `game_scarlett_master.exe` (it leaves the original as `.stock` next to it) and larp then refuses to run it. If you use AMRIATO, keep a separate copy of the game for larp;
   - keyboard: **A**ZERTY (default in French) or **Q**WERTY (default in English);
   - controls: **K**eyboard and mouse (default) or **G**amepad: with the gamepad, its buttons are shown on screen instead of keyboard keys.

   Answers are kept in `config-gtx10.cmd` (delete it to be asked again).
4. First launch: larp compiles about 60,000 pipelines for your card (counter at the top of the screen; **30 min to 2.5 hours**, once, and again after a driver update); then press Enter on the profile screen. In-game hitches go away once the scenery has been seen.
   During that wait 6 threads compile; in game only 2 (more crashed the driver). If the first launch crashes, set `GTX10_THREADS_MENU=2` in `config-gtx10.cmd` and run again: what is already compiled is kept.

### Updating from v1.1

Same larp (1.3.1): nothing to redo on its side.

1. With the game closed, extract `GTX10-pack-v1.2.zip` **into `C:\Larp`**, replacing files. `config-gtx10.cmd`, `data\` (saves, settings) and `ambient-live.txt` are not touched.
2. If you had put the FSR 4 DLL (HelixSR) in `bin\fsr\`: copy it back, the zip puts the FSR 3.1 one back ([above](#fsr-4-through-helixsr-optional-install-it-yourself)).
3. Run `Jouer-GTX10.cmd`. The first start takes the usual time (about 3 min before being in game on a GTX 1080 Ti); larp remakes pipelines in the background, hence a few small hitches at first.

### Updating from v1.0

The same steps work from the original pack.

1. With the game closed, rename the old folder: `C:\Larp` → `C:\Larp-old`.
2. Do steps 1 and 2 again with the new zips (larp 1.3.1, then the v1.2 package).
3. Copy from `C:\Larp-old` into `C:\Larp`: `data\` (saves and settings), `cache\` (the list of pipelines already seen), `config-gtx10.cmd` and `ambient-live.txt`. Optional: `bin\meshemu\dump` and `bin\meshemu\cache`, so meshemu does not redo its conversions.
4. In `config-gtx10.cmd`, remove `set "GTX10_OMBRES=far"` if you added it (recommended with v1.0): otherwise you stay on light shadows. `LARP_REFLEX=off` and `LARP_ONE_QUEUE=1` can stay. If `LARP_D3D12_DEBUG=1` is still there, remove it: it costs fps.
5. Run `Jouer-GTX10.cmd`.

Good to know:
- **The first start translates everything again**: larp 1.3.1 changed its cache format, every pipeline is translated and compiled again. It takes as long as a very first start, sometimes longer: leave it alone. `Jouer-GTX10.cmd precompile` does it without entering the game, then quits.
- **If every start stays slow** (minutes of counter every time, not only the first): the NVIDIA driver's shader cache is full (8 GB) and no longer keeps larp's, which are then compiled again at every start. With the game closed: **NVIDIA Control Panel > 3D Settings > Manage 3D settings > Global Settings tab > Shader Cache Size**: **100 GB** or **Unlimited**, then Apply. The next start is still long, the ones after are not.
- The choice made in F10 > Far shadows is kept in `data\` and comes before the launcher's; F10 > "default" gives the hand back to the launcher.

**Gamepad**: answer **G** to the "Controls" question; already set up, put `set "GTX10_MANETTE=1"` in `config-gtx10.cmd` (setups made before lack the line: add it). The pad's buttons are then shown on screen (Xbox, or PlayStation with `SDL3.dll`); the keyboard still works. PlayStation pads (DualShock 4 / DualSense): add `SDL3.dll` ([SDL 3](https://github.com/libsdl-org/SDL/releases), zlib license) to `bin\`. Xbox pads: nothing else to do.

**In game**: `F10` larp menu (then `F6` to give the mouse back to the game), `F9` performance panel. Lighting is tuned live in `ambient-live.txt` (see [docs/REGLAGES.md](docs/REGLAGES.md), French).

### Keys (keyboard + mouse profile)

| Action | QWERTY | AZERTY |
|---|---|---|
| Move | W A S D | Z Q S D |
| Aim / shoot | right click (or Z) / left click | right click (or W) / left click |
| Jump / climb | Shift | Shift |
| Sprint | Ctrl | Ctrl |
| Melee | Space | Space |
| Crouch | R | R |
| Cover | Q | A |
| Enter / open | F | F |
| Horn / lights | G / H | G / H |

Change them in `controls-qwerty.ini` / `controls-azerty.ini` or in game (F10 > Controls).

## Build

See [docs/COMPILER.md](docs/COMPILER.md) (French): Rust + VS Build Tools + Windows SDK, then `outils\compiler-larp.ps1` and `outils\compiler-meshemu.ps1`.

## Improving the pack with Claude

[CLAUDE.md](CLAUDE.md) (French) describes the method (live tuning, A/B benches on a fixed view, captures, safety rules). With Claude Code: clone, open the folder, and describe what looks wrong in the game.

## Licenses

larp and meshemu: GPL-3.0 ([larp/LICENSE](larp/LICENSE), [meshemu/LICENSE](meshemu/LICENSE)). The pack (launcher, scripts, docs): GPL-3.0 too. FSR 3.1: AMD license. Projects we took ideas or code from: larp, VIctory-Hydra (light stand-in), AMRIATO (list of left-out mesh programs), meshemu (JamieTheAnything), darner-nomesh-patch (far shadows option, GPL-3.0). This fork also takes settings and fixes from VODKA, opex, ReVIctory and larp PRs: sources in [docs/NOTES.md](docs/NOTES.md).
