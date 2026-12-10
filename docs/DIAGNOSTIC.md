# Trouver et corriger un shader du jeu

Méthode suivie pour l'écran du téléphone illisible de jour (9/12, détails dans `NOTES.md`). Elle sert quand aucun réglage de `ambient-live.txt` n'y fait rien et que le défaut vient d'un programme du jeu lui-même.

## 1. Un cas reproductible

- Deux sauvegardes faites par le joueur : une où ça marche (le soir), une où ça ne marche pas (midi). On compare toujours les deux.
- Travailler dans une **copie** du dossier Larp, jamais dans celui où le joueur joue. Les sauvegardes du jeu ne sont jamais modifiées.

## 2. Build diagnostics

Dans `larp/`, avec les mêmes variables que `outils\compiler-larp.ps1` : `cargo build --release -p larp --features diagnostics`. Garder l'exe à part (`bin-xxx\larp-diag.exe`) avec un lanceur qui lui est propre.

## 3. Voir où l'information se perd

- `LARP_CAPTURE=<dossier>` et `LARP_DUMP_TARGETS=1` : chaque image demandée donne `frame-N-ops.txt` (les draws dans l'ordre, avec leurs programmes) et les cibles de rendu.
- Suivre la donnée d'une cible à l'autre. Ici l'UI du téléphone était bien dessinée dans sa propre cible (512x1024), mais absente du G-buffer : la perte était entre les deux.
- Lister les programmes qui écrivent dans la cible suspecte, à partir de `frame-N-ops.txt`.
- ⚠ Les draws « corner » de meshemu (ExecuteIndirect) **n'apparaissent pas** dans `frame-N-ops.txt` ni dans l'enregistreur. Le vrai coupable (909d) y était invisible, d'où deux fausses pistes. Si aucun programme listé n'explique ce qu'on voit, penser à un draw corner.

## 4. Prouver avec `skip=`

- Mettre `skip=<hash>` dans `ambient-live.txt`.
- En direct, un tampon **persistant** garde sa dernière image : « rien ne change » ne prouve rien (voir CLAUDE.md).
- Une cible **effacée à chaque image** (G-buffer) qui tombe à 0 quand on saute le programme, ça, c'est une preuve. Sauter 909d mettait l'émissif de l'écran à 0.
- En cas de doute, mettre le `skip=` avant le lancement.

## 5. Mesurer en chiffres, pas à l'œil

- L'enregistreur : `LARP_RECORD=<programme qui lit la cible>` (ici le composite `f0c91b4d2578f5bf`), `LARP_RECORD_CROP=x,y,l,h` pour ne garder que la zone utile. F8 démarre et arrête : un dossier `record-toggle-*` avec `packs.txt`, qui dit où se trouve chaque texture copiée.
- Décoder la texture lue (ici l'entrée t0+158, format 9e5 : 3 × 9 bits + exposant 5 bits) et prendre la **médiane** sur la zone : une valeur par essai.
- Combiner avec `skip=` en direct : écrire la ligne, F8, F8, remettre le fichier d'origine, lire la médiane. On obtient des chiffres comparables entre soir, midi, avec et sans skip.
- ⚠ Un enregistrement pèse des Go : supprimer le dossier dès qu'il est lu. Disque plein = le jeu ne peut plus sauvegarder et reste bloqué sur un message.

## 6. Lire le programme

- `LARP_SHADER_SAVE=<dossier>` : chaque shader tel que le jeu le donne (`<hash>.<étape>.cdxil`) et traduit (`.dxil`).
- `larp shader-info --disasm <fichier.cdxil>` : le code console désassemblé, avec sa taille et son FNV-1a (les deux identifient le programme dans `by_hash`).
- `LARP_DUMP_DRAW_BYTES=<hash>` : les constantes lues par le programme. Ici le buffer « lux » `[L, 1/L, 8, 1/8]`, où l'on a vu que l'écran était multiplié par 1/L.

## 7. Comprendre avant de corriger

- Lire les valeurs dans les deux situations (soir, midi) : ici émissif × 1/L, puis éclairage × L, donc à l'écran il ne reste que l'exposition, 1000 fois plus faible à midi.
- Deux mesures suffisent pour estimer une loi (exposition ≈ L^-2,2) et choisir une correction qui ne change rien là où ça marchait déjà (le soir).

## 8. Corriger un seul programme

- Une entrée `Code` dans `larp/crates/larp-shader/src/emit/by_hash/code.rs` : `len` et `fnv` (de l'étape 6), `from`/`to` (la plage remplacée), `words` (le nouveau code, même longueur). Commenter chaque mot avec son instruction.
- Avant d'utiliser un registre, vérifier qu'il n'est plus lu après la plage, et où vont les branches.
- Vérifier chaque encodage contre une instruction existante du même programme ou `opcodes.rs` (format SOP2 GFX10 : `0x80000000 | op<<23 | sdst<<16 | ssrc1<<8 | ssrc0`).
- La clé du cache comprend les règles du programme : seul ce programme est retraduit au lancement, pas tout le cache.

## 9. Vérifier et noter

- En jeu, sur les deux sauvegardes et à un moment intermédiaire (le matin), en diag puis en release. Le joueur juge le résultat.
- Noter la cause, le correctif et les mesures dans `NOTES.md`.

## Pièges rencontrés

- PowerShell lit `0xF4240000` comme un Int32 négatif : utiliser `[Convert]::ToUInt32('F4240000', 16)`.
- Premier lancement d'un nouveau build : un plantage du pilote (nvwgf2umx) peut arriver une fois ; relancer.
- `sed`/`awk` de Git Bash enlèvent les CRLF des docs : les remettre avant de committer.
