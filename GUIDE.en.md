# Step-by-step guide

*[Français](GUIDE.md)*

This guide installs the GTX10 pack, GTX 1080 Ti edition (v1.2), with no computer knowledge needed. Allow 10 minutes to install, then a long wait on the first launch.

Already had v1.1? Go straight to [Updating from v1.1](#updating-from-v11). v1.0? [Updating from v1.0](#updating-from-v10).

## What you need

- Windows 10 or 11.
- An NVIDIA **GTX 1080 Ti** card: the one this pack is measured on. A 1080 or 1070 should work, with no guarantee. A 1050 or a 1060 3 GB will not work (see the table in the [README](README.en.md#cards)).
- An up-to-date NVIDIA driver.
- Your game, already installed: a folder that contains the file `game_scarlett_master.exe`, **unmodified**. AMRIATO's launcher modifies this file (there is then a `game_scarlett_master.exe.stock` next to it): larp will refuse that folder. If you use AMRIATO, keep a separate copy of the game that AMRIATO never ran.
- **10 GB free** on drive C:.

## 1. Download the two files

1. Open the pack's page: https://github.com/vp-fraps/pascal-gtx1080ti/releases
   Take the latest version (at the very top, **v1.2**). Under its **Assets**, click the pack zip, **`GTX10-pack-v1.2.zip`**.
2. In the text of that same version, click the link to **larp v1.3.1**: it opens the larp version that goes with this pack (another version will not work).
   Under its **Assets**, click the Windows zip ending in **`-windows-FULL.zip`** (`larp-v1.3.1-windows-FULL.zip`).

Both files land in your **Downloads** folder.

## 2. Unblock the two files

Windows sometimes blocks files that come from the Internet. For each of the two zips:

1. Right-click the zip → **Properties**.
2. At the bottom, if there is an **Unblock** box, tick it.
3. **OK**.

## 3. Extract larp

1. Right-click the larp zip, **`larp-v…-windows-FULL.zip`** → **Extract All...**
2. In the folder box, erase everything and type: `C:\`
3. **Extract**.

Check: the folder **`C:\Larp`** exists and contains a `bin` folder.

> Put it on an **SSD** if you can (the tests were done on one). It can be `C:\` or another drive (`D:\`, `E:\`...): just type that drive's letter instead, and read `D:\Larp` (for example) wherever this guide says `C:\Larp`.

## 4. Extract the pack into Larp

1. Right-click the pack zip, **`GTX10-pack-v….zip`** → **Extract All...**
2. In the folder box, erase everything and type: `C:\Larp`
3. **Extract**. If Windows asks what to do with files that already exist: **Replace the files in the destination**.

Check: `C:\Larp` now contains **`Jouer-GTX10.cmd`**.

## 5. First launch

1. Open `C:\Larp` and double-click **`Jouer-GTX10.cmd`** ("Jouer" means "Play").
   If a blue window says "Windows protected your PC": click **More info**, then **Run anyway**. The pack is not signed, hence the warning.
2. A black window asks four questions:
   - **Language**: press `E` (English) or `F` (French).
   - **Game folder**: open your game's folder in File Explorer, **drag it into the black window**, then press `Enter`. You can also type its path.
   - **Keyboard**: `Q` for an English keyboard (QWERTY), `A` for a French one (AZERTY).
   - **Controls**: `K` to play with keyboard and mouse, `G` to play with a gamepad (its buttons are then shown on screen).
3. The game opens. At the top of the screen a counter shows the pipelines being compiled, up to about **60,000**.
   **Let it run**: from 30 minutes to 2.5 hours, only once. Don't close anything. You can use the PC for light things, but don't start another game.
4. When the counter is gone, press `Enter` on the **profile** screen. The game starts.

In the first minutes of play the picture may freeze for a moment when you reach a new place. That is normal and goes away afterwards.

## 6. Next times

Double-click **`Jouer-GTX10.cmd`**, that's all. Start-up is quicker than the first. If it stays long every time, see below, "Every start is long".

To quit: close the game window. If the black window stays open, close it too.

## Updating from v1.1

larp does not change (v1.3.1): only the pack zip needs downloading.

1. Close the game.
2. Download **`GTX10-pack-v1.2.zip`** (step 1, first point), unblock it (step 2), then extract it into `C:\Larp` (step 4): **Replace the files in the destination**. Your saves, your settings and `config-gtx10.cmd` are not touched.
3. If you had installed FSR 4 (HelixSR, see the [README](README.en.md#fsr-4-through-helixsr-optional-install-it-yourself)): copy its DLL back into `C:\Larp\bin\fsr\`, the zip put the FSR 3.1 one back.
4. Double-click `Jouer-GTX10.cmd`. Start-up takes the usual time; a few small hitches at first, while larp remakes pipelines.

## Updating from v1.0

1. Close the game. Rename the `C:\Larp` folder to `C:\Larp-old` (right-click → **Rename**).
2. Do steps 1 to 4 of this guide with the new files (larp **v1.3.1**, then the pack **v1.2**).
3. Copy from `C:\Larp-old` to `C:\Larp`: the **`data`** folder (your saves and settings), the **`cache`** folder, and the files **`config-gtx10.cmd`** and **`ambient-live.txt`**.
4. If you had added the line `set "GTX10_OMBRES=far"` to `config-gtx10.cmd`, remove it (otherwise you stay on "light" shadows).
5. Double-click `Jouer-GTX10.cmd`.

**The first launch after updating is long**: larp 1.3.1 translates everything again, the counter comes back as on the very first launch, sometimes for longer. Let it run. Once everything works, you can delete `C:\Larp-old`.

## Far shadows

In `F10`, the **Far shadows** line changes the sun's distant shadows, live:
- **optimized** (the default): redrawn one frame in three, kept as they are in between;
- **full**: redrawn every frame, slower;
- **light**: without some distant objects, the fastest.

In the city, "optimized" shadows are sometimes redrawn every frame, to be safe: no gain at those moments. For more frames per second in the city, choose **light**.

## Useful keys

| Key | Does |
|---|---|
| `F10` | larp menu (picture, controls, language) |
| `F6` | after `F10`: gives the mouse back to the game |
| `F9` | shows or hides the frames-per-second counter |

The game keys (move, aim...) are in the [README](README.en.md#keys-keyboard--mouse-profile).

## If it does not work

- **"Game not found"**: delete the file `C:\Larp\config-gtx10.cmd`, run `Jouer-GTX10.cmd` again and give the right folder.
- **"not the version larp knows"**: the game's exe was modified by another tool, most often AMRIATO. Give a game folder whose exe is the original (delete `config-gtx10.cmd`, then run again).
- **The game closes by itself during the counter**:
  1. right-click `C:\Larp\config-gtx10.cmd` → **Edit** (or **Open with** → **Notepad**);
  2. replace `GTX10_THREADS_MENU=6` with `GTX10_THREADS_MENU=2`;
  3. save and run again. The counter picks up where it stopped, but it takes longer.
- **Wrong keyboard or language**: delete `C:\Larp\config-gtx10.cmd` and run again to be asked again.
- **The picture is too slow**: `F10` → **Image** → lower the render scale. Another gain, mostly in the city: `F10` → **Far shadows** → **light**.
- **Every start is long** (the counter comes back every time, not only the first): the store where the NVIDIA driver keeps shaders is full (8 GB). With the game closed:
  1. right-click the desktop → **NVIDIA Control Panel**;
  2. on the left, **3D Settings** → **Manage 3D settings**, **Global Settings** tab;
  3. **Shader Cache Size**: pick **100 GB** (or **Unlimited**), then **Apply**.
  The next start is still long, the ones after are not.
- **The game crashes where it held with v1.0**: add the line `set "LARP_DEFER_LISTS=0"` at the end of `C:\Larp\config-gtx10.cmd` and run again. It is the pack's newest setting; the others are turned off the same way (list in the [README](README.en.md#turning-a-setting-off)). Say so in an *Issue*.
- **Your antivirus blocks `larp.exe` or `d3d12.dll`**: larp hooks into the game, which some antivirus programs dislike. If you took the files from the two pages in step 1, allow the `C:\Larp` folder in your antivirus.
- **The game crashes after a few minutes (`DEVICE_HUNG`, `0x887A0006`)**: start it again. If it comes back, open a command window in `C:\Larp`, run `Jouer-GTX10.cmd dred` (slower, but the log names what crashed) and attach that log to an *Issue*.
- **You updated the NVIDIA driver**: the counter comes back on the next launch. That is normal.
- **You play with a gamepad but the screen shows keyboard keys**:
  1. right-click `C:\Larp\config-gtx10.cmd` → **Edit**;
  2. replace `GTX10_MANETTE=0` with `GTX10_MANETTE=1`. If the line is missing (pack installed before), add at the end: `set "GTX10_MANETTE=1"`;
  3. save and run again. The pad's buttons are shown; the keyboard still works.
- **PlayStation pad**: add `SDL3.dll` ([SDL 3](https://github.com/libsdl-org/SDL/releases)) to `C:\Larp\bin`. An Xbox pad works as is.

To report a problem: open an *Issue* on the pack's page, with your graphics card and what you see. You can attach the latest file from the `C:\Larp\logs` folder (it contains your PC's paths).
