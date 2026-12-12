# Pack GTX10 pour GTX 1080 Ti

*[English](README.en.md)*

Fork de [cicicitroen/pascal-gtx10](https://github.com/cicicitroen/pascal-gtx10), le pack qui rend le jeu jouable avec [larp](https://github.com/larpcity/larp) sur les cartes NVIDIA GTX 10. Ce fork est consacré à la **GTX 1080 Ti** : réglages mesurés sur cette carte, et ce qui les accompagne.

## Installer

**Paquet prêt à l'emploi, v1.2** (larp 1.3.1, le patch GTX10, les ombres lointaines « optimisées », les réglages repris de VODKA, deux gardes contre la perte de la carte, le lanceur et le reste) : dans les [Releases de ce fork](../../releases), avec ses SHA-256. Il se pose sur larp **1.3.1** ; la page de la release donne le pas à pas. Fabriqué par `outils/paquet.ps1`, mesuré seulement sur une GTX 1080 Ti. La v1.1 (larp 1.3.1) et la v1.0 (larp 1.3.0) restent dans les Releases.

Il s'installe en trois gestes : [pas à pas plus bas](#installer-pas-à-pas) ; depuis la v1.1, [une seule étape](#mettre-à-jour-depuis-la-v11) ; depuis la v1.0, voir [la mise à jour](#mettre-à-jour-depuis-la-v10). Avec le pack d'origine, on peut aussi n'en prendre qu'une partie :
- **Réglages conseillés seuls** ([plus bas](#réglages-conseillés-sur-gtx-1080-ti)) : `GTX10_OMBRES=far`, `LARP_REFLEX` et `LARP_ONE_QUEUE` marchent déjà avec le pack d'origine v1.2. Rien à compiler : ajouter les lignes à `config-gtx10.cmd`.
- **Lanceur** (manette, netteté) : remplacer `C:\Larp\Jouer-GTX10.cmd` par [`jeu/Jouer-GTX10.cmd`](jeu/Jouer-GTX10.cmd), puis supprimer `config-gtx10.cmd` pour que le lanceur repose ses questions. Il allume des réglages que seul l'exe de ce fork connaît ; un exe qui ne les connaît pas les ignore.
- **larp 1.3.1 et le reste** : compiler (`outils/compiler-larp.ps1`, `outils/compiler-meshemu.ps1`, voir [docs/COMPILER.md](docs/COMPILER.md)), puis remplacer `bin\larp.exe`, `bin\d3d12.dll` **et le dossier `bin\shader-replace`** (refait par la compilation dans `larp\target\shader-replace` : celui d'un autre exe fait refuser des programmes du jeu). `outils/paquet.ps1` rassemble le tout. Il faut Rust, les Build Tools C++ de Visual Studio et un DXC récent (Windows SDK 10.0.22621 ou plus ; un SDK plus ancien refuse le HLSL 2021 : poser alors `$env:DXC` vers un [DXC](https://github.com/microsoft/DirectXShaderCompiler/releases) récent). Au premier lancement, larp retraduit ses shaders, puis compile de nouveau ses pipelines (larp 1.3.1 a changé leur format).

## Ce que ce fork ajoute

Tout est dans la branche `main`. Depuis la v1.1, **tout ce qui suit est allumé par défaut** par le lanceur, sauf mention ; chaque réglage se coupe par une ligne dans `config-gtx10.cmd`, donnée en commentaire dans [`jeu/Jouer-GTX10.cmd`](jeu/Jouer-GTX10.cmd) (et [plus bas](#couper-un-réglage)).

**Végétation complète** (v1.2) : les feuillages des arbres, les haies et les buissons sont dessinés, alors que les v1.0 et v1.1 écartaient les 34 programmes les plus lourds (arbres sans feuilles, issues #7 et #8). Coût mesuré sur une GTX 1080 Ti : environ 10 % d'images par seconde (19,0 contre 21 img/s ; 3 à 6 ms de carte par image). La première fois, ces programmes se compilent en jouant (petits gels). `set "GTX10_FEUILLES=0"` reprend le comportement de la v1.1.

**Lanceur**
- **Manette** : le lanceur demande « Clavier-souris ou Manette » ; avec la manette, ce sont ses boutons qui s'affichent à l'écran (proposé au pack d'origine).
- **Netteté de FSR** : `GTX10_NETTETE=0.2` (de `off` à `1`, 0.5 par défaut) pour une image plus douce (proposé au pack d'origine).

**larp 1.3.1** (au lieu de 1.2.6 pour le pack d'origine, 1.3.0 pour la v1.0), patch GTX10 porté, avec en plus :
- **Ombres lointaines « optimisées »** : les deux cascades lointaines des ombres du soleil redessinées une image sur trois, leurs constantes gelées avec l'atlas entre deux (8e version du gel). Ligne **F10 > Ombres lointaines**, en direct : complètes, optimisées, allégées (sans les objets mesh, l'ancien `GTX10_OMBRES=far`). Le choix fait dans F10 passe avant le lanceur.
- **Son** : décodage XMA d'avance, décodeur en priorité haute, Opus et réverbération sur des fils à part (repris de VODKA et de la PR larp #3858), mémoire du son tenue en RAM (`LARP_AUDIO_LOCK`) : contre les grésillements quand beaucoup de sons partent.
- **Réglages repris de VODKA, d'opex et de PR de larp encore ouvertes**, côté processeur et stabilité : listes de commandes traduites par des fils (`LARP_DEFER_LISTS`), tas de textures gardés, barrières des tuiles de l'éclairage, verrous de descripteurs répartis, cache des textures par fil, tas alimenté hors verrou, copies retenues, liaison sous un seul verrou, tampons des dessins gardés, mips regardés une fois par image, attente courte en boucle. Leur gain n'est pas prouvé sur une 1080 Ti, où la carte reste le plafond ; mesures et sources : [docs/NOTES.md](docs/NOTES.md).
- **Densité de la foule et de la circulation** réglables en jeu (F10), nombres dénormaux ramenés à zéro (repris de VODKA).
- **Contre la perte de la carte** (v1.2 ; le jeu se ferme sur « device removed », Xid 13 dans le journal de Windows) : copies « alias » refaites quand la texture derrière elles a changé (PR larp [#1998](https://github.com/larpcity/larp/pull/1998)), envois FSR plus grands que les tailles données à sa création écartés au lieu d'être passés à FSR (repris de [pascalvodka](https://github.com/CheatoOfficial/pascalvodka)). Ce sont des gardes : elles n'agissent que si le cas se présente, et le journal de larp le dit. Elles ont tourné en jeu sans rien changer à l'image ni à la vitesse ; qu'elles évitent ce plantage n'est **pas encore prouvé** (il ne se reproduit pas à la demande).
- **Processeur de plus de 8 cœurs** (v1.2, option coupée) : `set "GTX10_COEURS=1"` donne 16 fils à la traduction des listes et 12 aux ombres (8 et 6 sinon). Aucun gain mesuré à l'arrêt sur une GTX 1080 Ti, où la carte reste le plafond ; à essayer en ville si le processeur est chargé.
- **Coupés** (à l'essai, voir les notes) : envois découpés ou partis d'avance (`LARP_SPLIT_LATE`, `LARP_SUBMIT_AHEAD`), passes du traducteur de shaders (`LARP_SHADER_RAW_LOADS`, `LARP_HOST_FLOAT`, fp16) ; chaque passe demande sa propre compilation des pipelines.

**meshemu** : shaders « corner » allégés (`MESHEMU_CORNER_SET=lite`), validés au rendu, faits avant chaque lancement par `bin\meshemu-corner-maj.ps1` pour les paires déjà vues.

**Outils de mesure** : [`outils/campagne.ps1`](outils/campagne.ps1) relance le jeu sur la même sauvegarde et la même vue, relève les images par seconde, prend une capture, et peut couper des programmes du jeu un par un. `LARP_CARD_TIMES=300` donne le temps de la carte par image et par programme.

**Branche à l'essai** : [`essai-1112`](../../tree/essai-1112) : deux arrondis fp16 des shaders (écartés : voitures noires), cinq correctifs de stabilité de larp.

## Réglages conseillés sur GTX 1080 Ti

Tous **allumés par défaut** par le lanceur de la v1.1 (liste et façon de les couper : [plus bas](#couper-un-réglage)). Avec le pack d'origine, ajouter à `config-gtx10.cmd` les trois lignes du tableau (son exe ne connaît pas les ombres « optimisées » : `GTX10_OMBRES=far` y donne les ombres allégées).

Mesurés sur une GTX 1080 Ti, sortie 1920x1080, échelle `balanced` (0.58), même sauvegarde et même vue, 60 s par essai, références refaites tous les 4 à 5 essais (détail : [docs/NOTES.md](docs/NOTES.md), campagnes du 10 au 11/12) :

| Réglage, dans `config-gtx10.cmd` | Gain |
|---|---|
| `set "GTX10_OMBRES=far"` (ombres lointaines du soleil sans les objets mesh) | +6 à +8 % |
| `set "LARP_REFLEX=off"` | +5 % |
| `set "LARP_ONE_QUEUE=1"` | +4 à +5 % |
| **les trois ensemble** | **+10 %** (19,6 → 21,6 img/s) |

- **Échelle** : `upscaler_mode = balanced` (F10 > Picture). Plus bas, on gagne peu : la carte est limitée par le nombre d'objets dessinés plus que par les pixels. L'échelle 0.5 avec `GTX10_NETTETE=0.2` ajoute environ +12 %, pour une image plus douce.
- **Sortie en 1280x720** : +12 %, mais l'image est nettement plus floue.
- **Reflets d'objectif** (F10 > Image) : désactivés dans les réglages posés par la v1.2 à l'installation ; ils dessinent une étoile et une tache arc-en-ciel autour des lampes, éblouissantes la nuit. Après une mise à jour, les couper à la main.
- **Génération d'images** (F10) : plus fluide à l'œil, mais une traînée derrière la voiture quand on roule vite.

Mesuré **sans effet** sur cette carte : les réglages « non testés » du jeu (distances, herbe, véhicules, illumination globale…), les textures un cran plus bas, les réglages des fils du processeur, couper plus d'ombres que `far`, couper des programmes du jeu (ce qui pèse se voit à l'écran), larp 1.3.1 à 0.58. Aucun plantage sur plus de 110 lancements de mesure.

Les ombres « optimisées », défaut de la v1.1, gardent les objets dans les ombres lointaines : à l'arrêt hors de la ville, elles vont aussi vite que `far` (mesuré sur la même vue). **En ville**, le gel ne reconnaît pas toujours l'image ; par prudence, les ombres lointaines sont alors redessinées à chaque image : pas de clignotement continu (au pire une ou deux images fausses quand il perd pied), mais pas de gain non plus, c'est le coût des ombres complètes. Pour plus d'img/s en ville : F10 > Ombres lointaines > allégées.

Le son qui crépite quand beaucoup de sons partent d'un coup n'est pas complètement réglé.

### Couper un réglage

Le lanceur allume les réglages du pack seulement s'ils ne sont pas déjà posés. Pour en couper un, ajouter sa ligne à `config-gtx10.cmd` (et la retirer pour revenir au défaut). Une ligne vide (`set "LARP_DEFER_LISTS="`) ne coupe rien : elle rend le défaut.

| Réglage (défaut) | Pour le couper |
|---|---|
| végétation complète (v1.2) | `set "GTX10_FEUILLES=0"` (arbres sans feuilles, comme la v1.1 : environ +10 % d'img/s) |
| ombres lointaines « optimisées » | `set "GTX10_OMBRES=off"` (complètes) ou `far` (allégées), ou F10 > Ombres lointaines |
| Reflex coupé, une seule file | `set "LARP_REFLEX=on"`, `set "LARP_ONE_QUEUE=0"` |
| shaders « corner » allégés de meshemu | `set "MESHEMU_CORNER_SET=off"` |
| son tenu en RAM | `set "LARP_AUDIO_LOCK=0"` |
| **listes traduites par des fils** : premier suspect si le jeu plante (combinaison neuve avec larp 1.3.1) | `set "LARP_DEFER_LISTS=0"` |
| tas de textures gardés, barrières des tuiles | `set "LARP_KEEP_EMPTY_HEAPS=0"`, `set "LARP_TILES_BARRIER=0"` |
| verrous répartis, cache des textures par fil, tas alimenté hors verrou | `set "LARP_DESCRIPTOR_STRIPES=0"`, `set "LARP_TEXTURE_AT_CACHE=0"`, `set "LARP_OPT_FEED_UNLOCKED=0"` |
| copies retenues, un seul verrou, tampons gardés, mips une fois par image | `set "LARP_COPY_MEMO=0"`, `set "LARP_ONE_LOCK_BIND=0"`, `set "LARP_SCRATCH_REUSE=0"`, `set "LARP_MIPS_TRIM_ONCE=0"` |
| attente courte en boucle (50 µs) | `set "LARP_WAIT_SPIN_US=0"` |
| gardes contre la perte de la carte (v1.2) : copies alias refaites, envois FSR vérifiés | `set "LARP_ALIAS_RECHECK=0"`, `set "LARP_FSR_CHECK=0"` |

Si le jeu plante alors qu'il tenait en v1.0 : couper d'abord `LARP_DEFER_LISTS`, puis les autres un par un.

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

1. Télécharger `larp-v1.3.1-windows-FULL.zip` dans la [release v1.3.1 de larp](https://github.com/larpcity/larp/releases/tag/v1.3.1) (la version Windows NVIDIA) et l'extraire dans `C:\` (le zip contient déjà un dossier `Larp` → `C:\Larp`). Un SSD de préférence ; un autre lecteur que `C:` marche aussi (`D:\Larp`...).
2. Télécharger le paquet `GTX10-pack-v1.2.zip` dans les [**Releases de ce fork**](../../releases) et l'extraire **dans `C:\Larp`** (remplacer les fichiers : `bin\larp.exe`, `bin\d3d12.dll` et `bin\shader-replace` sont remplacés). Chaque paquet ne va qu'avec la version de larp indiquée dans sa release : la v1.2 et la v1.1 avec larp 1.3.1, la v1.0 avec larp 1.3.0.
3. Lancer **`Jouer-GTX10.cmd`**. Au premier lancement :
   - langue : **F**rançais (défaut) ou **E**nglish ;
   - dossier du jeu (celui qui contient `game_scarlett_master.exe`) : **ouvre-le dans l'Explorateur et fais-le glisser dans la fenêtre noire**, puis Entrée ;
   - ce jeu doit être **d'origine**, pas modifié par AMRIATO : son lanceur change `game_scarlett_master.exe` (il laisse l'original en `.stock` à côté) et larp refuse alors de le lancer. Si tu utilises AMRIATO, garde une copie du jeu à part pour larp ;
   - clavier : **A**ZERTY (défaut en français) ou **Q**WERTY (défaut en anglais) ;
   - commandes : **C**lavier-souris (défaut) ou **M**anette : avec la manette, ses boutons s'affichent à l'écran au lieu des touches du clavier.

   Réponses gardées dans `config-gtx10.cmd` (le supprimer pour reposer les questions).
4. Premier lancement : larp compile environ 60 000 pipelines pour ta carte (compteur en haut de l'écran ; **de 30 min à 2 h 30**, une seule fois, puis après chaque mise à jour du pilote), puis écran « Sélecteur de profil » → Entrée. Les gels en jeu disparaissent une fois les décors vus.
   Pendant cette attente, 6 threads compilent ; en jeu, 2 seulement (au-delà, le pilote a planté). Si le premier lancement plante, mettre `GTX10_THREADS_MENU=2` dans `config-gtx10.cmd` et relancer : ce qui est déjà compilé est gardé.

### Mettre à jour depuis la v1.1

Même larp (1.3.1) : rien à refaire de son côté.

1. Jeu fermé, extraire `GTX10-pack-v1.2.zip` **dans `C:\Larp`** en remplaçant les fichiers. `config-gtx10.cmd`, `data\` (sauvegardes, réglages) et `ambient-live.txt` ne sont pas touchés.
2. Si tu avais mis la DLL de FSR 4 (HelixSR) dans `bin\fsr\` : la recopier, le zip remet celle de FSR 3.1 ([plus haut](#fsr-4-par-helixsr-en-option-à-installer-soi-même)).
3. Lancer `Jouer-GTX10.cmd`. Le premier démarrage prend le temps habituel (environ 3 min avant d'être en jeu sur une GTX 1080 Ti) ; larp refait des pipelines en arrière-plan, d'où quelques petits gels au début.

### Mettre à jour depuis la v1.0

Même marche à suivre depuis le pack d'origine.

1. Jeu fermé, renommer l'ancien dossier : `C:\Larp` → `C:\Larp-old`.
2. Refaire les étapes 1 et 2 avec les nouveaux zips (larp 1.3.1, puis le paquet v1.2).
3. Recopier de `C:\Larp-old` dans `C:\Larp` : `data\` (sauvegardes et réglages), `cache\` (la liste des pipelines déjà vus), `config-gtx10.cmd` et `ambient-live.txt`. Facultatif : `bin\meshemu\dump` et `bin\meshemu\cache`, pour que meshemu ne refasse pas ses conversions.
4. Dans `config-gtx10.cmd`, retirer `set "GTX10_OMBRES=far"` si tu l'avais ajouté (conseillé avec la v1.0) : sinon tu restes en ombres allégées. `LARP_REFLEX=off` et `LARP_ONE_QUEUE=1` peuvent rester. Si `LARP_D3D12_DEBUG=1` traîne, le retirer : il coûte des img/s.
5. Lancer `Jouer-GTX10.cmd`.

À savoir :
- **Le 1er lancement retraduit tout** : larp 1.3.1 a changé le format de son cache, chaque pipeline est traduit et compilé de nouveau. C'est aussi long qu'un tout premier lancement, parfois plus : laisse faire. `Jouer-GTX10.cmd precompile` le fait sans entrer en jeu, puis quitte.
- **Si chaque démarrage reste lent** (des minutes de compteur à chaque fois, pas seulement le premier) : le cache de shaders du pilote NVIDIA est plein (8 Go) et ne garde plus ceux de larp, qui sont alors recompilés à chaque démarrage. Jeu fermé : **Panneau de configuration NVIDIA > Paramètres 3D > Gérer les paramètres 3D > onglet Paramètres globaux > Taille du cache du shader** : **100 Go** ou **Illimitée**, puis Appliquer. Le démarrage suivant est encore long, les autres ne le sont plus.
- Le choix fait dans F10 > Ombres lointaines est gardé dans `data\` et passe avant le lanceur ; F10 > « défaut » rend la main au lanceur.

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
| `bin\larp.exe` | larp 1.3.1 + patch GTX10 + ajouts de ce fork (sources : [`larp/`](larp)) |
| `bin\shader-replace\` | shaders de remplacement de larp compilés avec le patch (ceux du zip larp d'origine ne vont qu'avec son exe) |
| `bin\d3d12.dll`, `bin\meshemu\` | patch mesh shaders (sources : [`meshemu/`](meshemu)) ; `bin\meshemu-corner-maj.ps1` fait avant chaque lancement les shaders « corner » des paires déjà vues, et leur version allégée |
| `bin\fsr\` | AMD FSR 3.1 à la place du FSR4 du jeu (image noire sinon) |
| `Jouer-GTX10.cmd` | lanceur : carte, clavier, langue, manette, programmes écartés, réglages du pack allumés (chacun avec la ligne qui le coupe) |
| `settings-gtx10.ini` | réglages graphiques conseillés, posés au premier lancement |
| `ambient-live-defaut.txt` | réglages de lumière validés |

Détail des mesures, défauts connus et plantages : [docs/NOTES.md](docs/NOTES.md).

## Compiler soi-même

Voir [docs/COMPILER.md](docs/COMPILER.md). En bref : Rust + VS Build Tools + Windows SDK, puis `outils\compiler-larp.ps1` et `outils\compiler-meshemu.ps1`.

## Faire évoluer le pack avec Claude

[CLAUDE.md](CLAUDE.md) décrit la méthode suivie (réglages en direct, bancs A/B sur vue fixe, captures, règles de sécurité). Avec Claude Code : cloner, ouvrir le dossier, et décrire ce qui ne va pas dans le jeu.

## Licences

larp et meshemu : GPL-3.0 ([larp/LICENSE](larp/LICENSE), [meshemu/LICENSE](meshemu/LICENSE)). Le pack (lanceur, scripts, docs) : GPL-3.0 aussi. FSR 3.1 : licence AMD. Projets dont on a repris des idées ou du code : larp, VIctory-Hydra (lumière de substitution), AMRIATO (liste des programmes mesh écartés), meshemu (JamieTheAnything), darner-nomesh-patch (option des ombres lointaines, GPL-3.0). Ce fork reprend aussi des réglages et correctifs de VODKA, d'opex, de ReVIctory et de PR de larp : sources dans [docs/NOTES.md](docs/NOTES.md).
