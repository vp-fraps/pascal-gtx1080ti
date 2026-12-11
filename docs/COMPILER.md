# Compiler le pack

## Prérequis (Windows 10/11 x64)

- **Rust** via rustup (la version exacte vient de `larp/rust-toolchain.toml`, rustup l'installe seul).
- **Visual Studio 2022 Build Tools** : charge de travail « Développement Desktop en C++ » (cl, ml64, link).
- **Windows SDK** 10.0.22621 ou plus récent (dxc.exe, fxc.exe). Un SDK plus ancien (19041) refuse le HLSL 2021 de larp 1.3 : poser alors `$env:DXC` vers le `dxc.exe` d'une [release de DXC](https://github.com/microsoft/DirectXShaderCompiler/releases).
- Git.

Cloner le dépôt **hors de ton profil** (ex. `C:\gtx10`) : larp grave le dossier de ses sources dans l'exe ; sous `C:\Users\<toi>` ton nom finirait dedans (le script refuse).

## Commandes

```powershell
.\outils\compiler-larp.ps1      # larp.exe -> paquet\bin, et ses shaders de remplacement -> larp\target\shader-replace, à installer avec l'exe (5-10 min)
.\outils\compiler-meshemu.ps1   # d3d12.dll + meshemu-conv.exe -> paquet\bin
.\outils\valider-shaders.ps1    # compile a blanc le HLSL de ambient.rs (secondes)
.\outils\paquet.ps1 -Fsr <dossier FSR 3.1> -MeshemuOutils <dossier tools d'une release meshemu>
```

- `compiler-larp.ps1 -Cpu native` : exe optimisé pour ton seul processeur (ne pas le distribuer).
- Les chemins locaux (profil, dépôt, dossier cible) sont remplacés dans les binaires (`--remap-path-prefix`, `/PDBALTPATH`), puis `scan-perso.ps1` vérifie qu'il n'en reste pas.
- FSR 3.1 : DLL `amd_fidelityfx_*_dx12.dll` du [FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK) 2.4.0 (licence AMD dans `license.md`).
- `dxcompiler.dll` (utilisé par meshemu-conv) : livré avec les releases de meshemu ou de [DXC](https://github.com/microsoft/DirectXShaderCompiler/releases).

## Avant de publier

```powershell
.\outils\scan-perso.ps1                       # tout le dépôt
.\outils\scan-perso.ps1 -Chemins paquet -Binaires
```

Mets tes propres motifs (pseudo, nom, ville…) dans `outils\motifs-perso.txt` (ignoré par git, un motif regex par ligne). Les faux positifs du code amont sont dans `outils\scan-ignorer.txt`.

## Mettre à jour larp

1. Télécharger les sources de la nouvelle version amont dans un dossier propre.
2. Une branche à partir du commit « larp … d'origine » (le plus récent), y remplacer `larp/` par la nouvelle version, committer.
3. Rejouer le commit « Pack GTX10 » par-dessus (`git cherry-pick`), résoudre les conflits.
4. Un dossier cible cargo par version (`-Cible`) : cargo prendrait pour à jour des objets d'une autre version.
5. Comparer les img/s sur la même sauvegarde avant de garder.
