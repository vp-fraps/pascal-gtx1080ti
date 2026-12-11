# Pack GTX10 pour GTX 1080 Ti

*[English](README.en.md)*

Fork de [cicicitroen/pascal-gtx10](https://github.com/cicicitroen/pascal-gtx10), le pack qui rend le jeu jouable avec [larp](https://github.com/larpcity/larp) sur les cartes NVIDIA GTX 10. Ce fork est consacré à la **GTX 1080 Ti** : réglages mesurés sur cette carte, et ce qui les accompagne.

## Installer

**Paquet prêt à l'emploi** (larp 1.3.0 avec le son, le lanceur et le reste) : dans les [Releases de ce fork](../../releases), avec ses SHA-256. Il se pose sur larp 1.3.0 ; la page de la release donne le pas à pas. Fabriqué depuis `main` par `outils/paquet.ps1`, mesuré seulement sur une GTX 1080 Ti.

Il s'installe en trois gestes : [pas à pas plus bas](#installer-pas-à-pas). Avec le pack d'origine, on peut aussi n'en prendre qu'une partie :
- **Réglages conseillés seuls** ([plus bas](#réglages-conseillés-sur-gtx-1080-ti)) : `GTX10_OMBRES`, `LARP_REFLEX` et `LARP_ONE_QUEUE` marchent déjà avec le pack d'origine v1.2. Rien à compiler : ajouter les lignes à `config-gtx10.cmd` (le lanceur de ce fork les allume déjà).
- **Lanceur** (manette, netteté) : remplacer `C:\Larp\Jouer-GTX10.cmd` par [`jeu/Jouer-GTX10.cmd`](jeu/Jouer-GTX10.cmd), puis supprimer `config-gtx10.cmd` pour que le lanceur repose ses questions.
- **larp 1.3.0 et le reste** : compiler (`outils/compiler-larp.ps1`, `outils/compiler-meshemu.ps1`, voir [docs/COMPILER.md](docs/COMPILER.md)), puis remplacer `bin\larp.exe`, `bin\d3d12.dll` **et le dossier `bin\shader-replace`** (refait par la compilation dans `larp\target\shader-replace` : celui d'un autre exe fait refuser des programmes du jeu). `outils/paquet.ps1` rassemble le tout. Il faut Rust, les Build Tools C++ de Visual Studio et un DXC récent (Windows SDK 10.0.22621 ou plus ; un SDK plus ancien refuse le HLSL 2021 : poser alors `$env:DXC` vers un [DXC](https://github.com/microsoft/DirectXShaderCompiler/releases) récent). Au premier lancement, larp retraduit ses shaders (environ 7 min) ; les pipelines déjà compilés restent valides.

## Ce que ce fork ajoute

Tout est dans la branche `main`. Ce qui est neuf par rapport au pack d'origine est **coupé par défaut** et se règle dans `config-gtx10.cmd`, sauf mention.

**Lanceur**
- **Manette** : le lanceur demande « Clavier-souris ou Manette » ; avec la manette, ce sont ses boutons qui s'affichent à l'écran (proposé au pack d'origine).
- **Netteté de FSR** : `GTX10_NETTETE=0.2` (de `off` à `1`, 0.5 par défaut) pour une image plus douce (proposé au pack d'origine).

**larp 1.3.0** (au lieu de 1.2.6), patch GTX10 porté (proposé au pack d'origine), avec en plus :
- **Son**, actif par défaut : décodage XMA d'avance, décodeur en priorité haute, Opus et réverbération sur des fils à part (repris de VODKA et de la PR larp #3858) : contre les grésillements quand beaucoup de sons partent (proposé au pack d'origine).
- **Densité de la foule et de la circulation** réglables en jeu (F10), attente des fences par `WaitOnAddress`, nombres dénormaux ramenés à zéro (repris de VODKA).
- **Une douzaine de réglages à l'essai**, repris d'autres forks et de PR de larp encore ouvertes (listes traduites par des fils, envois découpés, tas de textures gardés…), tous coupés : leurs mesures sont dans [docs/NOTES.md](docs/NOTES.md). Aucun n'apporte de gain mesurable sur une 1080 Ti, sauf les réglages conseillés plus bas.
- **Trois passes du traducteur de shaders** (`LARP_SHADER_CFG`, `LARP_SHADER_RAW_LOADS`, `LARP_HOST_FLOAT`), coupées : de 0 à +6 %, dans le bruit ou presque ; chacune demande sa propre compilation des pipelines.

**meshemu** : un jeu de shaders « corner » allégés (`MESHEMU_CORNER_SET=lite`), validé au rendu, neutre en vitesse.

**Outils de mesure** : [`outils/campagne.ps1`](outils/campagne.ps1) relance le jeu sur la même sauvegarde et la même vue, relève les images par seconde, prend une capture, et peut couper des programmes du jeu un par un. `LARP_CARD_TIMES=300` donne le temps de la carte par image et par programme.

**Branches à l'essai**
- [`essai-1112`](../../tree/essai-1112) : ombres lointaines redessinées une image sur N (`GTX10_OMBRES_RYTHME`, en cours : elles clignotent quand la caméra bouge), deux arrondis fp16 des shaders (écartés : voitures noires), cinq correctifs de stabilité de larp.
- [`larp-1.3.1`](../../tree/larp-1.3.1) : le patch GTX10 sur larp 1.3.1-rc.3.

## Réglages conseillés sur GTX 1080 Ti

**Allumés par défaut** par le lanceur de ce fork (depuis le paquet `1080ti.2`) ; pour en couper un, dans `config-gtx10.cmd` : `GTX10_OMBRES=off`, `LARP_REFLEX=on`, `LARP_ONE_QUEUE=0`. Le lanceur allume aussi, sans coût mesuré, trois réglages repris d'autres projets : `LARP_KEEP_EMPTY_HEAPS` (contre les pertes de la carte en longue partie), `LARP_AUDIO_LOCK` (son) et `LARP_TILES_BARRIER` (tuiles noires de l'éclairage) ; `0` pour les couper. Avec le pack d'origine, ajouter les trois lignes ci-dessous.

Mesurés sur une GTX 1080 Ti, sortie 1920x1080, échelle `balanced` (0.58), même sauvegarde et même vue, 60 s par essai, références refaites tous les 4 à 5 essais (détail : [docs/NOTES.md](docs/NOTES.md), campagnes du 10 au 11/12) :

| Réglage, dans `config-gtx10.cmd` | Gain |
|---|---|
| `set "GTX10_OMBRES=far"` (ombres lointaines du soleil sans les objets mesh) | +6 à +8 % |
| `set "LARP_REFLEX=off"` | +5 % |
| `set "LARP_ONE_QUEUE=1"` | +4 à +5 % |
| **les trois ensemble** | **+10 %** (19,6 → 21,6 img/s) |

- **Échelle** : `upscaler_mode = balanced` (F10 > Picture). Plus bas, on gagne peu : la carte est limitée par le nombre d'objets dessinés plus que par les pixels. L'échelle 0.5 avec `GTX10_NETTETE=0.2` ajoute environ +12 %, pour une image plus douce.
- **Sortie en 1280x720** : +12 %, mais l'image est nettement plus floue.
- **Génération d'images** (F10) : plus fluide à l'œil, mais une traînée derrière la voiture quand on roule vite.

Mesuré **sans effet** sur cette carte : les réglages « non testés » du jeu (distances, herbe, véhicules, illumination globale…), les textures un cran plus bas, les réglages des fils du processeur, couper plus d'ombres que `far`, couper des programmes du jeu (ce qui pèse se voit à l'écran), larp 1.3.1 à 0.58. Aucun plantage sur plus de 110 lancements de mesure.

Le son qui crépite quand beaucoup de sons partent d'un coup n'est pas complètement réglé.

### FSR 4 par HelixSR (en option, à installer soi-même)

[HelixSR](https://github.com/lonewolf0622/HelixSR) fait tourner FSR 4 sur les cartes qui ne l'ont pas. Sur la 1080 Ti, il marche avec ce pack : le journal dit « tier 1 », et l'image est au moins aussi bonne qu'avec FSR 3.1 (jugée à l'œil, vitesse non mesurée). Il n'est pas dans le zip : sa licence n'autorise à redistribuer que son zip officiel complet, et sa DLL est fermée (sources non publiées), d'un auteur indépendant. À prendre seulement sur [sa page de releases](https://github.com/lonewolf0622/HelixSR/releases) (essayé avec la v3.4.1, `HelixSR-3.4.1.zip`, SHA-256 `31ab3fcee0aa385712c123c6717dc579c60aeaeff40f705dbe91753f96ac46da`). Ne lancer ni son installateur ni HelixSR Desktop : seule une DLL sert.

1. Dans `C:\Larp\bin\fsr\`, renommer `amd_fidelityfx_upscaler_dx12.dll` en `amd_fidelityfx_upscaler_dx12.amd.dll` (HelixSR revient à celui-ci s'il ne peut pas démarrer).
2. Y copier `HLX-FSR4\amd_fidelityfx_upscaler_dx12.dll` du zip de HelixSR.
3. Lancer le jeu, upscaler sur FSR (F10). `bin\fsr\HLX_FSR.log` doit dire « HLX-FSR-4 loaded » et « tier 1 ».

Retour à FSR 3.1 : supprimer le fichier de HelixSR et renommer `.amd.dll` en `.dll`.

---

## Sécurité

> [!CAUTION]
> Télécharge ce paquet uniquement depuis les [Releases de ce fork](../../releases), le pack d'origine depuis [les siennes](https://github.com/cicicitroen/pascal-gtx10/releases), et larp depuis [ses releases](https://github.com/larpcity/larp/releases). Vérifie les SHA-256 indiqués dans la release.
>
> **N'exécute rien qui vienne d'une autre personne** si tu ne sais pas exactement ce que ça fait : scripts (`.ps1`, `.cmd`, `.bat`), `.exe`, `.dll` ou zips proposés dans une *Pull Request*, une *Issue*, un commentaire, un autre fork, Discord ou ailleurs, même s'ils disent « corriger » le pack.

## Cartes

Ce fork est mesuré sur une **GTX 1080 Ti** : **20 à 22 img/s** en ville, sortie 1920x1080, échelle `balanced`, réglages conseillés allumés. Le reste du tableau vient du [pack d'origine](https://github.com/cicicitroen/pascal-gtx10), avec sa version de larp.

| Carte | État |
|---|---|
| GTX 1080 8 Go | testée par le pack d'origine : 15 à 22 img/s en rendu 0.4 |
| GTX 1080 Ti | **ce fork** : 20 à 22 img/s mesurés ; 22 à 30 img/s chez des joueurs du pack d'origine (son issue #3) |
| GTX 1070 Ti | rendu correct à 15–23 img/s, mais plantage du pilote (`DEVICE_HUNG`) après 9 à 20 min chez un joueur (pack d'origine, issue #4) |
| GTX 1070, Quadro P3000/P4000 et autres Pascal 6 Go et plus | pas testées : devrait marcher en théorie, sans garantie |
| GTX 1060 6 Go | pas testée : peu probable (mémoire vidéo juste, image très lente) |
| GTX 1060 3 Go, 1050 Ti, 1050 | ne marchera pas : le jeu occupe environ 5 Go de mémoire vidéo |

> Rien du jeu n'est fourni ni modifié. Les pipelines (shaders compilés) ne sont pas partagés : ce sont des dérivés du jeu, propres à chaque carte et pilote. larp les compile au premier lancement.

## Prérequis

- Windows 10 ou 11, 64 bits.
- Une GTX 10 (voir le tableau), avec un pilote NVIDIA récent.
- Processeur avec **AVX2** (exigé par le patch mesh, `d3d12.dll`).
- Mémoire vive : le pack d'origine est testé avec 32 Go.
- Environ **8 Go libres** sur le disque de `C:\Larp` : larp et le pack (~0,5 Go), plus les pipelines compilés, qui grossissent en jouant (5 Go après plusieurs jours de jeu).
- Le jeu, **d'origine** (l'exe que larp connaît, voir plus bas).
- Rien d'autre à installer : les DLL Visual C++ sont dans le zip de larp.

## Installer pas à pas

1. Télécharger `larp-v1.3.0-windows-FULL.zip` dans la [release v1.3.0 de larp](https://github.com/larpcity/larp/releases/tag/v1.3.0) et l'extraire dans `C:\` (le zip contient déjà un dossier `Larp` → `C:\Larp`). Un SSD de préférence ; un autre lecteur que `C:` marche aussi (`D:\Larp`...).
2. Télécharger le paquet (`GTX10-pack-v1.3.0-1080ti.….zip`) dans les [**Releases de ce fork**](../../releases) et l'extraire **dans `C:\Larp`** (remplacer les fichiers : `bin\larp.exe`, `bin\d3d12.dll` et `bin\shader-replace` sont remplacés). Chaque paquet ne va qu'avec la version de larp indiquée dans sa release.
3. Lancer **`Jouer-GTX10.cmd`**. Au premier lancement :
   - langue : **F**rançais (défaut) ou **E**nglish ;
   - dossier du jeu (celui qui contient `game_scarlett_master.exe`) : **ouvre-le dans l'Explorateur et fais-le glisser dans la fenêtre noire**, puis Entrée ;
   - ce jeu doit être **d'origine**, pas modifié par AMRIATO : son lanceur change `game_scarlett_master.exe` (il laisse l'original en `.stock` à côté) et larp refuse alors de le lancer. Si tu utilises AMRIATO, garde une copie du jeu à part pour larp ;
   - clavier : **A**ZERTY (défaut en français) ou **Q**WERTY (défaut en anglais) ;
   - commandes : **C**lavier-souris (défaut) ou **M**anette : avec la manette, ses boutons s'affichent à l'écran au lieu des touches du clavier.

   Réponses gardées dans `config-gtx10.cmd` (le supprimer pour reposer les questions).
4. Premier lancement : larp compile environ 60 000 pipelines pour ta carte (compteur en haut de l'écran ; **de 30 min à 2 h 30**, une seule fois, puis après chaque mise à jour du pilote), puis écran « Sélecteur de profil » → Entrée. Les gels en jeu disparaissent une fois les décors vus.
   Pendant cette attente, 6 threads compilent ; en jeu, 2 seulement (au-delà, le pilote a planté). Si le premier lancement plante, mettre `GTX10_THREADS_MENU=2` dans `config-gtx10.cmd` et relancer : ce qui est déjà compilé est gardé.

**Mise à jour depuis le pack d'origine ou un paquet précédent** : renommer l'ancien dossier (`C:\Larp` → `C:\Larp-old`), refaire les étapes 1 et 2 avec les nouveaux zips, puis recopier de l'ancien dossier `data\` (sauvegardes et réglages), `config-gtx10.cmd` et `ambient-live.txt`. Si la version de larp a changé, les pipelines sont recompilés une fois. Si `LARP_D3D12_DEBUG=1` traîne dans `config-gtx10.cmd`, le retirer : il coûte des img/s.

**Manette** : répondre **M** à la question « Commandes » ; déjà configuré, mettre `set "GTX10_MANETTE=1"` dans `config-gtx10.cmd` (la ligne manque dans les configurations faites avant : l'ajouter). Les boutons de la manette s'affichent alors à l'écran (Xbox, ou PlayStation avec `SDL3.dll`) ; le clavier marche toujours. Manette PlayStation (DualShock 4 / DualSense) : ajouter `SDL3.dll` ([SDL 3](https://github.com/libsdl-org/SDL/releases), licence zlib) dans `bin\`. Manette Xbox : rien d'autre à faire.

**En jeu** : `F10` menu de larp (puis `F6` pour rendre la souris au jeu), `F9` panneau de performance. La lumière se règle sans relancer dans `ambient-live.txt` : voir [docs/REGLAGES.md](docs/REGLAGES.md).

### Touches (profil clavier + souris)

| Action | AZERTY | QWERTY |
|---|---|---|
| Se déplacer | Z Q S D | W A S D |
| Viser / tirer | clic droit (ou W) / clic gauche | clic droit (ou Z) / clic gauche |
| Sauter / escalader | Maj | Maj |
| Courir | Ctrl | Ctrl |
| Mêlée | Espace | Espace |
| S'accroupir | R | R |
| Couverture | A | Q |
| Monter / ouvrir | F | F |
| Klaxon / phares | G / H | G / H |

Modifiables dans `controls-azerty.ini` / `controls-qwerty.ini` ou en jeu (F10 > Controls).

## Ce que fait le pack

| Fichier | Rôle |
|---|---|
| `bin\larp.exe` | larp 1.3.0 + patch GTX10 + ajouts de ce fork (sources : [`larp/`](larp)) |
| `bin\shader-replace\` | shaders de remplacement de larp compilés avec le patch (ceux du zip larp d'origine ne vont qu'avec son exe) |
| `bin\d3d12.dll`, `bin\meshemu\` | patch mesh shaders (sources : [`meshemu/`](meshemu)) |
| `bin\fsr\` | AMD FSR 3.1 à la place du FSR4 du jeu (image noire sinon) |
| `Jouer-GTX10.cmd` | lanceur : carte, clavier, langue, manette, programmes écartés, réglages conseillés allumés |
| `settings-gtx10.ini` | réglages graphiques conseillés, posés au premier lancement |
| `ambient-live-defaut.txt` | réglages de lumière validés |

Détail des mesures, défauts connus et plantages : [docs/NOTES.md](docs/NOTES.md).

## Compiler soi-même

Voir [docs/COMPILER.md](docs/COMPILER.md). En bref : Rust + VS Build Tools + Windows SDK, puis `outils\compiler-larp.ps1` et `outils\compiler-meshemu.ps1`.

## Faire évoluer le pack avec Claude

[CLAUDE.md](CLAUDE.md) décrit la méthode suivie (réglages en direct, bancs A/B sur vue fixe, captures, règles de sécurité). Avec Claude Code : cloner, ouvrir le dossier, et décrire ce qui ne va pas dans le jeu.

## Licences

larp et meshemu : GPL-3.0 ([larp/LICENSE](larp/LICENSE), [meshemu/LICENSE](meshemu/LICENSE)). Le pack (lanceur, scripts, docs) : GPL-3.0 aussi. FSR 3.1 : licence AMD. Projets dont on a repris des idées ou du code : larp, VIctory-Hydra (lumière de substitution), AMRIATO (liste des programmes mesh écartés), meshemu (JamieTheAnything), darner-nomesh-patch (option des ombres lointaines, GPL-3.0). Ce fork reprend aussi des réglages et correctifs de VODKA, d'opex, de ReVIctory et de PR de larp : sources dans [docs/NOTES.md](docs/NOTES.md).
