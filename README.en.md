# GTX10 pack for the GTX 1080 Ti

*[Français](README.md)*

Fork of [cicicitroen/pascal-gtx10](https://github.com/cicicitroen/pascal-gtx10), the pack that makes the game playable with [larp](https://github.com/larpcity/larp) on NVIDIA GTX 10 cards. This fork is about the **GTX 1080 Ti**: settings measured on that card, and what goes with them.

## Install

**Ready-to-use package** (larp 1.3.0 with the sound fix, the launcher and the rest): in this fork's [Releases](../../releases), with its SHA-256. It goes on top of larp 1.3.0; the release page gives the steps. Built from `main` by `outils/paquet.ps1`, measured on a GTX 1080 Ti only.

It installs in three steps: [step by step below](#install-step-by-step). With the original pack, you can also take only part of it:
- **Recommended settings only** ([below](#recommended-settings-on-a-gtx-1080-ti)): `GTX10_OMBRES`, `LARP_REFLEX` and `LARP_ONE_QUEUE` already work with the original pack v1.2. Nothing to build: add the lines to `config-gtx10.cmd` (this fork's launcher already turns them on).
- **Launcher** (gamepad, sharpening): replace `C:\Larp\Jouer-GTX10.cmd` with [`jeu/Jouer-GTX10.cmd`](jeu/Jouer-GTX10.cmd), then delete `config-gtx10.cmd` so the launcher asks its questions again.
- **larp 1.3.0 and the rest**: build (`outils/compiler-larp.ps1`, `outils/compiler-meshemu.ps1`, see [docs/COMPILER.md](docs/COMPILER.md)), then replace `bin\larp.exe`, `bin\d3d12.dll` **and the `bin\shader-replace` folder** (rebuilt by the build in `larp\target\shader-replace`: another exe's folder makes some game programs refused). `outils/paquet.ps1` gathers it all. You need Rust, the Visual Studio C++ Build Tools and a recent DXC (Windows SDK 10.0.22621 or later; an older SDK rejects HLSL 2021: then point `$env:DXC` to a recent [DXC](https://github.com/microsoft/DirectXShaderCompiler/releases)). On first start larp translates its shaders again (about 7 min); pipelines already compiled stay valid.

## What this fork adds

Everything is in the `main` branch. What is new compared with the original pack is **off by default** and set in `config-gtx10.cmd`, unless stated.

**Launcher**
- **Gamepad**: the launcher asks "Keyboard and mouse or Gamepad"; with the gamepad, its buttons are shown on screen (offered to the original pack).
- **FSR sharpening**: `GTX10_NETTETE=0.2` (from `off` to `1`, 0.5 by default) for a softer picture (offered to the original pack).

**larp 1.3.0** (instead of 1.2.6), GTX10 patch ported (offered to the original pack), plus:
- **Sound**, on by default: XMA decoded ahead, decoder at high priority, Opus and reverb on their own threads (taken from VODKA and larp PR #3858): against crackling when many sounds start (proposed to the original pack).
- **Crowd and traffic density** adjustable in game (F10), fence waits through `WaitOnAddress`, denormals flushed to zero (taken from VODKA).
- **A dozen trial switches** taken from other forks and from larp PRs still open (lists translated on worker threads, split submissions, empty texture heaps kept…), all off: their measurements are in [docs/NOTES.md](docs/NOTES.md) (in French). None gives a measurable gain on a 1080 Ti, apart from the recommended settings below.
- **Three shader translator passes** (`LARP_SHADER_CFG`, `LARP_SHADER_RAW_LOADS`, `LARP_HOST_FLOAT`), off: 0 to +6 %, within the noise or nearly; each needs its own pipeline compilation.

**meshemu**: a set of lighter "corner" shaders (`MESHEMU_CORNER_SET=lite`), checked on screen, neutral in speed.

**Measuring tools**: [`outils/campagne.ps1`](outils/campagne.ps1) starts the game again on the same save and view, records the frame rate, takes a screenshot, and can cut the game's programs one by one. `LARP_CARD_TIMES=300` gives the card time per frame and per program.

**Trial branches**
- [`essai-1112`](../../tree/essai-1112): far shadows redrawn one frame in N (`GTX10_OMBRES_RYTHME`, in progress: they flicker when the camera moves), two fp16 roundings for shaders (dropped: black cars), five larp stability fixes.
- [`larp-1.3.1`](../../tree/larp-1.3.1): the GTX10 patch on larp 1.3.1-rc.3.

## Recommended settings on a GTX 1080 Ti

**On by default** with this fork's launcher (since package `1080ti.2`); to turn one off, in `config-gtx10.cmd`: `GTX10_OMBRES=off`, `LARP_REFLEX=on`, `LARP_ONE_QUEUE=0`. The launcher also turns on three settings taken from other projects, at no measured cost: `LARP_KEEP_EMPTY_HEAPS` (against device loss in long sessions), `LARP_AUDIO_LOCK` (sound) and `LARP_TILES_BARRIER` (black lighting tiles); `0` turns them off. With the original pack, add the three lines below.

Measured on a GTX 1080 Ti, 1920x1080 output, `balanced` scale (0.58), same save and same view, 60 s per run, references redone every 4 to 5 runs (details: [docs/NOTES.md](docs/NOTES.md), runs of 10 to 11 December):

| Setting, in `config-gtx10.cmd` | Gain |
|---|---|
| `set "GTX10_OMBRES=far"` (far sun shadows without mesh objects) | +6 to +8 % |
| `set "LARP_REFLEX=off"` | +5 % |
| `set "LARP_ONE_QUEUE=1"` | +4 to +5 % |
| **all three together** | **+10 %** (19.6 → 21.6 fps) |

- **Scale**: `upscaler_mode = balanced` (F10 > Picture). Lower gains little: the card is limited by the number of objects drawn more than by pixels. Scale 0.5 with `GTX10_NETTETE=0.2` adds about +12 %, with a softer picture.
- **1280x720 output**: +12 %, but the picture is much blurrier.
- **Frame generation** (F10): smoother to the eye, but a trail behind the car when driving fast.

Measured **with no effect** on this card: the game's "untested" settings (distances, grass, vehicles, global illumination…), textures one level down, processor thread settings, cutting more shadows than `far`, cutting the game's programs (whatever weighs shows on screen), larp 1.3.1 at 0.58. No crash in more than 110 measuring launches.

Sound crackling when many sounds start at once is not fully fixed.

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

1. Download `larp-v1.3.0-windows-FULL.zip` from the [larp v1.3.0 release](https://github.com/larpcity/larp/releases/tag/v1.3.0) and extract it to `C:\` (the zip already holds a `Larp` folder → `C:\Larp`). An SSD preferably; a drive other than `C:` works too (`D:\Larp`...).
2. Download the package (`GTX10-pack-v1.3.0-1080ti.….zip`) from [**this fork's Releases**](../../releases) and extract it **into `C:\Larp`** (replace files: `bin\larp.exe`, `bin\d3d12.dll` and `bin\shader-replace` are replaced). Each package only goes with the larp version named in its release.
3. Run **`Jouer-GTX10.cmd`**. First run asks for:
   - language: **F**rench (default) or **E**nglish;
   - the game folder (the one with `game_scarlett_master.exe`): **open it in File Explorer and drag it into the black window**, then press Enter;
   - this game must be **original**, not modified by AMRIATO: its launcher changes `game_scarlett_master.exe` (it leaves the original as `.stock` next to it) and larp then refuses to run it. If you use AMRIATO, keep a separate copy of the game for larp;
   - keyboard: **A**ZERTY (default in French) or **Q**WERTY (default in English);
   - controls: **K**eyboard and mouse (default) or **G**amepad: with the gamepad, its buttons are shown on screen instead of keyboard keys.

   Answers are kept in `config-gtx10.cmd` (delete it to be asked again).
4. First launch: larp compiles about 60,000 pipelines for your card (counter at the top of the screen; **30 min to 2.5 hours**, once, and again after a driver update); then press Enter on the profile screen. In-game hitches go away once the scenery has been seen.
   During that wait 6 threads compile; in game only 2 (more crashed the driver). If the first launch crashes, set `GTX10_THREADS_MENU=2` in `config-gtx10.cmd` and run again: what is already compiled is kept.

**Updating from the original pack or an earlier package**: rename the old folder (`C:\Larp` → `C:\Larp-old`), do steps 1 and 2 again with the new zips, then copy `data\` (saves and settings), `config-gtx10.cmd` and `ambient-live.txt` from the old folder. If the larp version changed, the pipelines are compiled once more. If `LARP_D3D12_DEBUG=1` is still in `config-gtx10.cmd`, remove it: it costs fps.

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
