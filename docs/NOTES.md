# Notes techniques (ce qu'on a mesuré)

Tout a été mesuré sur une GTX 1080 8 Go, larp 1.2.3, sortie 1920x1080, rendu FSR 3.1 à 0.4. Les chiffres d'img/s viennent du panneau de larp (F9) ou de son log.

## Performance

- **La carte est le plafond** : la ligne du log « the card about N% busy » est à 95–100 % et suit les img/s. ~41–50 ms de GPU par image → 15–22 img/s.
- Les img/s suivent le **nombre de draws**, pas les pixels : ~20 % seulement du temps dépend de la résolution interne. Échelle 0.333 : +3 % (feuillage en blocs) ; 0.5 : −8 %.
- L'émulation des mesh shaders (d3d12.dll) prend 1/3 à 40 % du temps GPU. `meshemu\wave-reads-all.txt` fait passer ~950 paires de la voie lente (compute + barrière + draw) à la voie « corner » (un draw) : +23 % chez Jason. `bin\meshemu-corner-maj.ps1` (lancé par le lanceur) convertit les paires vues aux parties précédentes.
- Réglages F10 « bas » : chacun ±1–7 %. Ensemble : ~+4 %.
- Le zip larp 1.2.3 FULL livre l'Agility SDK 1.620 (`bin\D3D12\D3D12Core.dll`). Avec lui, sur une GTX 1080 + meshemu, le jeu plante ~5 s après l'entrée en jeu : « a host command list did not close (0x80004005) ». Avec la couche de debug D3D12, plus de plantage (elle masque le problème). Le lanceur v1.0 mettait `LARP_AGILITY=0` (runtime D3D12 de Windows), comme une installation sans `bin\D3D12`. Écartés en cherchant : langue, sauvegarde, réglages, caches, `msvcp140/vcruntime140` du zip, exe et d3d12.dll.
  - Retour des joueurs (issues #1, #2, #3, #5) : sous **Windows 10**, le runtime de Windows n'a pas les barrières « enhanced » (SDK 602, ou 4 sur un vieux Windows 10) → larp ne crée aucun périphérique, le jeu ne démarre pas. Avec l'Agility SDK, ils retombent sur le plantage ; la couche de debug le masque (22 à 30 img/s sur 1080 Ti).
  - Cause (trouvée le 8/12, pack v1.1) : meshemu. Avec l'Agility SDK 1.620, chaque command list reçoit sa propre vtable, sur le tas, remplie pour le GPU : DispatchMesh y pointe vers un bout de code « non supporté » qui fait échouer le `Close` (E_FAIL) sur une carte sans mesh shaders. meshemu accrochait ses hooks vtable par vtable, avec 8 places : au-delà de 8 listes, les suivantes n'étaient plus accrochées et leurs DispatchMesh partaient tels quels. La couche de debug et DRED enveloppent les listes (une seule vtable), d'où le masquage. Correctif (`meshemu/proxy/proxy.cpp`, `HookSlot`/`OrigFor`) : une vtable est rangée par « sorte » (QueryInterface et GetType, slots 0 et 8) et par original ; une vtable de même sorte est accrochée sans nouvelle place, et son original est celui de sa sorte. Vérifié : 6 min en jeu avec l'Agility 1.620, sans couche de debug, plus de 7 millions de draws émulés.
  - Fausse piste : les barrières `SyncAfter = NONE` corrigées dans larp 1.2.5 (#2389) ne changeaient rien à ce plantage. Pour retrouver une liste refusée : build `diagnostics` + `LARP_GTX10_NOTES=1`, le log liste ses commandes et le module de son DispatchMesh (`D3D12Core.dll` = liste non accrochée).
- larp 1.2.6 arrête le jeu (code 78) sur une carte sans `SV_Barycentrics`. Le patch continue quand meshemu est chargé, comme en 1.2.3. En pratique aucun pipeline n'est refusé (0 dans 41 logs) : meshemu-conv retire les barycentriques des pixel shaders qui vont avec un mesh shader (`remove_barycentrics` : entrées interpolées par la carte, barycentriques au centre du triangle), la même méthode que le repli de darner-nomesh-patch.
- `LARP_PRELOAD_THREADS` au-delà de 2 : le pilote (nvwgf2umx.dll) plantait parfois en compilant (4 et 12 testés en jeu, sur un PC dont la RAM était instable à ce moment-là). Le premier lancement à 2 threads prend ~2 h 20 (~430 pipelines/min sur un Ryzen 7 3700X). D'où `LARP_PRELOAD_THREADS_MENU` (ajouté par le patch) : `GTX10_THREADS_MENU` threads (6) pendant l'attente au menu, 2 en jeu.
- Chaque changement F10 marqué « (reset) » recrée les cibles de rendu : la VRAM monte (5,2 → 7,3 Go après ~20) puis 3 img/s. Relancer après une dizaine de changements.

## Image

- **Grain blanc / parquet blanc / tee-shirt bizarre en intérieur** : 3 programmes d'éclairage indirect parcourent des structures RT que rien ne construit et lisent n'importe quoi. Sautés par le lanceur (`LARP_SKIP_PIPELINES=f22a…,b58e…,f607…`), mêmes img/s.
- **Diffusion sous-surface** medium = grain blanc en bas des vêtements en mouvement ; low = propre.
- **Intérieurs noirs** sans RT : lumière de substitution (`ambient.rs`, portée de VIctory-Hydra), voir [REGLAGES.md](REGLAGES.md).
- **Éclairage dehors qui suivait l'écran en roulant** : le plancher (6 × l'estimation) passait au-dessus de la lumière du ciel du jeu. `knee` n'abaisse plus que ce plancher.
- **Bas d'écran noir / vue plongeante noire** : le plafond `most=4` écrasait la lumière du jeu quand l'écran est sombre. `most=12`.
- **Coins noirs la nuit sans lampe** : l'estimation y est quasi nulle (rien à l'écran pour l'alimenter) ; ni `most` ni `least` n'y font rien. Plancher absolu `night=0.05`.
- **Exposition** : l'EV de larp multipliait l'image finie puis coupait → blanc brûlé à +0.5. Épaule douce (`evsoft`).

## Défauts connus (non corrigés)

- **Parquet brillant de jour** (voile blanc granuleux) : reflet du ciel par les rayons de reflet qui ratent tous sans RT. Ni `most`, ni `ambient`, ni `raymiss`, ni `specular` n'y changent rien. Sauter au lancement `6d7fe7745ab9c6d8` (RaytraceVBuffer) + `3592426e3e9142d8` (Primary_Gather) rend le parquet mat **mais abîme l'eau** (plaques sombres bavées) : l'eau passe aussi par ces programmes. `17e736204a05a105` (PrefilterRadianceMips) : aucun effet. Piste : décider par pixel dedans/dehors dans un hook de reflets.
- **Lumière de jour dans la maison** (toujours là avec le pack v1.1, vu le 8/12) : intérieur de jour encore faux ; à reprendre avec le parquet ci-dessus.
- **Téléphone invisible en pleine journée** (8/12, pack v1.1) : le téléphone du personnage ne s'affiche pas de jour, s'affiche la nuit. Non étudié (piste : exposition / substitut de jour, ou un programme refusé).
- **Arbres et palmiers sans feuilles** (issues #7 et #8, packs v1.0 et v1.1) : **voulu** : `LARP_LEAVE_OUT` du lanceur reprend le préréglage « cars » d'AMRIATO (feuillages, traces de feu et leurs ombres, brume de chaleur : 34 programmes mesh). Mesuré avec AMRIATO sur la 1080 : les arbres coûtent ~20 ms par image. Les remettre = option à mesurer (img/s contre qualité).
- **Sol qui scintille** (issue #8, GTX 1080) : non reproduit ici.
- **Saccades d'une demi-seconde** (issue #8, GTX 1080 + i9-11900K) : absentes selon lui avec un autre patch « sans mesh ». Cause trouvée et corrigée le 8/12 (voir le comparatif plus bas) : meshemu compilait sur le thread de rendu les pipelines dont la conversion arrivait en cours de jeu. À confirmer par lui.
- **Points violets / bleus / verts sur la végétation aux jumelles** : présents avec tous les substituts coupés (ambient, specular, raymiss, night à 0) → rendu du jeu traduit, pas nos réglages.
- **Blocs sur l'eau par intermittence** : programmes 64 voies sur des vagues de 32 voies dans le traducteur ; VIctory-Hydra corrige ça (`VICTORY_LOOPS_WAVE`), pas encore porté.
- Transitoire ~1 s sombre + points lumineux après une désocclusion (accumulation du jeu).
- Compresseurs de textures BC1/BC3 (`CS_CompressBC1Mip0`, `CS_CompressBC3Mip0`) refusés par le compilateur NVIDIA en 1.2.3.
- **Son qui crépite quand beaucoup de sons partent d'un coup** (10/12, voiture dans une série de barrières en plastique ; processeur à beaucoup de cœurs, mais lents un par un) : larp décode tous les sons XMA sur **un seul fil** (« larp XMA decoder », `larp-hle/src/modules/audio.rs`, `wake_decoder`) ; une rafale de nouvelles voix le déborde et la sortie manque d'échantillons. Rien ne change côté son entre les packs v1.1 et v1.2. Essayé : `LARP_AUDIO_LOCK=1` (mémoire du son tenue en RAM, 251 Mo) : un peu mieux peut-être, pas réglé ; casque passé de 44,1 à 48 kHz (le jeu sort en 48 kHz). **Laissé à larp**, où des propositions sont en cours (non intégrées au 10/12) : [#2458](https://github.com/larpcity/larp/pull/2458) (décodage XMA sur 2 fils pour les scènes chargées), [#4649](https://github.com/larpcity/larp/pull/4649) (décodeur XMA AVX2), [#2022](https://github.com/larpcity/larp/pull/2022) (fils du son en classe « Pro Audio »). À reprendre quand l'une d'elles arrive dans une version de larp.

## Plantages vus

- **1070 Ti, pack v1.1** (issue #4) : `DEVICE_HUNG` au premier vol de voiture du prologue ; avec `dred`, rien en 30 min (dred ralentit et peut masquer le problème). En attente du log d'un plantage sans dred.
- `DXGI_ERROR_DEVICE_HUNG` (0x887A0006) + nvlddmkm 13/153 avec VRAM ~6,9 Go : larp ≥ 1.1.12 baisse le budget de streaming sur les cartes < 10 Go. Si ça revient : `Jouer-GTX10.cmd dred` (le log nomme la commande fautive ; −25 % d'img/s).
- Xid 13 « TEX LAYOUT » : un shader lit une texture avec un descripteur de mauvaise dimension.
- Sortie 1280x720 + FSR4 du jeu : division par zéro. Le pack force 1920x1080 et FSR 3.1.

## À faire (lanceur)

- **Choix « manette » au premier lancement** (issue #9) : **fait** (10/12). Question « Commandes » après le clavier, `GTX10_MANETTE` dans `config-gtx10.cmd` ; à 1 : `LARP_CONTROLS=pad` et `LARP_PROMPTS=auto` (boutons Xbox, ou PlayStation si une DualSense/DS4 est branchée, issue #8). Les réglages clavier (`LARP_CONTROLS_INI`, `LARP_MOUSE_CAMERA`, `LARP_KEYBOARD_DRIVING`) restent posés : essayé en jeu avec une manette Xbox (`pad` + boutons Xbox), boutons justes et manette sans défaut. Sans la ligne (anciennes configurations) : clavier comme avant. Manette PlayStation non essayée.

## Comparatif avec darner-nomesh-patch (8/12)

Leur patch (cgz12345/darner-nomesh-patch : émulation mesh dans larp, repli sans barycentriques) appliqué sur le même larp que le nôtre et compilé avec les mêmes options. Même sauvegarde (balcon de Jason, visée W tenue, 30 s), même lanceur (sortie 1920x1080, FSR 3.1, mêmes programmes écartés), échelle imposée aux deux, essais alternés. img/s :

| Essai | Nous | Eux |
|---|---|---|
| 0.4, sans arbres (lanceur actuel) | 21,2 / 21,3 / 20,6 | 20,5 / 19,9 / 20,5 |
| 0.4, rotation de caméra 20 s | 19,3 (p99 115 ms) | 17,5 (p99 260 ms) |
| 0.4, arbres remis | 18,7 puis 19,1 | 19,0 |
| 0.4, arbres, rotation | 15,4 (gel de 3,5 s la 1re fois) puis 17,2 (p99 86 ms) | 16,3 (p99 90 ms) |
| 0.5 | 18,4 (19,7 l'après-midi) | 19,3 |
| 1 (natif) | 13,3 | 13,0 |
| 0.4, ombres lointaines sautées (`LARP_SKIP_SHADOW_MESH=far`) | option absente | 21,3 (sans arbres), 20,4 (avec) |
| 0.4, sans leurs lots de draws | — | 9,1 |
| VRAM | 4,7–5,3 Go | 5,4–6,2 Go |
| Plantages | 1 sur 9 lancements (pilote, nvwgf2umx, écriture à 0x80010, au chargement) | 0 sur 11 |

- Performances à égalité (±5 %) : leurs lots de 32 draws compensent l'écriture des sommets en mémoire ; sans les lots, 9 img/s.
- Saccades : chez nous, un pipeline mesh jamais vu est converti par meshemu pendant le jeu (gel de 8 s au chargement et de 3,5 s en tournant, la 1re fois avec les arbres) ; rien de tel chez eux.
- Image : arbres identiques une fois remis ; traînées colorées du natif dans les deux. Téléphone : bug confirmé chez nous (écran gris de jour) ; chez eux la flèche haut ouvre l'appli de scan, non vérifié.
- Leur saut des ombres lointaines : +4 à 7 %, transposable chez nous.

### Hybride : ce qu'on a gardé d'eux (8/12, soir)

Leur patch fusionné au nôtre (dépôt local, branches « gtx10 », « darner », « hybride »), mesuré avec les mêmes 30 s de vue fixe + 20 s de rotation, à 0.4 :

| Variante | Vue fixe | Rotation | VRAM |
|---|---|---|---|
| Eux | 19,3 / 20,9 | 15,6 (pic 1,4 s) / 17,8 | 5,5–5,6 Go |
| Hybride, émulation dans larp (la leur) | 19,4 / 22,2 / 22,0 | 18,1 / 19,3 / 19,1 | 5,3 Go |
| Hybride, meshemu (la nôtre) | 23,3 | 20,6 | 4,9 Go |
| Pack v1.1 | 23,2 | 20,4 | 4,8 Go |
| Hybride, meshemu + ombres lointaines sautées | 24,1 (p99 74 ms) | 21,6 | 4,8 Go |

- **Émulation dans larp** : 5 % sous meshemu et 0,5 Go de VRAM en plus sur une GTX 1080, et une recompilation complète des pipelines. Gardée hors du pack (branche « hybride »). À chaque lancement de leur paquet, 61 programmes compute de `bin\shader-replace` sont refusés (« Paramètre incorrect ») : leurs `.dxil` diffèrent de ceux de notre build, avec lesquels rien n'est refusé.
- **Repli barycentriques** : déjà fait par meshemu-conv (voir Performance) : rien à prendre.
- **Validation** (notre larp + l'option + le nouveau d3d12.dll, cache de shaders du pack recopié : 0 pipeline à refaire, monde à 97 s comme le pack) :

  | Essai | Vue fixe | Rotation | VRAM |
  |---|---|---|---|
  | Pack v1.1 | 22,6 (p99 112 ms) | 20,9 | 4,9 Go |
  | Option coupée | 23,1 (p99 128 ms) | 20,9 | 5,1 Go |
  | `far` (2 essais) | 23,5 / 23,7 (p99 90 ms) | 21,4 / 21,4 | 4,8 Go |

  `far` : ~600 draws mesh d'ombre en moins par image (~930 en tournant), +2 à 5 % en vue fixe, +2 % en rotation, moins de pics. Le 5e lancement a planté au chargement dans le pilote (`nvwgf2umx.dll`, tas corrompu en créant un pipeline, 4 threads de création en même temps, aucune compilation tardive en cours) : même famille que le plantage du pack au chargement.
- **Ombres lointaines** : prises, en option (`GTX10_OMBRES=far` → `LARP_SKIP_SHADOW_MESH=far`), coupée par défaut. Atlas du soleil à 0.4 : 768x3072, 4 cascades de 768² l'une sous l'autre ; la 3e reçoit à elle seule ~70 % des draws mesh d'ombre. `far` garde les 2 premières. Corrigé au passage : leur règle lisait aussi les tranches d'un tableau d'ombres de lampes (256x256) comme des cascades et coupait l'ombre de la 3e lampe ; chez nous seules les cellules de l'atlas comptent. Rien dans la clé du cache de shaders : pas de recompilation.
- **Saccades** : nos gels venaient de meshemu, qui compilait sur le thread de rendu les pipelines dont la conversion (en arrière-plan) arrivait en cours de jeu : 60 à 875 ms chacun, souvent plusieurs dans la même image. Ils sont maintenant compilés par un thread à part (`BuildLater` dans `proxy.cpp`) ; le draw attend sa conversion comme avant. Premier essai : 169 compilations tardives, toutes hors du rendu. `meshemu\sync-build.txt` remet l'ancien comportement (pour comparer).
- Plantages de la soirée (RAM instable, BSOD le même jour) : 3 sur 12 lancements des variantes hybrides (pilote 0xc0000409, carte bloquée au chargement, tas corrompu dans larp à la création des pipelines), 0 sur 2 pour eux, 0 sur 2 pour le pack, 1 sur 5 pour notre build final (ci-dessus). Rien de concluant tant que la RAM n'est pas réglée ; à refaire ensuite (piste si ça reste : moins de compilations du pilote en parallèle, meshemu en ajoute une par pipeline mesh).

## Réglages « non testés » du jeu : campagne du 10/12 (natif)

`outils\campagne.ps1` : pour chaque essai, remet la même sauvegarde, écrit les clés dans `settings.ini` (ou `config-gtx10.cmd` pour `GTX10_*` / `LARP_*`), lance le jeu, passe le sélecteur de profil, pose 30 s puis relève 60 s de lignes « fps » du log, capture l'écran, ferme. Vue : personnage immobile au chargement (parking d'une supérette, de jour). Pack v1.2, larp 1.2.6-rc.1, sortie 1920x1080, `upscaler_mode = native`, sans génération d'images.

| Essai | img/s | draws | Valeur du jeu avant |
|---|---|---|---|
| référence (4 fois) | 13,3 / 13,8 / 14,0 / 14,1 | 4934 / 5016 / 4894 / 4958 | |
| `object_detail_distance = 0.5` | 14,4 | 4743 | 1 |
| `object_detail_distance = 0.25` | 14,1 | 4871 | 1 |
| `grass_lod = 0.25` | 14,0 | 4771 | 0.8 |
| `small_cull_threshold = 4` | 14,0 | 4835 | 1 |
| `tree_quality`, `reflection_quality`, `global_illumination_quality`, `water_quality`, `tessellation` = low | 14,1 | 4776 | low, low, medium, 4, low |
| `ssro_sample_count = 1`, `directional_screen_space_shadow_quality = 0`, `world_height_shadow_quality = 0` | 14,1 | 4869 | 2, 0, 0 |
| `shadow_grass_shadows = low`, `shadow_long_shadows = off`, `shadow_particle_shadows = off`, `imposter_quality = low` | 14,0 | 4720 | low, off, on, low |
| `vehicle_hd_count = 1` | 14,0 | 4795 | 0 |
| `GTX10_OMBRES=far` (3 fois) | 14,9 / 14,7 / 14,7 | 4208 / 4143 / 4157 | |

- Les références bougent de ±0,35 img/s d'un lancement à l'autre (les véhicules garés changent à chaque chargement). **Aucun de ces réglages du jeu ne sort du bruit**, et le nombre de draws ne bouge pas : le log confirme pourtant que chaque valeur est posée (« ours put in »). Plusieurs étaient déjà au plus bas dans le jeu. Piste fermée pour cette vue ; à refaire en roulant si on veut en être sûr (herbe, distance de détail).
- **`GTX10_OMBRES=far` : +6 à 7 % en natif** (14,8 contre 13,8 en moyenne), ~800 draws en moins, très régulier d'un essai à l'autre (2 des 3 essais refaits avec la caméra des références, vérifiée par la « signature » de la capture). Plus que les +2 à 5 % mesurés à 0.4 le 8/12. Candidat pour être activé par défaut.
- Temps de carte en natif (`LARP_CARD_TIMES=1`) : ~82 ms par image répartis sur ~1 500 sortes de travaux, le plus lourd à 2 ms : pas de programme unique à sauter. À 0.4 : ~53 ms, dont ~19 ms « between lists » (la carte attend les soumissions) : c'est là que des réglages côté processeur (`LARP_CORES=title` sur 14 cœurs et plus, `LARP_REFLEX_SLEEP=0`, `LARP_WAIT_SPIN_US=50`) pourraient compter. Mesurés ci-dessous.

Même vue à 0.5 (`upscaler_mode = performance`, rendu 960x544), processeur à 14 cœurs ou plus (le log confirme chaque réglage) :

| Essai | img/s | min | carte |
|---|---|---|---|
| référence (3 fois) | 20,3 / 20,3 / 20,4 | 18,8 / 18,7 / 19,5 | 90–91 % |
| `LARP_CORES=title` (« a console processor is a host core ») | 20,1 | 19,6 | 88 % |
| `LARP_REFLEX_SLEEP=0` | 20,3 | 19,2 | 90 % |
| `LARP_WAIT_SPIN_US=50` | 20,9 | 19,5 | 90 % |
| les trois | 20,4 | 20,0 | 89 % |

- Aucun gain d'img/s : les réglages de placement et d'attente des fils ne déplacent pas le plafond, même quand la carte n'est qu'à 90 %. Les trois ensemble donnent le meilleur minimum (20,0), sur un seul essai.
- Natif → 0.5 : 13,8 → 20,3 img/s (+47 %) sur cette carte : la résolution reste le premier levier, loin devant le reste.

### 3e campagne : couper des programmes de dessin (10/12, « balanced » 0.58)

But : gagner des img/s à une résolution correcte en coupant ce qui dessine des objets. `outils\campagne.ps1 -Coupes 30` avec `LARP_CARD_TIMES=300` : classe les programmes par temps de carte, puis coupe les 30 plus lourds un par un pendant que le jeu tourne (`skip=` d'`ambient-live.txt`), 3 lignes fps par coupe, une référence tous les 4 essais. Avec `LARP_CARD_TIMES`, la référence tombe à 16,2–16,7 img/s (contre ~19,7 sans) : ne comparer qu'à l'intérieur de l'essai.

- Temps de carte : 55–57 ms par image ; le programme pixel le plus lourd (`2af15279e972b948`) pèse 3,6 ms, le 2e 1,9 ms, tous les autres moins de 1,1 ms.
- `2af15279e972b948` = carrosserie des voitures : +5,7 % coupé (17,3 contre 16,4), mais il ne reste que roues et châssis.
- `19acd330dacc8f32` : +4,7 % en direct, rien de visible en direct. Les 28 autres : de -2,3 à +3,7 %, +0,6 % en moyenne (le bruit d'une mesure de 15 s est de ±2 %). Les 30 ensemble pèsent 25 ms au classement.
- **Le piège du direct, confirmé** : 8 coupes « sans effet visible » ensemble donnaient +11 % en direct, image inchangée. Posées dès le lancement (clé `skip=` d'une config) : **écran noir** (22,4 img/s) ; `7c649c422f6208e4` (vertex `7affbd5bbaa830f3`, 1 bande par image) est une passe plein écran indispensable. Sans elle, les 7 autres (`19acd330dacc8f32`, mesh `0a2ea81ca59d6510`, `18bbb989c875c8fb`, `a6a6702e5c2a8ba9`, `b68376181e9c8b2f`, `5bd95fdec765c0d6`, `da22b2adfd4f76d3`) : 21,4 img/s (+8 %), mais bras du personnage absents, sol du parking noir, voiture à moitié transparente. En direct, les tampons gardaient leur dernière image.
- Conclusion : pas de coupe gratuite. Le temps est réparti sur plus d'un millier de pipelines ; ce qui pèse assez pour compter se voit.

Ombres du soleil à 0.58, 60 s chacune, même vue (signature `10-2-13-6`, à ±1 près) :

| Essai | img/s (min) | draws | carte |
|---|---|---|---|
| sans l'option | 18,8 (18,2) | 4839 | 93 % |
| `GTX10_OMBRES=far` (2 fois) | 19,7 (18,2) / 19,9 (18,3) | 4178 / 4326 | 93 / 91 % |
| `GTX10_OMBRES=keep=1` | 19,6 (17,9) | 3954 | 91 % |
| `GTX10_OMBRES=all` | 19,1 (18,1) | 3832 | 92 % |

- `far` : +5 % à 0.58 (+6 à 7 % en natif). `keep=1` et `all` enlèvent encore 200 à 350 draws sans rien gagner : inutile d'aller plus loin que `far`.
- Un essai `far` de plus a chargé avec une autre vue (signature `12-7-14-4`) : 21,0 img/s, non comparable. Toujours vérifier la signature.

## Campagne de nuit (10–11/12, « balanced » 0.58)

89 lancements de 23 h 59 à 7 h 12, sans personne au clavier. Pour chaque essai : même sauvegarde (parking d'une supérette, de jour), clés de l'essai posées, jeu lancé, 30 s de pose puis 60 s de lignes « fps » du journal, capture, fermeture. Référence = le pack seul (sans `GTX10_OMBRES`), refaite tous les 4 à 5 essais ; chaque essai est comparé à la moyenne des deux références qui l'encadrent. Sortie 1920x1080, `upscaler_mode = balanced` sauf mention, filtrage des textures du profil NVIDIA en « haute performance » pendant toute la nuit.

**Le bruit** : les références d'une même série vont de 19,4 à 20,1 img/s à 0.58, mais de 22,9 à 25,4 à 0.4. Le nombre de draws change à chaque chargement (4 000 à 4 900, selon les voitures garées) et l'img/s le suit, la carte étant le plafond (90 à 100 % occupée). La colonne « à draws égaux » compare img/s × draws : elle sépare l'effet du réglage de celui de la scène, sauf pour un réglage qui enlève des draws par nature (ombres). Un seul essai par réglage, sauf mention : un écart de moins de 4 % n'est pas un résultat.

| Réglage | Gain | À draws égaux | Image (captures) | Remarque |
|---|---|---|---|---|
| `GTX10_OMBRES=far` | **+7,6 % / +5,7 %** (2 séries) | (enlève 500 à 600 draws) | rien de visible | confirme les +5 à 7 % du 10/12 |
| échelle 0.5 (`upscaler_mode = performance`) | **+9,2 % / +7,2 %** | +4,1 / +3,2 % | plus douce, sans défaut | |
| échelle 0.5 + `GTX10_NETTETE=0.2` + `texture_level_bias=0.5` | **+12,3 % / +11,4 %** | +10,1 / +14,6 % | plus douce, sans défaut | la netteté et les textures seules ne gagnent rien à 0.58 |
| `LARP_REFLEX=off` | +4,8 % (0.58) ; −0,6 % (0.4) | +8,3 / +6,3 % | — | |
| `LARP_ONE_QUEUE=1` | +4,9 % (0.58) ; +4,2 % (0.4) | −1,8 / +1,9 % | — | même signe deux fois |
| `LARP_HOST_FLOAT=1` (branche `shaders`) | +5,9 % ; chauffe +5,7 % | +5,3 % | rien de visible | cache à part ; l'exe de la branche a un p99 de 83 à 94 ms (55 à 60 ms ailleurs), même sans réglage |
| `LARP_SHADER_CFG=1`, `LARP_SHADER_RAW_LOADS=1` | +0,6 %, +0,9 % | +2,3, +3,7 % | — | dans le bruit |
| meshemu « lite » (`MESHEMU_CORNER_SET=lite`) | +1,5 % / +0,7 % | −0,5 / +3,3 % | identique (validé au rendu) | dans le bruit |
| les 9 passes de la PR #4576 (`GTX10_SAUTER_PLUS`) | +0,8 % / +4,6 % | 0,0 / +2,8 % | de jour rien ; une lampe d'intérieur éblouit la nuit (à vérifier) | séparées (RT lointain, irradiance, sondes) : −1 à −3,5 % |
| `LARP_KEEP_EMPTY_HEAPS=1`, `LARP_TILES_BARRIER=1`, `LARP_REFLEX=boost` | +1,8 %, +0,1 %, −1,5 % | | — | rien |
| menu : `bvh_quality = high`, lot « jeu » (véhicules, eau, volumétrie…), densité foule et circulation 50 %, `texture_level_bias=0.5`, netteté 0.2, ombres alpha / RT / eau / arbres au plus bas, 20 img/s imposés | −2,1 à +3,4 % | | — | rien ne sort du bruit |

Réglages du processeur, à 0.4 (série la plus bruitée, ±5 %) :

| Réglage | Gain | À draws égaux |
|---|---|---|
| `LARP_DESCRIPTOR_STRIPES=1` | +7,3 % | +6,2 % |
| `LARP_TEXTURE_AT_CACHE=1` | +8,3 % | +4,1 % |
| `LARP_AUDIO_ASYNC=0` | +9,0 % | +5,1 % |
| `LARP_SUBMIT_AHEAD=1` | +5,2 % | +1,0 % |
| `LARP_ONE_LOCK_BIND=1` | +3,6 % | −0,5 % |
| `LARP_COPY_MEMO=1`, `LARP_MIPS_TRIM_ONCE=1`, `LARP_SCRATCH_REUSE=1`, `LARP_OPT_FENCE_WAIT=0`, `GTX10_BYTE_VIEWS=0`, `LARP_REFLEX_SLEEP=0`, `LARP_DENORMALS=keep` | −2,0 à +2,8 % | |
| `LARP_D3D12_BACKGROUND_OFF=1` | −3,4 % | −4,6 % |
| `LARP_SPLIT_LATE=1` | −2,4 % (p99 67 ms) | −4,3 % |
| `LARP_DEFER_LISTS=1` / `auto` | −1,5 % / −5,6 % | −3,6 / −1,2 % |
| `LARP_OPT_FEED_UNLOCKED=1` (tas en 8 morceaux) | −7,0 % | −4,4 % |
| `LARP_PATCH_CLZERO=0` + `LARP_PATCH_WAITS=0` | −7,5 % (p99 76 ms) | −10,2 % |

- À 0.58, tous ces réglages ensemble (avec ombres, Reflex, une file, tas vides) : +10 à +13 % selon la référence, mais à draws égaux pas plus que les mêmes sans eux (+2 à +5 %) : **rien de mesurable quand la carte est le plafond**. Leur place est en ville, en roulant, où le processeur compte : à rejuger là. Les trois du haut sont à refaire avant d'en conclure quoi que ce soit ; `LARP_AUDIO_ASYNC=0` est à juger aussi à l'oreille.
- Ensembles : « tout » (y compris `SPLIT_LATE` et `SUBMIT_AHEAD`) +11,3 % ; « tout prudent » (sans eux) +5,7 % ; ombres + Reflex + une file + tas vides + échelle 0.5 douce : **+12,6 à +15,4 %** (22,4 img/s, contre 18,9 à 19,9 pour les références de la série).
- **Plantages : aucun** sur les 92 lancements (4 min chacun, à l'arrêt). Le seul de la soirée reste une partie de 7 min en « tout » (« device removed » après 12 envois d'avance) : `SPLIT_LATE` et `SUBMIT_AHEAD` restent suspects et hors des réglages conseillés.
- Captures prises à l'écran principal ; celles d'avant 1 h 52 montrent le bureau (la fenêtre du jeu n'a pas été déplacée), refaites dans la dernière série pour les réglages qui touchent l'image.

Réglages conseillés à l'issue de la nuit : `GTX10_OMBRES=far`, `LARP_REFLEX=off`, `LARP_ONE_QUEUE=1` (meshemu « lite » au choix, neutre) ; en option, l'échelle 0.5 avec netteté 0.2 et textures, pour qui accepte une image plus douce.

## Campagne du 11/12 (exe de la branche `essai-1112`, « balanced » 0.58)

25 lancements de 9 h 36 à 11 h 57, même méthode et même vue que la nuit. Exe de la branche [`essai-1112`](../../../tree/essai-1112) (ses interrupteurs coupés sauf mention). Référence = le pack seul ; « conseillés » = `GTX10_OMBRES=far` + `LARP_REFLEX=off` + `LARP_ONE_QUEUE=1` + `MESHEMU_CORNER_SET=lite` + `LARP_AUDIO_LOCK=1`.

- Références : 19,6 / 19,4 / 19,2 / 20,2 img/s. Conseillés : 22,1 / 21,0 / 21,5 / 21,9 (moyenne 21,6, **+10 %**). Écart d'un essai à l'autre : ± 0,5 img/s.

| Essai (avec les conseillés) | img/s | Image (captures) | Verdict |
|---|---|---|---|
| sortie 1280x720 au lieu de 1920x1080 | 24,2 (+12 %) | nettement plus floue | écarté à l'œil, même en rendu natif à 720p |
| ombres lointaines une image sur 3 (`LARP_SHADOW_FAR_EVERY=3`), les 4 cascades | 22,0 | correcte à l'arrêt | aussi rapide que `far` en gardant les ombres au loin, mais **elles clignotent dès que la caméra bouge** (voir la branche) |
| ombres lointaines une image sur 2 | 20,8 | — | moins bien |
| `LARP_HOST_FLOAT=1` + `LARP_SHADER_F16_RNE=1` + `LARP_SHADER_F16_RTZ=1` | 21,7 | **voitures noires et creuses** | écarté |
| meshemu « lite-ps » (`MESHEMU_CORNER_SET=lite-ps`) | 20,7 | — | rien |
| `meshemu\corner-max-groups.txt` = 64 | 21,2 | — | rien |
| `GTX10_OMBRES=keep=3` | 21,2 | — | rien |
| `global_illumination_quality = low` | 21,9 | — | rien |
| `LARP_TEXTURE_DETAIL=1` | 21,7 | — | rien |
| une des 4 passes compute les plus lourdes coupée (`skip=`) | 20,6 à 23,1 | la plus chère (`8bbcbda6008eaa37`, +7 %) laisse des rectangles noirs et des arbres manquants | rien de gratuit |

- **Plantages : aucun** sur les 25 lancements, avec les cinq correctifs de stabilité de la branche.
- **Temps de la carte** (`LARP_CARD_TIMES=300`, conseillés) : 53 à 59 ms de travail par image et seulement ~1,5 ms d'attente entre les listes : la carte ne chôme presque plus, elle est mal remplie (1 370 sortes de travaux, beaucoup de petits). Les plus lourds : 4 passes compute de 1,2 à 1,5 ms chacune, la carrosserie des voitures 1,6 ms, FSR 0,96 ms.

## larp 1.3.0 + patch GTX10 : portage (10/12)

Branche `larp-1.3.0` : base stable, le patch GTX10 seul (aucune correction du son, pas de ligne de mesure du décodeur XMA).

- `larp-1.3.0-origine` = `e8904e6` + sources de larp **v1.3.0** telles quelles (commit amont `f2d29fea`, 9/12). Mêmes deux écarts qu'aux imports précédents, dus à la copie sous Windows : `issue-triage.yml` ramené en fins de ligne LF, `check-d3d12ma-gnu.sh` sans le bit d'exécution.
- Fusion de `main` : **deux conflits**, réglés en gardant les deux côtés : `draw.rs` (compteurs du substitut ; `names_the_same`, `sized_for`, `vertices_fit` de larp), `host.rs` (`fill_line()` de larp puis `shadow_line()` du patch). `pipeline/make.rs` n'a pas changé entre 1.2.6-rc.1 et 1.3.0 : la mise en pause des fils de compilation s'applique telle quelle (la libération des shaders d'un fil qui s'arrête, #4434, n'arrive qu'en 1.3.1).
- Patch porté : 22 fichiers, +3 420 / -38 lignes, exactement le même relevé que sur `main`.
- Compilation `compiler-larp.ps1 -Cpu native` (DXC de 2025) : 7,2 min, sans erreur ; 243 shaders de remplacement refaits.
- Tests : `larp-formats` 53 réussis ; `larp-hle` 311 réussis (avec `--features larp-shader/host`) ; `larp-shader` 55 réussis hors tests sur la carte (`--skip gpu`). Les tests `gpu` de `larp-shader` plantent (accès mémoire) au premier programme mesh : probablement la carte sans mesh shaders, rien à voir avec le portage. Deux défauts du patch lui-même, déjà là sur `main`, laissés tels quels : sans `--features larp-shader/host`, `larp-gpu` ne compile pas hors de l'exe (`cannot find host in emit`, choix de la carte) ; ses tests ne compilent pas (`missing field ambient` dans un test de `make.rs`).
- Reste : l'essai en jeu (avec l'accord du joueur). Le format de clé du cache change en 1.3.0 : refaire le cache de pipelines (~26 min avec `Jouer-GTX10.cmd precompile`, mesuré sur 1.3.1-rc.3).

## larp 1.3.1 + patch GTX10 : portage (11-12/12)

Base du futur zip v1.1. Branche `larp-1.3.1` : l'ancienne (patch sur 1.3.1-rc.3 et essai du son) reste dans son historique, `72a394f` gardé comme parent, sans force-push. Son contenu n'est **pas** repris : la PR #4649 de larp (décodage XMA et réverbération en AVX2/FMA, `50bd5c7`) et la ligne de mesure du décodeur (`72a394f`), jamais essayées en jeu, ne sont pas dans cette version ; `git cherry-pick 50bd5c7 72a394f` pour les reprendre (conflit attendu dans `audio.rs`).

- `larp-1.3.1-origine` = `6c2df83` : sources de larp **v1.3.1** telles quelles (commit amont `01a5913403c7`, `release/v1.3.1`, 11/12). Deux parents, `0d2d79d` (1.3.1-rc.3 d'origine) et `3365aa9` (1.3.0 d'origine), pour que les fusions suivantes voient ce qui vient de l'amont. Mêmes deux écarts qu'aux imports précédents : `issue-triage.yml` en LF, `check-d3d12ma-gnu.sh` sans bit d'exécution.
- Fusion de `essai-f10-ombres` (`20940a9` : patch GTX10, meshemu, reprises VODKA et autres forks, passes de shaders, gel 7e version, ligne F10) : **29 fichiers en conflit**, les deux côtés gardés presque partout (`draw.rs` : `recycled_clean` de la 1.3.1 et `corner` du patch ; `settings.rs` des deux crates : cibles F10 de la 1.3.1 et du pack ; `planes.rs` : 5 constantes, `bar_u_scale` puis l'épaule d'exposition ; `RUNTIME_ONLY` à 31 noms ; tests des deux côtés dans `cardmem.rs`, `console_insn.rs`, `bitcode.rs`, `by_hash/code.rs`). `lower.rs` n'a pas eu de conflit. Les 11 fichiers `larp/locales/*.json` : clés de la 1.3.1 puis `far_shadows` du pack.
- Puis fusion de `main` (lanceur, README, meshemu lite) : un conflit, `Jouer-GTX10.cmd`, les deux côtés gardés.

### Ce que la 1.3.1 rend inutile (retiré de notre côté)
- **Attente des fences** (reprise de VODKA) : la 1.3.1 a la sienne (#4477, active par défaut, `LARP_OPT_FENCE_WAIT=0` la coupe). Notre détour est retiré ; disparaissent `LARP_FENCE_WAIT_MS` et la clé en direct `fencewait`.
- **`LARP_SHADER_CFG`** : la simplification du flot de contrôle (#3758) est dans la 1.3.1, active par défaut. `opt.rs` est celui de la 1.3.1, plus la passe des losanges de VODKA (`LARP_SHADER_DIAMONDS`, toujours coupée par défaut).
- **#4219** (`State::clear` sauté sur une liste recyclée intacte) : on l'avait écarté car il heurtait #3863 ; dans la 1.3.1, `with_state_raw` passe maintenant d'abord par `thin::for_external` (#3863). Combinaison neuve avec `LARP_DEFER_LISTS=1` (coupé par défaut, allumé dans la config de l'essai) : premier suspect en cas de plantage.
- **#4434** (shaders rendus par un fil de compilation) : appliqué aussi aux fils que le patch met en pause (`Queue::done` quand ils se garent).
- Restent à nous, absents de la 1.3.1 : #5478, #5497, #1485, #5559, #3130, #5522, #5538, #5573, #5556, #5507, #3035, #2606.

### Vérifié
- Corrections NVIDIA **#433/#2811** (`USER_ZERO`, actif sur 0x10de dans les étages graphiques, donc Pascal) et **#432** (ombres en escalier) : présentes et actives sur GTX 10. Les paires de lanes à 32 suivent `set_host_max_wave`, 32 sur Pascal.
- **`LARP_RESIDENCY_ALIAS_POOL`** : actif par défaut, n'agit que sous 10 Gio de budget (GTX 1070, 1080) ; sans effet sur une 1080 Ti (11 Go).
- **Lanceur** : la 1.3.1 remplace `launch.ps1` et lit `Larp\user.ps1`, mais ce sont les scripts de la version qui les lisent, pas `larp.exe`. `Jouer-GTX10.cmd` lance `bin\larp.exe run … --console series-s --execute` avec ses variables : options et `LARP_PRELOAD` (precompile) toujours là en 1.3.1. Deux retouches : `LARP_SHADOW_FAR_EVERY` posé directement dans `config-gtx10.cmd` n'est plus effacé (le lanceur de `essai-1112` le remettait à vide) et le gel suit ce réglage ; `GTX10_FEUILLES=1` (installé à la main dans le dossier d'essai le 11/12) entre dans le dépôt.
- **Shaders de remplacement** : `larp/shaders/replace` est le même en 1.3.0, 1.3.1 et chez nous (86 `.hlsl`). Aucun en 16 bits (`float16_t`/`min16float` absents ; `build.rs` compile en `-HV 2021` sans `-enable-16bit-types`) : rien à retirer pour Pascal. Les 157 fichiers produits sont identiques octet pour octet à ceux du dossier d'essai.
- **Gel des ombres lointaines** : il lit les constantes des cascades dans `State::list_entry` (`descriptor::view` → `shadowfreeze::seen`) et les réécrit par `watch::our_write` + `host::write_mapped` (qui rend maintenant un booléen, ignoré : même effet). La 1.3.1 ne touche ni `list_entry` ni les tables. Les blocs reconnus (480/656 octets, mot 30 = 0,5) sont écrits par le processeur du jeu, pas par les shaders traduits : la nouvelle traduction (CFG, #3883) ne les change pas. Risque faible ; à confirmer en jeu.

### Compilation et tests
- `compiler-larp.ps1` (x86-64-v2, DXC de `C:\Dev\outils\dxc`) : 8,4 min, sans erreur. `larp.exe` MD5 `3f2fb07572a9ad333cb566405d662bed` (17,4 Mo).
- Tests réussis : `larp-core` 46, `larp-game` 75, `larp-gpu` 625 (dont gel, ombres lointaines, atlas), `larp-hle` 437 (dont menu F10 `far_shadows`), `larp-shader` 108 + intégration (`--skip gpu`), `larp-loader` 34, `larp-formats`. Les tests de `larp-shader` plantent avec le `dxil.dll` du Windows SDK : poser `LARP_DXIL=C:\Dev\outils\dxc\bin\x64\dxil.dll`. `larp-hle` se teste avec les quatre crates ensemble (`--features larp-shader/host`).
- Le cache est retraduit en entier au premier lancement : `Jouer-GTX10.cmd precompile`, 26 min au moins.

### Reporter le gel 8 (branche `essai-gel8`)
Fait le 11/12 au soir : `72f514d` repris par cherry-pick sur `larp-1.3.1`, sans conflit (détails sous « 8e version : la ville »). Tests : `larp-gpu` 634 (625 + les 9 du gel 8), `larp-hle` 437, `larp-game` 75, `larp-core` 46. Exe d'essai (`C:\Dev\essai-131-gel8`) : MD5 `38b902a452b65a902261c0c8a0697770`. Même cache de shaders traduits que l'exe 1.3.1 (`3f2fb075`) : la clé ne dépend que des sources de `larp-shader` et de `shader_cache.rs`, que le gel ne touche pas ; les blobs de pipelines aussi (même description des pipelines). Seul le « warm manifest » (`warm-manifest-v1.bin`, raccourci du démarrage, lié au hash de l'exe) est réécrit au premier lancement : pas de précompilation à refaire. Procédure gardée pour une version suivante : quand ses commits sur `shadowfreeze.rs` sont validés : `git cherry-pick <commits>` sur `larp-1.3.1` (ou `git merge essai-gel8` si la branche ne porte que ça au-dessus de `20940a9`). `shadowfreeze.rs` est identique entre `20940a9` et `larp-1.3.1` : pas de conflit attendu, sauf s'il touche `draw.rs` (`list_entry`, `State::clear`, où la 1.3.1 a ajouté `recycled_clean`) ou `watch.rs`/`host.rs` (`write_mapped` rend un booléen). Puis recompiler et `cargo test -p larp-gpu shadowfreeze`.

### Paquet v1.1 (12/12)
`larp-1.3.1` (`19efbba`) avancée dans `main` (rien sur `main` qui n'y était déjà). Noms : la release déjà publiée (tag `v1.3.0-1080ti.1`) devient « v1.0 », celle-ci « v1.1 » (tag `v1.1`, zip `GTX10-pack-v1.1.zip`). Les tags `v1.0` à `v1.2` d'un clone qui suit aussi le pack d'origine sont **les siens** (`upstream`), pas ceux de ce fork.

- **Tout d'office** (décision du joueur) : le lanceur reprend la configuration qui tourne sur la 1080 Ti. Chaque réglage n'est posé que s'il ne l'est pas déjà, avec en commentaire la ligne qui le coupe :
  - ombres lointaines « optimisées » : `GTX10_OMBRES=optimisees` par défaut → `LARP_SHADOW_FAR_EVERY=3` + `LARP_SHADOW_FAR_FREEZE=1`, sans `LARP_SKIP_SHADOW_MESH` (le menu F10 y lit « défaut (optimisées) ») ; `GTX10_OMBRES=far` = allégées, `off` = complètes ; le choix du F10 passe avant ;
  - `LARP_REFLEX=off`, `LARP_ONE_QUEUE=1`, `MESHEMU_CORNER_SET=lite` (`off` pour revenir), `LARP_AUDIO_LOCK=1` ;
  - reprises : `LARP_DEFER_LISTS=1` (premier suspect en cas de plantage), `KEEP_EMPTY_HEAPS`, `TILES_BARRIER`, `DESCRIPTOR_STRIPES`, `TEXTURE_AT_CACHE`, `OPT_FEED_UNLOCKED`, `COPY_MEMO`, `ONE_LOCK_BIND`, `SCRATCH_REUSE`, `MIPS_TRIM_ONCE` à 1, `LARP_WAIT_SPIN_US=50`. Rappel : à 0.4, sur une seule série bruitée, `OPT_FEED_UNLOCKED` et `DEFER_LISTS` mesuraient moins que la référence (campagne de nuit) ; gardés parce que la configuration complète tourne.
- **meshemu lite** : `bin\meshemu-corner-maj.ps1` fait aussi, après les « corner », le jeu `cache\lite` (`meshemu-conv lite --set lite`, réglages par défaut) pour les paires vues qui ne l'ont pas. Sans lui, `MESHEMU_CORNER_SET=lite` n'aurait rien changé chez un nouveau joueur (le proxy garde le shader d'origine d'une paire absente du jeu). Incrémental : une paire faite ou refusée (`.cv11.no`) n'est pas refaite.
- La configuration écrite au premier lancement pose `GTX10_OMBRES=optimisees` et un exemple de ligne pour couper un réglage.
- **Fabrication** : `compiler-larp.ps1` (DXC de `C:\Dev\outils\dxc`), 12 min ; `larp.exe` SHA-256 `875d2f5a…`, MD5 `34c1cda6a93cbbde105123104f5e1ca5`. Même code que l'exe d'essai `essai-131-b` (`18dacca` ; `19efbba` n'ajoute que des notes) : le MD5 diffère (`c97b785a` là-bas) parce que l'exe garde le dossier de ses sources (`CARGO_MANIFEST_DIR`), autre arbre de travail. `shader-replace` identique fichier pour fichier. Tests : `larp-core` 46, `larp-formats` 62, `larp-game` 74 + 1, `larp-gpu` 632 (+ 3 écartés par le filtre `--skip gpu`), `larp-hle` 437, `larp-loader` 34, `larp-shader` 108 + intégration, `LARP_DXIL` posé.
- **meshemu** : sources inchangées depuis la v1.0. Avec le Windows SDK installé, `proxy.cpp` ne compile pas (`D3D12_RASTERIZER_DESC1`…) : `compiler-meshemu.ps1 -EntetesD3D <copie de DirectX-Headers>`. Défaut trouvé au passage : après un échec de `cl`, le script reprenait l'ancien `d3d12.dll` du dossier de travail sans erreur ; il l'efface maintenant avant de compiler. `d3d12.dll` `dabf3ebf…`, `meshemu-conv.exe` `e18c897d…`. Essai de `meshemu-conv lite` sur 20 shaders mesh d'un vrai dossier : 21 paires faites, 12 reprises d'une autre, 0 refusée, 7 s sur 2 fils.
- **Zip** : `GTX10-pack-v1.1.zip`, 72,5 Mo, SHA-256 `2c0c22cffd113ac064186fa5d8801f57f3f547049120bec4f0a19d1e26d46ce3`, scan des binaires propre ; FSR 3.1 et `dxcompiler.dll` repris de la v1.0 (mêmes SHA-256), rien de HelixSR. larp 1.3.1 FULL Windows NVIDIA : `larp-v1.3.1-windows-FULL.zip`, SHA-256 `646510d4…7a8`.
- README, GUIDE (FR, EN) et notices du zip : installation sur larp 1.3.1, mise à jour depuis la v1.0 (garder `data\`, `cache\`, `config-gtx10.cmd`, `ambient-live.txt`), retraduction complète au premier lancement, cache de shaders du pilote NVIDIA à monter si chaque démarrage reste lent, coût des ombres en ville.

### Premières parties sur 1.3.1 (11-12/12) : démarrage, processeur, draws perdus

Deux parties sur l'exe 1.3.1 + gel 8 (`d0eef2c`), même route jusqu'à la ville, face à trois journaux de l'exe d'avant (larp 1.3.0 : gel 6 `34cc7a4` en ville, puis l'exe F10, `2071187` + la ligne F10). Les variables du lanceur sont les mêmes, une à une ; les réglages du jeu aussi (seuls diffèrent le rendu au départ, « quality » puis « balanced », et le choix des ombres lointaines, changé souvent en cours de partie dans les deux journaux de la 1.3.1). Analyse des journaux seulement, jeu non lancé.

**Démarrage 6 fois plus long : le cache du pilote NVIDIA, pas la 1.3.1 (très probable, pas prouvé).**
- Mêmes comptes de part et d'autre : 89 529 pipelines, dont ~7 210 créés depuis leur blob et 82 000 passés (manifest). Ce qui change : `workers_making_s`, 278 s avant, 1 397 puis 1 799 s en 1.3.1. Soit ~38 ms par pipeline créé depuis son blob avant, ~250 ms maintenant, autant qu'une compilation complète (la precompile 1.3.1 : 14 066 s pour 47 234 pipelines, ~300 ms chacun). La 2e partie n'est pas plus rapide que la 1re.
- Les blobs que garde larp (`GetCachedBlob`) font 1,5 à 5 Ko : sur ce pilote, ce sont des renvois vers le cache de shaders du pilote (`%LOCALAPPDATA%\NVIDIA\DXCache`), pas le code compilé. Sans l'entrée du pilote, « créer depuis le blob » recompile tout.
- Le fichier du cache du pilote pour larp fait exactement 8 Gio et n'a plus été écrit depuis la fin de la precompile 1.3.1 ; les deux parties suivantes ne l'ont pas touché. Depuis l'installation du pilote (9/12), six retraductions complètes (passes de shaders, campagnes, 1.3.0, 1.3.1) y ont mis ~330 000 pipelines (~350 000 blobs sur disque). Lecture : le cache est plein, les entrées des pipelines 1.3.1 n'y sont plus ou n'y sont pas entrées, et rien de neuf n'y entre.
- Déjà visible pendant les campagnes du 11/12 : la première partie après chaque precompile démarrait 2 à 3 fois plus lentement (660 s au lieu de 230 à 310 s), puis tout revenait. Cette fois, rien ne revient.
- Rien dans la 1.3.1 ne change ce chemin sur une carte NVIDIA : les retouches des signatures racine ne valent que sur AMD ; le nouvel ordre de la file (`pop_graphics`, #4434) change l'ordre, pas ce qui est fait.
- **Geste pour le joueur** (jeu fermé) : panneau NVIDIA, « Taille du cache du shader » à 100 Go (ou illimitée) ; supprimer `b122a99d99a368bd.nvph` et `0002a99d99a368bd.nvph` dans `DXCache` ; `Jouer-GTX10.cmd precompile` (une heure environ), puis deux parties. Preuve attendue : `workers_making_s` vers 300 et moins d'une minute de mise en route à la 2e. Autre façon de le vérifier, sans geste : l'ancien exe (`larp.exe.f10`) devrait lui aussi démarrer lentement aujourd'hui.

**Ce que mesurent les chiffres de la ligne `fps`** (`host.rs`, `Meter`) :
- « ms preparing » : le temps que le fil d'envoi passe à bâtir et envoyer chaque soumission (moins les attentes de copies), par image. C'est du processeur, mais d'un seul fil : les fils de traduction des listes (`LARP_DEFER_LISTS`) et ceux du jeu n'y sont pas, sauf quand l'envoi attend qu'une liste soit traduite.
- « ms on the GPU » : le temps que ce même fil **attend la carte** (soumissions attendues jusqu'au bout, attentes du relais), pas le travail de la carte. Il baisse quand la carte a fini avant que le fil ne l'attende. Sur une vue fixe des campagnes, il valait 0,0 avec la carte à 91 % : ce n'est pas une mesure de la charge de la carte.
- « the card about N% busy » : l'horloge de la carte, compteur à part. C'est elle qui dit si la carte est le plafond : 97 à 99 % avec l'ancien exe, ~90 % en 1.3.1, pour des images de 55 à 60 ms des deux côtés.
- Donc : la carte reste presque saturée ; en 1.3.1 elle attend ~10 % du temps, et le fil d'envoi, plus long à préparer (+5 à 6 ms par image), l'attend moins. La baisse de « on the GPU » vient de là (et peut-être de shaders plus courts, #3758 : non séparable avec ces journaux). Le jeu n'est pas prouvé limité par le processeur ; la hausse de « preparing » est ce qui peut laisser ces 10 %.

**Processeur : +5 à 10 % par draw, cause non trouvée.**
- Sur les seuls passages « ombres complètes » (rien de sauté, donc comparables draw pour draw) : 2,8 à 2,9 µs de préparation par draw avant, 3,0 à 3,2 µs en 1.3.1.
- Il y a aussi plus de draws (6 500 à 7 400 contre 5 600 à 5 900, et 400 à 600 dessins de cascades lointaines laissés par image contre 100 à 190 avec le gel 6), mais les passages ne sont ni au même endroit ni à la même heure du jeu : rien ne prouve que la 1.3.1 en fasse plus.
- Écartés à la lecture : le gel 8 (sa règle de prudence n'a presque jamais redessiné : « frames … drawn whole » à 0,00 en ville comme ailleurs), le journal de session (une ligne par minute, quelques opérations par seconde), les nouveaux crochets du jeu (champ de vision et effets d'écran : rien quand leurs lignes sont au défaut), les réglages repris de VODKA (tous lus pareil dans les deux exes, aucun en doublon avec la 1.3.1), le correctif de résidence (sans effet au-dessus de 10 Gio).
- Restent deux pistes, à mesurer en A/B (configs dans `C:\Dev\essai-131-b\`, un seul changement chacune) : `LARP_DEFER_LISTS=0` (la combinaison #3863 + #4219 est neuve en 1.3.1 ; avec les listes différées, chaque appel « hors flux » attend que le fil de traduction ait rattrapé la liste) ; `LARP_OPT_FENCE_WAIT=0` (l'attente des fences de la 1.3.1, #4477, remplace celle de VODKA : elle se réveille chaque milliseconde tant que la fence n'est pas atteinte, ~17 fois par image, 123 317 fois en 7 min, quand celle de VODKA dormait jusqu'au signal). À regarder : « ms preparing », le % de la carte et les img/s, même route, rendu « balanced », ombres « optimisées », sans toucher au menu pendant la mesure.

**Draws perdus : un compteur qui mélange tout.**
- « dropped … without a host pipeline » compte **chaque** draw non joué, quelle qu'en soit la raison : programmes sautés (`LARP_SKIP_PIPELINES`), laissés de côté (`LARP_LEAVE_OUT` : 34 programmes de feuillages, feux, brume de chaleur ; la liste Pascal), refusés, en cours de création, liaison refusée, tampons de sommets refusés.
- « being made » est à 0 dans les 226 lignes en jeu des deux journaux 1.3.1 : ce ne sont pas des pipelines en cours de création. Le plus probable : les feuillages laissés de côté, dont le nombre suit ce qu'il y a à l'écran (2 à 6,5 par image sur la vue fixe des campagnes, d'un lancement à l'autre). Hypothèse : le journal ne disait pas la raison.
- Ajouté (`draw.rs`, `DropWhy`) : une ligne `draws not run, a frame, by reason: …` après chaque ligne `fps` où il y en a, par raison (sautés, laissés de côté ou refusés, pipeline mesh en cours, autre en cours, constructeur de structures, autre sorte, liaison refusée, tampons refusés). Draws des exécutions indirectes compris. Test : `draw::dropped_why_tests`.

**Exe d'essai** (`C:\Dev\essai-131-b\larp.exe`, MD5 `c97b785a997c3fd420d5902e8513bcc2`, avec le `shader-replace` d'`essai-131-gel8`) : le gel 8, la ligne des draws perdus par raison et la ligne F10 renommée. Même cache de shaders traduits et mêmes blobs que l'exe installé : ni `larp-shader` ni `shader_cache.rs` ni la description des pipelines ne changent ; seul le « warm manifest » est réécrit au premier lancement. Tests : `larp-core` 46, `larp-game` 75, `larp-gpu` 635 (+1), `larp-hle` 437, `larp-shader` 108 + intégration (`--skip gpu`, `LARP_DXIL` posé). Rien d'installé, jeu non lancé ; marche à suivre dans `C:\Dev\essai-131-b\ESSAIS.txt` (le geste du cache NVIDIA d'abord, puis A et B).

## v1.2 (nuit du 12/12) : gardes contre la perte de la carte, fils du processeur

Branche `v1.2` (depuis `v1.1`, même larp 1.3.1). Exe candidat : MD5 `89ab96cafb6458cdd5bb536f8ed376b2`, `d3d12.dll` et `shader-replace` inchangés (aucune source de meshemu ni de shader touchée).

**Le plantage visé.** Chez le joueur, sur 1.3.1 : le jeu se ferme sur « host GPU device removed » (0x887A0006 / 0x887A0005), journal de Windows nvlddmkm 13 (Xid 13, « TEX LAYOUT ») puis 153 et 4101. Une session avec DRED disait « aucune liste en vol, hors de nos listes de commandes ». 4 plantages sur 12 sont venus 7 à 20 s après un changement d'upscaler. Non reproduit sans le joueur : 2 parties de 20 min (exe v1.1) à l'endroit d'un plantage, personnage qui court et tourne, 0 plantage.

**Repris** (tous deux sous GPL-3.0, comme larp) :
- **Copies « alias » revérifiées** : PR larp [#1998](https://github.com/larpcity/larp/pull/1998) (egemego, fusionnée en amont après la 1.3.1), appliquée telle quelle (`texture.rs`). Les dispositions des copies alias étaient gardées par l'adresse de la vue et resservaient quand la texture derrière avait changé ; elles sont maintenant refaites. Coupure : `LARP_ALIAS_RECHECK=0` (ajout de ce fork ; le journal dit au niveau info chaque copie refaite ou gardée).
- **Envois FSR vérifiés** : `valid_dispatch` de [pascalvodka](https://github.com/CheatoOfficial/pascalvodka) (commit `146826e0`), porté à la main (`fsr.rs` a ici un champ `library` qui empêchait le patch de s'appliquer). Le runtime FSR ne vérifie pas les tailles : un envoi plus grand que les tailles données à la création du contexte (après un changement d'échelle ou d'upscaler) est écarté et compté (`SKIPPED`, avertissement à 1, 2, 3, 4 puis aux puissances de deux). Coupure : `LARP_FSR_CHECK=0`. Test : `invalid_upscale_dispatch_never_reaches_runtime`.
- **Attente du tas de descripteurs** : la vague 7 de VODKA 0.6.0 (`f66e98a0`, skuza-oss, d'après recompdev) fait dormir `writers_done` après 320 tours. Ici en option, coupée : `LARP_FEED_WAIT_SLEEP=1`.
- **Fils** : `LARP_LIST_THREADS` (traduction des listes, 8 au plus sinon) et `LARP_WIDE_THREADS` (ombres, 2 à 16 ; 2 à 6 sinon). Le lanceur les pose à 16 et 12 avec `GTX10_COEURS=1`, coupé par défaut. Les fils d'enregistrement du jeu restent bornés à 8 par le jeu lui-même.
- Tous ces réglages sont dans `RUNTIME_ONLY` (`manifest.rs`) : les changer ne rend pas le cache des pipelines périmé.
- Lu et non repris : le reste de VODKA 0.6.0 et de pascalvodka (étude : vague 8.1 déjà faite ici sans condition, réglages des cœurs hybrides, MMCSS non utilisé ; les tickets ouverts de pascalvodka relèvent de son paquet, pas du code).

**Tests** : `cargo test -p larp-gpu --lib -- texture:: manifest:: heapfeed:: thin:: shadow:: fsr::` : 59 réussis.

**Processeur, sur le parking** (sauvegarde de campagne, sortie 1920x1080, `balanced`, 30 s de pose puis 60 s de mesure ; « larp » = part du processeur prise par larp, « total » = toute la machine) :

| Essai | larp | total | img/s |
|---|---|---|---|
| v1.1, référence 1 | 36,3 % | 39,5 % | 22,8 |
| v1.1, `LARP_WAIT_SPIN_US=0` | 31,2 % | 34,4 % | 21,1 |
| v1.1, `LARP_DEFER_LISTS=0` | 35,3 % | 38,5 % | 21,4 |
| v1.1, référence 2 | 34,8 % | 38,3 % | 21,2 |
| v1.1, sans les reprises de VODKA | 34,6 % | 37,8 % | 21,1 |
| v1.2, référence 1 | 36,9 % | 40,2 % | 21,5 |
| v1.2, `LARP_FEED_WAIT_SLEEP=1` | 36,8 % | 43,5 % | 22,1 |
| v1.2, `GTX10_COEURS=1` (16 et 12 fils) | 37,1 % | 43,7 % | 21,3 |
| v1.2, référence 2 | 39,2 % | 66 % (autre chose tournait) | 22,5 |

- Pas de « mangeur » de processeur ici : les fils sans nom (le jeu) prennent environ 7 cœurs, les 8 fils `larp-list` environ 3,7. L'attente courte en boucle coûte environ 4 points de processeur pour un écart d'img/s dans le bruit ; gardée. `LARP_DEFER_LISTS=0` déplace le travail vers les fils du jeu sans le réduire.
- La v1.2 ne coûte rien par rapport à la v1.1. Avec `GTX10_COEURS=1`, les fils de listes prennent plus (428 % au lieu de 367 %) sans img/s en plus : la carte reste le plafond.
- Les deux gardes n'ont rien fait sur ce parking (0 copie refaite, 0 envoi écarté) : elles ne coûtent rien quand le cas ne se présente pas.
- Sur ce parking, le processeur reste vers 40 %. Les 90 % vus par le joueur dépendent de la scène (ville, circulation) : non reproduits ici.

## larp 1.3.0 et 1.3.1-rc.3 : ce que le pack y gagnerait (lu le 10/12, rien de mesuré)

Le pack est bâti sur larp 1.2.6-rc.1 (commit amont `6e1c82a2`). Depuis : 87 commits jusqu'à `v1.3.1-rc.3` (9/12, encore en test). Ce qui touche un joueur du pack :

- **Processeur** : `perf(gpu)` #3986 (tables de descripteurs balayées hors du verrou d'envoi), #2338 et #2226 (moins d'allocations par image). À mesurer là où la carte attend le processeur (0.5 et moins : ~19 ms par image « between lists » chez nous).
- **Cartes de moins de 10 Go** (GTX 1070, 1080) : correctif de l'effondrement des img/s après 15 à 90 min (#3789, #3949, #4340 ; `LARP_RESIDENCY_ALIAS_POOL`, actif par défaut en 1.3.1-rc.2).
- **Image** : objets noirs qui clignotent (#433, données périmées dans les pipelines mesh sur NVIDIA) ; ombres du soleil en escalier (#432, #2586).
- **Chargement** : archives lues ~4 fois plus vite (#3951) ; un même shader n'est plus compilé deux fois (#4434).
- **Son** : `feat(audio)` contournement de la réverbération côté processeur (#2023). Le crépitement après une heure (#4068) n'est pas corrigé.
- **Cache de shaders** : le format de clé change en 1.3.0 : tout est retraduit une fois (puis seulement ce qui change d'une version à l'autre).
- **Pas encore dans une version** : la passe de simplification des shaders traduits (#3758, sur `main`, ~5 300 programmes changés, attend une version à reconstruction complète) : la seule piste amont qui joue sur le temps de la carte.

Coût du passage : le patch GTX10 fait 22 fichiers (+3 420 lignes) ; larp a modifié 13 d'entre eux depuis, dont `host.rs` (463 lignes), `draw.rs` (133), `pipeline/make.rs` (142), `emit/lower.rs` (612), `emit/rayquery.rs` (666). Un report à la main, puis une recompilation complète des pipelines.

## Reprises de VODKA (10/12)

Branche `vodka` (partie de `larp-1.3.0`). [VODKA](https://github.com/skuza-oss/vodka) (GPL-3.0-or-later, comme larp et le pack) est un autre fork de larp, bâti sur la base « CNF » plus des reprises de larp, OceanDrive, GIMZZY…, **essayé sur RTX seulement**. Lu jusqu'à sa 0.5.1 (`f57e5a4`). Son code a beaucoup divergé du nôtre (`host.rs` : 11 000 lignes de différence, `draw.rs` 4 300, `audio.rs` réécrit) : rien ne se fusionne, chaque reprise de VODKA est portée à la main. Deux pull requests de larp que VODKA reprend à sa façon (#3858, #3863) s'appliquent, elles, telles quelles sur larp 1.3.0 : elles sont prises à la source. Aucune reprise ne touche `larp-shader` : **pas de recompilation du cache de pipelines**. Rien n'est mesuré en jeu : les gains ci-dessous sont ceux annoncés, sur d'autres machines, à vérifier ici.

### Processeur

| Commit | Reprise | Origine | Pour la couper | Annoncé |
|---|---|---|---|---|
| `Attente des fences…` | La fonction du jeu qui attend une fence en tournant en boucle dort dans `WaitOnAddress`, réveillée par le signal de la fence ; délai de sécurité 25 ms (`LARP_FENCE_WAIT_MS`). | larpcity/larp#4477 via VODKA 0.5.0 (`apps/larp/src/hooks.rs`), délai de 0.5.1 (#5602) | `fencewait=0` en direct, `LARP_OPT_FENCE_WAIT=0` au lancement | fait partie du « +27 % en ville » de la 0.5.0 (pas chiffré à part) |
| `Densité de la foule…` | F10 > Image : « Crowd density » et « Traffic density », 0 à 150 % de ce que le jeu met dans les rues, en cours de partie. | VODKA 0.5.0 (`population.rs`, larpcity #2563 d'après sa note) | laisser à 100 % (défaut) ; `crowd_density`, `traffic_density` dans `settings.ini` ou `LARP_CROWD_DENSITY`, `LARP_TRAFFIC_DENSITY` | « pour soulager le processeur en ville » (pas chiffré) |
| `Vues d'une liste réutilisées…` | Une liste qui nomme de nouveau le même enregistrement de vue réutilise l'emplacement fait la première fois. Écart : la mémoire est encore rendue lisible à chaque fois (VODKA saute aussi cette étape). | VODKA 0.5.0 (`draw.rs`, `byte_views`, vidé dans `tables_done` depuis leur vague 8) | `byteviews=0` en direct, `GTX10_BYTE_VIEWS=0` | « ~2 500 vues par image évitées » |
| `Listes de commandes traduites par des fils de larp…` | **Coupé par défaut.** Les appels des listes du jeu ne font que noter leurs arguments ; des fils `larp-list-N` les traduisent ; `auto` essaie les deux façons en cours de partie et garde la meilleure. Les réglages du patch au moment du dessin (meshemu « corner », ombres, ambient, `skip=`) passent par les mêmes fonctions ; le test de couverture des méthodes de liste passe avec le patch. | larpcity/larp PR #3863 (JonasGMorsch, ouverte), appliquée telle quelle ; VODKA en a sa propre version, liée à sa base | absent ou `LARP_DEFER_LISTS=0` (défaut) ; `1` ou `auto` pour l'essayer, au lancement | 15,5 → 36,6 img/s sur un Xeon à cœurs lents, +12 à +18 % sur plusieurs Ryzen, +15 % sur 3900X + 3080 ; **plus lent** sur 5900X + 4090, rien sur 5700G + 3060 ; p99 parfois moins bon |

### Son

Traité au même rang que le processeur. La classe MMCSS « Pro Audio » (#2022) et deux fils XMA (#2458), déjà essayés ici et jugés pires à l'oreille, ne sont pas repris.

| Commit | Reprise | Origine | Pour la couper | Annoncé |
|---|---|---|---|---|
| `Nombres dénormaux…` (et `…aussi sur les fils larp-apu et larp-dsp`) | Les fils du jeu, le décodeur XMA et les fils son de larp ramènent les flottants dénormaux à zéro (MXCSR FTZ+DAZ), « comme sur la console » ; une queue de réverbération qui s'éteint ne prend plus la voie lente du processeur. | VODKA 0.4.7–0.5.0 (`placement.rs`), de la suite son de GIMZZY | `LARP_DENORMALS=keep` (au lancement seulement) | contre les grésillements (pas chiffré) |
| `Son XMA : décodage d'avance…` | `xmalead` : chaque voix décodée d'avance (60 ms), et l'anneau rempli aussitôt que le mélangeur lit ; `xmahold` : une voix à sec garde son décodeur 50 ms au cas où le jeu la remplit. **Actif par défaut.** | VODKA (`audio.rs`, `LARP_AUDIO_BUFFER_MS`, `LARP_XMA_HOLD_MS`), de la suite son de GIMZZY | `xmalead=0` et `xmahold=0` en direct ; `LARP_XMA_LEAD_MS=0`, `LARP_XMA_HOLD_MS=0` | contre les grésillements quand beaucoup de sons partent (pas chiffré) |
| `Son : fil du décodeur XMA en priorité « la plus haute »…` | Le fil du décodeur XMA passe en HIGHEST par défaut (avant : ABOVE_NORMAL), réglable en cours de partie. | VODKA 0.5.1 (priorités des fils du son) | `xmaprio=1` en direct (ancien réglage), de -2 à 2 ; `LARP_XMA_PRIORITY` au lancement | partie des corrections du son de la 0.5.1 |
| `Son : tampons des voix XMA réutilisés…` | Les tampons d'une voix XMA arrêtée servent à la suivante (réserve de 256) au lieu d'être rendus puis refaits. | VODKA (`audio.rs`), de la suite son de GIMZZY (« reused buffers ») | `xmapool=0` en direct, `LARP_XMA_POOL=0` | moins d'allocations sur le fil du décodeur (pas chiffré) |
| `Son : décodage Opus et réverbération DSP sur des fils de larp…` | Le décodage Opus et la convolution de la réverbération quittent le fil son du jeu pour des fils `larp-apu-N` (4 au plus) et `larp-dsp-N` (2 au plus) en HIGHEST ; mêmes résultats, même ordre. **Actif par défaut.** | larpcity/larp PR #3858 (JonasGMorsch, ouverte), appliquée telle quelle ; VODKA 0.4.7 fait de même sur sa base | `LARP_AUDIO_ASYNC=0` au lancement | fil son du jeu de 97 % à 80 % d'un cœur (5900X), de 100 % à ~50 % (Xeon) ; « le hachement sous 30 img/s a disparu » |

Avec la PR #3858, les priorités du son de la 0.5.1 sont toutes là : le mélangeur du jeu garde son `TIME_CRITICAL` (larp 1.3.0 ne bride pas les priorités demandées par le jeu), `larp-apu`, `larp-dsp` et le décodeur XMA en HIGHEST, DirectStorage en `BELOW_NORMAL` (déjà dans larp 1.3.0).

Les clés en direct sont lues dans `ambient-live.txt` comme les autres (`larp_gpu::livetune`) ; le journal confirme (`updated live`). L'attente des fences compte ses cas dans le journal (`title fence waits` : `fast`, `spin`, `slept`, `timed_out`, `title`) : `title` qui monte alors que `fencewait=1`, c'est que le détour rend la main au jeu (cas non pris).

Au passage : les tests de `larp-gpu` ne se compilaient plus depuis le patch (champ `ambient` absent du shader d'essai), réparé dans un commit à part.

**Déjà dans larp 1.3.0, rien à reprendre** : `SetRoot32BitConstants` sur la seule partie changée (`constant_span` de `draw.rs`) ; fils DirectStorage en `BELOW_NORMAL` ; pas de bridage des priorités du jeu.

**Écarté** :
- `thin::submitted` par lots, nombre de traducteurs, tas « heapfeed » à 8 morceaux et seuil de 2 048 octets : retouches de VODKA sur sa propre version des listes différées et sur un `heapfeed` que larp 1.3.0 n'a pas. La PR #3863 prise à la source suffit pour l'essai.
- File de calcul asynchrone (activée par défaut chez VODKA) : souvent lente sur Pascal, et absente de larp 1.3.0.
- `HostHeap::make_from` sans verrou : utile surtout avec plusieurs traducteurs ; à revoir si `LARP_DEFER_LISTS` gagne ici.
- `mips::submission` une fois par image au lieu d'une fois par envoi (larpcity #3035) : petit ; repris ensuite, coupé par défaut (« Reprises d'autres forks », `LARP_MIPS_TRIM_ONCE`).
- Passes du compilateur de shaders (OceanDrive `fold_simple_diamonds`, lectures de descripteurs par 4, #3758) : touchent la traduction des shaders, donc tout le cache de pipelines à refaire. Reprises depuis dans la branche `shaders`, coupées par défaut : voir « Passe de simplification des shaders ».
- Bouclier « 8 Go de mémoire vidéo » (priorités de résidence) : ne vise que les cartes de moins de 10 Go ; la 1080 Ti en a 11 (à revoir pour une 1070 ou 1080).
- Priorités du compilateur du pilote et des fils « D3D Background Thread », bridage des fils de compilation quand la mémoire validée de Windows manque (#129) : touchent `pipeline/make.rs`, où le patch met déjà en pause les fils de compilation (2 en jeu).
- Classe MMCSS « Pro Audio » : déjà essayée (#2022), pire à l'oreille ; non reprise.
- Curseur « Draw distance scale » : le pack a déjà `lod_scale`.
- DLSS, Streamline, XeSS, Ray Reconstruction, RTX 50, HDR, ultrawide, manettes : rien pour une GTX 10 ou déjà ailleurs.

**Plan de mesure** (le moins de relances possible) :
1. **Un lancement** du nouvel exe (`C:\Dev\essai-vodka`, avec ses `shader-replace`), sauvegarde en ville. Relever « ms preparing » et img/s (F9, lignes `fps,` du journal) sur une vue fixe en ville, puis sur la même boucle en voiture. Écouter la même série de barrières : le son est réglé « tout actif ».
2. Dans la même partie, en direct (`ambient-live.txt`), sur la même vue fixe, 3 alternances de ~60 s : `fencewait=0` / `1`, puis `byteviews=0` / `1`. Référence au début et à la fin.
3. Toujours dans la même partie, F10 : circulation et foule à 100 %, 50 %, 25 % sur la même boucle (gain et aspect des rues).
4. Toujours en direct, le son, sur la même série de barrières, à l'oreille : `xmalead=0` + `xmahold=0` puis `60` + `50` ; `xmaprio=1` puis `2` ; `xmapool=0` puis `1`.
5. Ce qui ne change qu'au lancement, avec `outils\campagne.ps1` (2 lancements par réglage, référence comprise) : `LARP_DEFER_LISTS=auto` (le plus prometteur pour le processeur, à juger aussi sur les saccades), puis seulement si utile `LARP_AUDIO_ASYNC=0` et `LARP_DENORMALS=keep`.

### Premières mesures en direct (10/12 au soir)

Exe de la branche `vodka`, GTX 1080 Ti, 1920x1080, `upscaler_mode = balanced` (0.58), `GTX10_OMBRES=far`, `bvh_quality = low`. Vue fixe à un carrefour animé en ville, à la tombée de la nuit. Le personnage marche contre un mur : sans commande pendant ~30 s, le jeu passe en caméra cinématique et la vue change. Alternance en direct dans `ambient-live.txt`, 60 s par phase, 10 premières secondes écartées, médiane des lignes « fps » du journal.

| Réglage | img/s (3 phases) | moyenne | ms preparing | draws | carte |
|---|---|---|---|---|---|
| `fencewait=0` | 16,8 / 15,0 / 16,5 | 16,1 | 11,4 | 7 064 à 7 372 | 86–93 % |
| `fencewait=1` | 15,2 / 14,9 / 15,6 | 15,2 | 11,9 | 7 178 à 7 739 | 91–92 % |
| `byteviews=0` | 16,5 / 16,6 / 17,2 | 16,8 | 11,7 | 7 224 à 7 544 | 88–90 % |
| `byteviews=1` | 16,5 / 16,8 / 17,0 | 16,8 | 11,7 | 7 100 à 7 784 | 89–90 % |

- `byteviews` : aucune différence à l'arrêt. `fencewait` : 0,9 img/s de moins quand il est actif, mais le nombre de draws montait pendant ces phases (la nuit tombait) et la référence juste avant était à 16,3 : dans le bruit de cette vue. Compteurs de l'attente des fences sur 7 min : `fast=10372 slept=1024 timed_out=2 title=0` (le détour prend tous les cas).
- **Sur cette vue, la carte est le plafond** (86 à 93 % occupée) : rien de ce qui soulage le processeur ne peut s'y voir. Ces deux réglages sont à rejuger en roulant, où « ms preparing » monte.
- À l'oreille, la série de barrières sonne juste avec le son réglé « tout actif ».
- meshemu, d'après son journal de la même partie : la voie en deux temps est vide (6 draws sur 110 millions), 15 111 paires sur 15 309 sont en voie « corner ». La voie lente n'est donc plus un levier ; ce qui reste est le coût de la voie « corner » elle-même (dessin sans index : chaque coin de triangle relance le programme de sommet).

Prêts pour la suite, au lancement : `LARP_DEFER_LISTS=auto`, et les 9 passes de la PR #4576 par `GTX10_SAUTER_PLUS=hash,hash` dans `config-gtx10.cmd` (le lanceur les ajoute à `LARP_SKIP_PIPELINES`), à mesurer chacune à part avec `outils\campagne.ps1`.

## Reprises d'autres forks (10/12)

Branche `vodka`, à la suite des reprises de VODKA. Pistes tirées d'une revue des forks de larp et des pull requests ouvertes qui visent les GTX 10 ou le coût processeur. Mêmes règles : chaque reprise a son commit, **coupée par défaut** (sauf le remplacement de `clzero` / `mwaitx`, actif), une variable `LARP_…` au lancement et, quand c'est simple, une clé dans `ambient-live.txt` (`larp_gpu::livetune`) ; le journal dit l'état (INFO) au démarrage ou au premier usage. Aucune ne touche `larp-shader` : **pas de recompilation du cache de pipelines**. Les nouvelles variables sont déclarées « runtime » dans `pipeline/manifest.rs` (`RUNTIME_ONLY`) : les changer d'un lancement à l'autre ne refait pas le manifeste de démarrage. **Rien n'est mesuré** : les gains sont ceux annoncés par leurs auteurs, sur d'autres machines.

| Commit | Reprise | Origine | Pour l'activer | Annoncé |
|---|---|---|---|---|
| `Travail de fond du runtime D3D12…` | `ID3D12Device6::SetBackgroundProcessingMode(DISABLE_BACKGROUND_WORK)` : le pilote ne recompile plus les shaders sur ses fils « D3D Background Thread » dans les minutes qui suivent la création des pipelines. Sans `drivercache.rs`. | subbon/opex `6944d367` (`background.rs`), venu de dsvk/bandaid et Darner | `LARP_D3D12_BACKGROUND_OFF=1`, ou `bgcut=1` en direct (`bgcut=0` le rend) | 30 à 150 ms de processeur par image dans une scène lourde (relevé d'opex) ; un commentaire de larp 1.3.0 note 1 000-1 200 ms par image pendant ce travail, 830-950 après (un seul essai) |
| `Barrières UAV autour de tiled_lighting:CS_MaterialTilesInitial…` | Une barrière UAV globale avant et après chaque dispatch (directe ou indirecte) de `bad01f53f53248e5`, qui construit les listes de tuiles lues par l'éclairage. La liste des passes sautées n'est pas touchée (lanceur, `GTX10_SAUTER_PLUS`). | larpcity/larp PR #4576, commit `c529c9c`, partie « barrière » | `LARP_TILES_BARRIER=1`, ou `tilesbarrier=1` en direct | GTX 1660 SUPER : plus de tuiles noires qui clignotent sur les arêtes ; coût : deux barrières par dispatch de ce programme |
| `Tas de textures vides gardés…` | Un tas de 64 Mo qui se vide n'est plus rendu au pilote aussitôt : chaque pool (3) en garde 64 tant que la carte est sous sa cible, 2 au-delà, et ne rend les autres qu'après 10 s vides. La ligne du budget (`the streamed textures' heaps`) compte les tas vides gardés. Écart : sans la variable, D3D12 Memory Allocator garde son comportement d'origine. | larpcity/larp PR #595 (fermée sans fusion), reprise par subbon/opex `7d587f57` + `39bae595` | `LARP_KEEP_EMPTY_HEAPS=1` (au lancement seulement) | Contre la perte de la carte `0x887A0005` : sur NVIDIA (RTX 4080, 3080 Ti, 5090, sous Linux), sans elle perte en 2 à 18 min, avec elle 30 min à 2 h sans perte. Coût : de la mémoire vidéo gardée ; elle masque la cause sans la trouver |
| `Instructions clzero, monitorx et mwaitx remplacées…` | Un processeur Intel n'a pas ces instructions de la console : larp 1.3.0 les émule à chaque passage (une exception par boucle de `clzero` et par `mwaitx`). À la première faute, la boucle de mise à zéro devient un saut vers la même boucle en écritures ordinaires, `monitorx` / `mwaitx` un `nop` / `pause`, en une écriture atomique ; sinon rien n'est remplacé. Seule la mémoire du processus change. **Actif par défaut** (aucun effet sur l'image). | JonasGMorsch/larp-amd-rdna2 `3e9c8fc` (branche `cpu-ports`, porté de ReVictory) ; même travail que larpcity/larp PR #4648 et #4581 | pour le **couper** : `LARP_PATCH_CLZERO=0`, `LARP_PATCH_WAITS=0` (au lancement) | #4648 sur un Intel : +6 à +10 % d'img/s, p95 et p99 −18 à −24 % ; l'auteur du fork, pour un Xeon de cette famille : « about 15 % » |
| `Tas graphique alimenté : 8 morceaux…` | Les écritures du tas graphique alimenté (`heapfeed`) vont dans 8 morceaux selon le fil, octets copiés hors du verrou, ordre gardé par un compteur unique. Écart : la PR l'a actif par défaut, ici coupé. | larpcity/larp PR #3859 (branche `split/heapfeed` de JonasGMorsch), telle quelle avec ses tests | `LARP_OPT_FEED_UNLOCKED=1` (au lancement seulement) | `Mutex::lock_contended` de 0,27 à 0,05 cœur (Xeon E5-2696 v3) ; +6 % d'img/s là où le processeur limite (5900X) |
| `Mips : la mémoire de la carte regardée une fois par image…` | `mips::submission` ne parcourt plus la réserve des textures gardées à chaque soumission, seulement à la première de chaque image. | larpcity/larp PR #3035, telle quelle avec ses tests | `LARP_MIPS_TRIM_ONCE=1`, ou `mipsonce=1` en direct | petit (pas chiffré) |
| `Tables d'un dessin : tampons…` | Les deux tampons faits à chaque table de chaque dessin (vues prises par leurs octets, genres des jumelles) sont gardés et vidés au lieu d'être refaits. Toujours pris, sans effet sur l'image : le tampon `made` remis en réserve quand un dessin est abandonné. | larpcity/larp PR #2606, telle quelle | `LARP_SCRATCH_REUSE=1`, ou `scratchreuse=1` en direct | famille « chemins chauds » (#2416, #4219, #2606) : 1 à 2 ms par image, +1 à 4 % (RTX 4070 Ti, 3060) |
| `Liaison d'un pipeline : … un seul verrou` | À chaque changement de pipeline, un verrou de la liste au lieu de trois ; le nom du pipeline n'est noté pour les rapports qu'à sa première liaison sur la liste. | larpcity/larp PR #2416, **en partie** (`keep_pipeline`, `bound_pipelines`) | `LARP_ONE_LOCK_BIND=1`, ou `onelockbind=1` en direct | même famille ; « bind −46 % de processeur » d'après la revue des PR |
| `Grosses soumissions tardives découpées…` | Une soumission lourde envoyée en retard est coupée en deux groupes fermés aux endroits sûrs ; la carte commence le premier pendant que le processeur prépare le second. Écart : le sweep d'avant le verrou des soumissions, que la PR avait retiré de ce chemin, y est remis. | larpcity/larp PR #3326, telle quelle avec ses tests (`host/sendprep.rs`) | `LARP_SPLIT_LATE=1`, ou `splitlate=1` en direct | « a submission not yet sent » de 5,2 à 3,3 ms (RTX 4070 Ti) |
| `Envoi des soumissions par un fil à part…` | `ExecuteCommandLists` détache les listes et rend la main ; préparation et envoi sur un fil `larp-submit-ahead`, dans l'ordre des appels du jeu (Signal et Wait compris) ; le jeu attend que tout soit parti à `Present`, au dernier `Release` d'une file, à `Suspend` et à `SetEventOnCompletion` sans événement. Une ligne de bilan dans le journal. | larpcity/larp PR #5706, portée de RicerBoy/DropItLikeItsHot, telle quelle | `LARP_SUBMIT_AHEAD=1` (au lancement seulement) | pas chiffré ici |

Ce que la PR #3326 change même coupée : le corps de `Host::submit` passe dans `submit_locked`, et dans le chemin non tardif (`LARP_GPU_TIMING` seulement) les restes d'une soumission sont lâchés **sous** le verrou des soumissions et non plus juste après l'avoir rendu (le message du commit dit l'inverse : c'est ici qui est juste). Sans effet en jeu normal (soumission tardive).

**Doutes, à garder en tête pendant les essais** :
- `LARP_KEEP_EMPTY_HEAPS` garde jusqu'à 64 tas de 64 Mo par pool tant que la carte est sous sa cible : ils comptent dans l'usage, donc la réserve des mips peut avoir moins de place. À regarder sur la ligne du budget (tas vides gardés, usage contre cible). Avant de l'essayer, la piste conseillée reste une partie avec `Jouer-GTX10.cmd dred` : si DRED nomme une ressource libérée, c'est bien cette cause.
- `LARP_SUBMIT_AHEAD` et `LARP_SPLIT_LATE` déplacent l'ordre et le moment des envois : ce sont les plus risqués (blocage, plantage, image d'une image en retard). Jamais essayés avec `LARP_DEFER_LISTS`, l'attente des fences (`fencewait`) ni meshemu. Un à la fois.
- Le remplacement de `clzero` / `mwaitx` est **actif par défaut** : il réécrit du code du jeu en mémoire (jamais ses fichiers). Un plantage nouveau au chargement ou en ville : le relancer avec `LARP_PATCH_CLZERO=0` et `LARP_PATCH_WAITS=0` pour l'écarter. Le journal compte les places remplacées (`console instructions: replaced`) ; sur un processeur qui a ces instructions, rien ne fault et aucune ligne n'apparaît.
- `LARP_TILES_BARRIER` vise un défaut vu sur une GTX 1660 (tuiles noires sur les arêtes) : à juger sur l'image, en direct (`tilesbarrier=0/1`), le coût est attendu faible.
- Les variables des reprises de VODKA (`LARP_DEFER_LISTS`, `LARP_AUDIO_ASYNC`, `LARP_XMA_…`, `LARP_FENCE_WAIT_MS`, `LARP_OPT_FENCE_WAIT`, …) et `LARP_SKIP_PIPELINES` (donc `GTX10_SAUTER_PLUS`) ne sont pas dans `RUNTIME_ONLY` : en changer d'un lancement à l'autre refait le manifeste de démarrage (démarrage plus long, pas de recompilation des shaders). À ajouter si la campagne en souffre.

**Écarté** :
- Plantage du compilateur NVIDIA de Pascal (larpcity/larp PR #4743 partie 2, `LARP_MOVRELS_CHAIN` ; lex021 `47ff0108`, passe `REUSE` retirée pour `4e296b1885c37b29`) : tout est dans `larp-shader` (traduction de `v_movrels_b32`, clé du cache de shaders), donc tout le cache de pipelines à refaire. À voir avec les travaux sur la traduction des shaders.
- PR #4219 (`State::clear` sauté sur un état recyclé intact) : en conflit avec la PR #3863 déjà reprise (`list.rs`), et sa sûreté demande que chaque chemin qui touche l'état passe par `mark_used`, à vérifier dans tout `draw.rs` et les fils de `LARP_DEFER_LISTS` : plus d'une heure, pour un `clear` de moins par reset de liste.
- PR #1959 (envoi par un fil à part, autre façon) : même but que la #5706, en conflit dans `host.rs` et `queue.rs`.
- Reste de la PR #2416 : `DispatchMesh` par `list7` (chemin des mesh shaders, où passe meshemu), `WriteBufferImmediate` sans cast (chemin rare), ensemble des objets envoyés en mémoire de fil.
- `drivercache.rs` d'opex (sortir le cache DXCache de NVIDIA de la mémoire de travail) : utile surtout avec 16 Go de RAM ou moins.

**Plan de mesure** (après celui des reprises de VODKA) :
1. En direct, dans une même partie, sur la vue fixe en ville puis en roulant, alternances de ~60 s : `bgcut=1` / `0` (dans les premières minutes après le chargement, quand le pilote recompile), `mipsonce`, `scratchreuse`, `onelockbind` (0/1), `splitlate` (0/1). Relever « ms preparing », img/s et la ligne des soumissions.
2. `tilesbarrier=0/1` en direct, sur l'image : arêtes en intérieur et en extérieur, de jour.
3. Au lancement, un à la fois avec `outils\campagne.ps1` : d'abord `LARP_PATCH_CLZERO=0` + `LARP_PATCH_WAITS=0` contre le défaut (le remplacement, le plus prometteur ici), puis `LARP_OPT_FEED_UNLOCKED=1`, `LARP_SUBMIT_AHEAD=1`, puis `LARP_D3D12_BACKGROUND_OFF=1` dès le départ.
4. Stabilité : `LARP_KEEP_EMPTY_HEAPS=1` sur une longue partie (au-delà des ~15 min où la carte se perd), après l'essai DRED.

## Passe de simplification des shaders (10/12)

La branche `shaders` part de `vodka`. Elle ajoute trois passes au traducteur de shaders, chacune derrière son interrupteur, **toutes coupées par défaut**. Rien n'est mesuré en jeu.

Les chiffres sont comptés hors du jeu par l'outil `compter-passes` (commit `3c6d039`). Il traduit, comme sur une carte NVIDIA (vagues de 32, `LARP_RT_MISS=1`), les 19 072 programmes de la liste de pipelines du joueur (`created-shaders.bin`). La liste nomme 88 890 pipelines. Les « pipelines touchées » sont celles qui nomment au moins un programme changé : le pilote les recompile.

| Commit | Interrupteur (au lancement) | Ce qu'il fait | Origine | Programmes changés | Pipelines touchées | Paires meshemu |
|---|---|---|---|---|---|---|
| `5299cf7` | `LARP_SHADER_CFG=1` | Simplifie le flot de contrôle dans les passes de nettoyage : blocs vides, sauts en chaîne, blocs fusionnés. | Pull request larpcity/larp #3758 avec ses 18 tests (sur `main` de larp, dans aucune version publiée) | 4 546 (-0,06 % d'octets) | 13 120 | 2 734 |
| `665213d` | `LARP_SHADER_DIAMONDS=1` | Change en `select` les petits losanges purs (un `if` à deux bras de 4 instructions au plus). | VODKA `fold_simple_diamonds` (skuza-oss/vodka `6d08b4d`, d'après OceanDrive) | 146 | 379 | — |
| `c742f83` | `LARP_SHADER_RAW_LOADS=1` | Lit en un seul chargement (4 mots au plus) ce qui en prenait plusieurs ; pose la borne sur la base d'un décalage ; saute le test de bouclage sur un décalage constant ; garde la valeur de la première voie uniforme hors des boucles. | JonasGMorsch/larp-amd-rdna2 `9ac8262`, reporté à la main, mesuré en amont sur RADV seulement | 17 938 (-6,5 % d'octets) | 74 401 | 6 562 (toutes) |
| | les trois | | | 17 989 (-6,6 %) | 74 447 | 6 562 |
| (déjà dans 1.3.0) | `LARP_HOST_FLOAT=1` | Voies rapides des flottants (min/max, `legacy_mul`, `med3`), sur NVIDIA seulement. | larp 1.3.0 (`emit/lower.rs`) | 14 295 (-2,1 %) | 62 971 | 6 140 |
| | `RAW_LOADS` + `HOST_FLOAT` | | | 18 179 | 83 066 | |

- **Valeurs acceptées** : `1`, `on`, `true` ou `yes`. `LARP_HOST_FLOAT` prend `1`, `on` ou un masque de 1 à 7.
- **Comparaison avec l'amont** : la PR #3758 y changeait 5 334 programmes sur 25 689 (-0,06 % d'octets), du même ordre qu'ici.
- **`LARP_SHADER_RAW_LOADS` est le seul gros changement.** Il touche 94 % des programmes : l'activer revient à recompiler presque tout le cache de pipelines.

**Validation** avec le validateur DXIL (`dxil.dll` du DXC du dépôt), sur les programmes changés :
- les 17 989 programmes que changent les trois passes ensemble ;
- les 4 623 que changent `CFG` + `DIAMONDS` ;
- 3 000 programmes, tirés au hasard, parmi ceux que change `HOST_FLOAT`.

Passes coupées, le validateur refuse déjà les mêmes programmes : 120, 17 et 23 (signatures d'entrée ou de sortie, modes d'interpolation). Les passes n'ajoutent ni n'enlèvent aucun refus.
- Aucune traduction ne tombe en erreur, quelle que soit la combinaison.

**Tests de `larp-shader`** :
- 71 réussis et 4 ignorés, avec et sans `--features host`, hors tests sur la carte (`--skip gpu`).
- Ils comprennent les 18 tests de la PR #3758 et 4 nouveaux : `without_cfg_the_blocks_stay_as_before`, `simple_diamond_becomes_a_select`, `int_sum_sees_through_adds_of_constants` et `extra_passes_are_off_unless_asked`.

**meshemu** : sur 300 paires tirées au hasard parmi celles que les trois passes changent, `meshemu-conv all` donne le même résultat passes coupées et passes actives. Les 300 sont converties (297 en voie « corner »), aucun échec.

### Effet sur le cache

- **Le nouvel exe sans aucune variable traduit chaque programme octet pour octet comme avant.** C'est vérifié sur les 19 072 programmes : 0 différence avec l'exe de `vodka`.
  - La clé du cache des shaders contient les sources de `larp-shader`. Au premier lancement, le processeur retraduit donc tout une fois : ~6 à 7 min sur 6 fils, et environ 1,9 Go de plus dans `C:\Larp\cache\shaders`.
  - Les pipelines, elles, sont rangées sous le contenu de leur DXIL : le pilote n'en recompile **aucune**.
  - Seul l'index de démarrage (`C:\Larp\cache\warm-manifest-v1.bin`) est refait, comme à chaque nouvel exe.
- **Chaque combinaison d'interrupteurs, `LARP_HOST_FLOAT` compris, a sa propre clé.** Elle coûte une traduction complète de plus (~7 min, ~1,9 Go). Le pilote ne compile que les pipelines touchées (tableau), et meshemu ne convertit que les paires changées.
- **Rien n'est effacé.** Les traductions et les pipelines d'avant restent sur le disque. Revenir à une combinaison déjà faite, ou à l'ancien exe, retrouve son cache sans recompiler.
- **`LARP_HOST_FLOAT` se combine avec les trois passes.** Il agit pendant la traduction, et les passes nettoient ensuite le résultat. Avec `RAW_LOADS`, les deux ensemble touchent 83 066 pipelines : autant tout précompiler une seule fois avec les deux, plutôt que deux fois chacun.
- **Durées estimées** : une précompilation complète a pris ~26 min (mesurée sur 1.3.1-rc.3). On en déduit :
  - `LARP_SHADER_CFG` (15 % des pipelines) : ~10 à 15 min.
  - `RAW_LOADS`, `HOST_FLOAT` ou les quatre : ~25 à 30 min.
  - Les paires meshemu se convertissent ensuite en jeu, en tâche de fond : ~0,12 s par paire sur 4 fils, soit ~13 min pour les 6 562.

### Marche à suivre pour la nuit (jeu fermé)

1. **Sauvegarde** (facultative, car rien n'est effacé) :
   - copier `C:\Larp\cache\pipelines` (2,5 Go), `C:\Larp\cache\warm-manifest-v1.bin` et `C:\Larp\bin\meshemu\cache` (6 Go) ;
   - garder l'exe en place sous un autre nom.
2. **Référence** : installer `C:\Dev\essai-shaders\larp.exe` et son dossier `shader-replace`, sans variable. Lancer `jeu\Jouer-GTX10.cmd precompile` : c'est une retraduction seule, ~7 min, sans recompilation.
3. **Essai** : ajouter dans `config-gtx10.cmd` les lignes voulues, puis relancer `Jouer-GTX10.cmd precompile` (~25 à 30 min avec `RAW_LOADS`). Pour tout essayer d'un coup :
   ```
   set "LARP_SHADER_CFG=1"
   set "LARP_SHADER_DIAMONDS=1"
   set "LARP_SHADER_RAW_LOADS=1"
   set "LARP_HOST_FLOAT=1"
   ```
4. **meshemu** : il voit comme neuves les paires mesh/pixel dont un programme change.
   - Le premier lancement les convertit en tâche de fond (voie lente).
   - La voie rapide « corner » ne revient qu'au lancement suivant (`jeu\bin\meshemu-corner-maj.ps1`).
   - Donc jouer une fois quelques minutes dans les lieux de mesure, quitter, relancer, **puis** mesurer.
5. **Mesure en A/B** : ne changer que `config-gtx10.cmd` entre deux lancements. Chaque réglage retrouve son cache, sans recompiler.
   - Si l'ensemble gagne, ou montre un défaut d'image, chercher le coupable passe par passe. Cela demande une précompilation de plus par combinaison.
   - Commencer par `RAW_LOADS` seul : c'est la passe qui change le plus, et la seule qui n'a jamais tourné sur une carte NVIDIA.
6. **Retour arrière** : enlever les lignes de `config-gtx10.cmd`, ou remettre l'ancien exe ; le cache d'avant est encore là. Pour un défaut d'image : noter le lieu, couper la passe, relancer.

### Écarté

- **Lectures de descripteurs par 4 (VODKA)** : c'est une retouche du masque dans `place_descriptors`, une fonction de VODKA que notre base n'a pas. Rien à porter seul.
- **JonasGMorsch `2839a54`** (LICM, élimination de barrières, `HOIST`, `LARP_LICM_CBUF`, 2 000 lignes) :
  - il est bâti sur une base qui a divergé, et il est en conflit avec la PR #3758 dans `optimise` et `merge` ;
  - l'amont l'a mis de côté : élimination de barrières non validée, gains mêlés ;
  - l'amont l'a recoupé en deux PR ouvertes, #4534 (`HOIST`) et #4536 (LICM), sur un `main` plus récent. Elles ne s'appliquent pas non plus (5 morceaux sur 9 refusés). À reprendre quand elles seront fusionnées.
- **JonasGMorsch `33abdf5`** (`LARP_W32_BARRIER_OPT`, PR larp #772 ouverte) : il dépend de l'élimination de barrières de `2839a54`.

## Branche essai-1112 (11/12)

La branche `essai-1112` part de `vodka`. Elle reprend la branche `shaders`, puis ajoute les modifications ci-dessous, une par commit. **Les interrupteurs sont tous coupés par défaut** : sans variable, l'exe se comporte comme celui de `vodka` + `shaders`. Les reprises de stabilité, elles, n'ont pas d'interrupteur. Rien n'est mesuré en jeu.

L'exe est `C:\Dev\essai-1112\larp.exe` (MD5 `436f524b78daa4ed55fb3f38b24abdbf`), avec son dossier `shader-replace`, identique à celui d'`essai-shaders`. Pour l'installer, suivre la marche « pour la nuit » plus haut.

| Commit | Interrupteur | Ce qu'il fait | Origine |
|---|---|---|---|
| `c08a04d` | `GTX10_OMBRES_RYTHME=N` dans `config-gtx10.cmd` (→ `LARP_SHADOW_FAR_EVERY`) | Ombres lointaines du soleil redessinées une image sur N (N de 2 à 8). Les 2 cellules proches de l'atlas sont redessinées à chaque image. | écrit ici, dans la même idée que `GTX10_OMBRES` |
| `e3579c9` | `LARP_SHADER_F16_RNE=1` | Conversion flottant 32 → 16 bits arrondie au plus proche, en 17 opérations entières, au lieu de l'arrondi actuel. | PR larpcity/larp #3825 (tête `c362fe0`), avec ses tests |
| `28b55d4` | `LARP_SHADER_F16_RTZ=1` | Arrondi vers zéro du fp16 par l'instruction de conversion de SM5 (`legacyF32ToF16`), sur NVIDIA seulement. Le message du commit cite `13ed1a9` : la tête de la PR est `039abdc`. | PR larpcity/larp #5343 (même idée que #1512), avec ses tests |
| `c1edcc1` | aucun | Vues typées de tampons : 4 Kio de marge après le dernier élément (carrés dans le ciel). | PR #5522 |
| `54637fe` | aucun | Fenêtres du flux lues et écrites sans lecture déchirée (seqlock). | PR #5538 |
| `3c576c9` | aucun | Allocateurs de listes remis à zéro gardés sur le fil qui les a créés. | PR #5573 |
| `86c113e` | aucun | Tables persistantes : écritures de longueur nulle, bornes sur 64 bits, ordre Acquire/Release. Conflit avec notre reprise de #3863 réglé à la main : notre `will_write` est gardé. | PR #5556 |
| `a1bc5e9` | aucun | Ray tracing : écritures des structures ordonnées entre files face aux lectures RT. Un morceau a été replacé à la main dans `rt::copied`. | PR #5507 |

Toutes ces PR sont sous licence GPL-3.0-or-later, comme larp.

### Ombres lointaines une image sur N

- **Réglage** : `set "GTX10_OMBRES_RYTHME=2"` (ou 3, 4…) dans `config-gtx10.cmd`. On peut garder 1 ou 3 cellules proches au lieu de 2 avec `LARP_SHADOW_FAR_EVERY=2,keep=3`.
- **Principe** : les images de repos, les dessins dans les cellules lointaines de l'atlas d'ombres sont sautés. Leur effacement est réduit aux cellules proches, si bien que l'ombre de l'image d'avant reste dans l'atlas.
- **À lire dans le log** : la ligne `shadows: far cascades drawn one frame in N: X draws a frame left out, Y atlas clears a frame narrowed to the near cascades`.
  - Y doit être proche de 1 par image de repos.
  - Si Y vaut 0 alors que X n'est pas nul, le jeu vide l'atlas autrement (par un calcul ou une copie), et les ombres lointaines clignoteront. Dans ce cas, couper le réglage.
- **Limite** : le mouvement d'une cascade n'est pas détecté, faute de signal fiable. En déplacement rapide, ou quand le soleil bouge, les ombres lointaines peuvent sauter ou retarder de N−1 images.
- **Mesuré (11/12, N=3)** : aussi rapide que couper les cascades lointaines (`GTX10_OMBRES=far`). Le log donne 0,67 effacement réduit par image, soit 1 par image de repos : l'atlas est bien conservé.
- **Vu en jeu (11/12, N=3)** :
  - les ombres d'une voiture qui roule avancent par crans : attendu, accepté ;
  - **défaut** : les ombres lointaines clignotent (elles disparaissent puis reviennent) dès que la caméra tourne ou que la voiture accélère. Écran fixe, aucun défaut.
- **Cause (lecture du code, pas de capture en jeu)** : le réglage ne touche qu'aux dessins et à l'effacement de l'atlas, jamais aux constantes du jeu. Le jeu recalcule à chaque image la matrice de chaque cascade et l'écrit dans les tampons de constantes que lisent la passe d'ombres et la passe d'éclairage. Les images de repos, l'éclairage lit donc l'ancien contenu de l'atlas avec la matrice nouvelle.
  - Caméra fixe, la matrice ne change pas : aucun défaut, ce qui colle avec l'essai.
  - Le clignotement à la rotation montre que les cascades de ce jeu suivent la direction de la vue (cadre et plage de profondeur ajustés à chaque image), pas seulement la position par pas de texel. Quand la plage de profondeur change, la comparaison bascule sur toute la cellule : l'ombre disparaît, puis revient à l'image redessinée.
  - Cause secondaire possible, non vérifiée : des dessins d'une même cellule enregistrés par plusieurs fils, de part et d'autre du début d'image, mêlent ancien et nouveau contenu. Invisible caméra fixe, comme le défaut principal.
- **Pas de correction dans cette branche** :
  - figer aussi les matrices (garder, les images de repos, celles de la dernière image dessinée dans ce que lit l'éclairage) est la seule façon de garder le gain en mouvement. Mais l'émulateur ne sait pas où le jeu range ces matrices : quel tampon, à quel décalage, avec quelles autres valeurs liées (bornes des cascades, plage de profondeur, taille du texel), ni quelles passes les lisent (éclairage, transparents, brouillard, eau). Il faut d'abord une capture en jeu (`LARP_RECORD`) des constantes de la passe d'ombres et de la passe d'éclairage, sur deux images caméra en rotation. Ensuite seulement, une substitution de ces constantes dans une copie du tampon. Plusieurs heures, et un travail propre à ce jeu ;
  - ne sauter que si la cascade n'a pas bougé : faute de savoir quelle constante porte la matrice, il faudrait comparer tout le contenu des tampons liés au premier dessin de la cellule, au risque qu'une valeur qui change à chaque image (temps, vent) empêche tout gain. Et l'écart ne se voit qu'au premier dessin, après l'effacement déjà réduit : il faudrait décider avec une image de retard, avec une image fausse à chaque départ de mouvement. Gain à l'arrêt seulement, là où il compte le moins. Écarté sans capture.
- **Conseil** : laisser `GTX10_OMBRES_RYTHME` vide pour jouer. Pour le gain, `GTX10_OMBRES=far` (cascades lointaines coupées) reste le réglage sans clignotement.
- **Reste à faire en jeu, si l'on veut reprendre l'idée** : vérifier la cause d'un coup d'œil (N=3, caméra qui tourne lentement à pied : les ombres lointaines doivent glisser ou s'éteindre une image sur trois, et rien avec `=2,keep=4`, qui ne laisse aucune cascade au repos), puis la capture des constantes décrite plus haut.
- **Capture des constantes (11/12, build diag, `LARP_DUMP_DRAW_BYTES=0..f`, F7 en voiture, 3 séries de 4 images)** :
  - **Écrivains** (dessins dans l'atlas 768x3072) : un bloc de 480 octets en table (`s1+16`) : axes du soleil (mots 0 à 11), échelle de la cascade (mot 16 = 2 × celle des lecteurs), centre de la cascade dans le monde (mots 48 à 50).
  - **Lecteurs** : environ 300 programmes par image (éclairage, transparents…) lisent les 4 cascades dans **un seul bloc de 656 octets** en table, écrit par le processeur et recopié par l'émulateur depuis la mémoire du jeu. Cascade i : échelle aux octets `144 + 16 i`, décalage aux octets `208 + 16 i` (4e mot = i). Aucun autre bloc ne porte ces valeurs.
  - **Le lien** (vérifié à 1e-8 sur les images dessinées) : `décalage = échelle × M (centre − caméra) + (0, 0, 0.5)`, `M` = colonnes des trois premières lignes du bloc. Les positions des lecteurs sont relatives à la caméra.
  - **Cause confirmée** : dans les images de repos, écart entre ce que lit l'éclairage et ce que tient l'atlas de 20 à 64 texels et, caméra qui tourne, de **12 à 22 m en profondeur** pour la cascade la plus lointaine (l'ombre disparaît). En ligne droite : 2 à 5 m de glissement.
  - Geler les valeurs telles quelles ne suffit pas (positions relatives à la caméra : l'erreur deviendrait le chemin de la caméra, autant qu'aujourd'hui). Il faut les corriger du déplacement de la caméra, que donne la cascade 0 (dessinée à chaque image : son centre et son décalage).
- **Correction, `LARP_SHADOW_FAR_FREEZE=1`** (coupée par défaut, sans effet sans `LARP_SHADOW_FAR_EVERY`), `shadowfreeze.rs` + un appel dans `draw.rs` `table_constants` : les blocs sont reconnus à leur contenu (pas de hash). Un bloc d'écrivain lié : son centre est noté. Le bloc des lecteurs : une étape à la soumission de la liste, après sa recopie, qui, dans une image de repos, remplace échelles et décalages des cascades lointaines (64 octets) par ceux de la dernière image dessinée, corrigés : `o' = s_d (M (C_d − C_0) + (o_0 − c) / s_0) + c`. Garde-fous : cascade 0 de l'image pas encore vue, cascade 1 qui ne lui correspond pas, soleil qui a tourné, écart de plus d'une demi-cellule (coupure), plus de 16 images sans dessin : bloc laissé tel quel. Ligne du journal : `far cascades frozen with the atlas: N reader views a frame patched, M left as written, D drawings a frame taken`. Tests sur les octets de la capture (`shadowfreeze::tests`). Exe d'essai : `C:\Dev\essai-gel\larp.exe` (MD5 `7d7c73a9aba115358caaf23ffc5b995f`, `essai-1112` + ce commit), `shader-replace` identique. À essayer avec `GTX10_OMBRES_RYTHME=3` et `LARP_SHADOW_FAR_FREEZE=1`. **Essayé en jeu le 11/12 : jamais déclenché** (ligne de démarrage présente, aucune ligne de bilan, ombres qui clignotent comme avant).
- **Pourquoi, et 2e version (11/12)** : les deux blocs vivent dans le tas graphique que le titre écrit et que `heapfeed` recopie vers la carte ; leurs vues de constantes y sont lues en place (`Constants::InHeap`), jamais recopiées par `table_constants`. L'appel placé là ne voyait donc rien (et la ligne ne s'affichait que si un bloc avait été vu). Le dump diagnostic trompait aussi : il classe ces vues « filled from title memory » sans regarder le tas alimenté. 2e version : le bloc est vu dans `list_entry` (au bind de chaque table, avant tout tri), l'image « dessinée ou au repos » est la décision de l'émulateur à ce moment (`far_drawn_now`), et le correctif réécrit les 64 octets **dans la mémoire du titre** par `watch::our_write` + `write_mapped`, ce qui passe par `heapfeed::layer_wrote` : la recopie part avec la soumission (les étapes passent avant `heapfeed::send`). Ce qui n'est pas encore là (dessins de la cascade 0 ou des lointaines dans une liste suivante) est recherché à la soumission suivante. Ligne de journal toujours affichée quand c'est actif, avec les compteurs de rejet : `far cascades frozen with the atlas, a frame: views bound of 480 bytes A (cascade draws' B), of 656 bytes C (readers' D); readers' views E of a drawn frame, F changed; left: no drawing …, no cascade 0 draw …, cascade 1 differs …, sun turned …, too old …, nothing to change …, rewritten by the title …; no atlas yet …; drawn frame waiting for its far draws …`. Lecture : C ou D à 0 → le bloc n'est pas lié par une table (vue racine ?) ; B à 0 → les dessins des cascades ne passent pas par là ; F > 0 → le gel agit. Exe : `C:\Dev\essai-gel2\larp.exe` (MD5 `c05c2c0dc3fc138185da1193759fde5c`), `shader-replace` identique. **Vu en jeu le 11/12 (15h46)** : le gel agit (« changed » 4,5 à 5,3 par image), mais « too old » 10 à 13 par image, et le joueur voit toujours des taches noires au loin en roulant ou en tournant la caméra.
- **3e version (11/12)** : la garde d'âge comptait les **vues** des images de repos (16 au plus), pas les **images**. Or le titre lie quelques dizaines de blocs de lecteurs distincts par image (≈ 28 par image dessinée vue dans le journal) : après 16, le reste d'une image de repos et toute la suivante gardaient les décalages frais sur un atlas ancien (16 / 3 = 5,3 « changed » par image, exactement le chiffre du journal), et le mélange de vues corrigées et non corrigées clignote. Maintenant : le numéro d'image (`recorded_frame`) est noté au premier bind de chaque bloc, et une image de repos suit le dessin tant qu'elle est au plus `2 × every` images après lui ; une image d'avant le dessin n'est pas corrigée. `BLOCKS_KEPT` 8 → 128 (les blocs se chassaient entre eux). Ligne de journal : en plus, l'âge moyen et maximal des vues corrigées (`changed (X frames after the drawing, N at most)`) et `never dealt with` (blocs oubliés sans avoir été traités, restés tels que le titre les a écrits). Formule revérifiée sur les 3 séries de la capture pour les cascades 2 **et 3** : dans l'image dessinée, elle redonne les décalages du titre à 1e-7 près ; test Rust ajouté pour la cascade 3 (image dessinée et image de repos). Exe : `C:\Dev\essai-gel3\larp.exe` (MD5 `bd3265ef0a3be873a85f6ac8296b61ba`), `shader-replace` identique. **Vu en jeu le 11/12 (16h08, avec les réglages VODKA dont `LARP_DEFER_LISTS=1` et `LARP_OPT_FEED_UNLOCKED=1`)** : « beaucoup mieux », mais clignote encore un peu, quelques ombres fausses. Journal : `changed` 14 à 63 par image (bien plus que 2 × les vues des images dessinées, 8 à 12), `no cascade 0 draw` 27 à 100 (essais répétés), `never dealt with` 2 à 27, `drawn frame waiting for its far draws` 3 à 72 (0 à 2,5 sans `LARP_DEFER_LISTS`).
- **4e version (11/12) : le numéro d'image des listes traduites plus tard** : avec `LARP_DEFER_LISTS`, nos fils traduisent les listes derrière le titre, et `recorded_frame()` donnait le numéro d'image du moment de la traduction, souvent l'image suivante. Les dessins d'une image et les passes qui lisent l'atlas pouvaient tomber dans deux tours différents : cascades lointaines dessinées à moitié par `LARP_SHADOW_FAR_EVERY` (ombres fausses), lecteurs d'une image dessinée pris pour une image de repos et « corrigés » à tort (d'où trop de `changed`), et l'inverse (d'où `waiting for its far draws`). Maintenant : chaque enregistrement (`list::thin::Recording`) retient le numéro d'image quand le titre commence la liste (`draw::frame_now`), et le fil qui la traduit le reprend (`draw::in_list_frame`, valeur de fil, lue d'abord par `recorded_frame`). Sans `LARP_DEFER_LISTS`, rien ne change. Dans le gel : les attentes (`no drawing`, `no cascade 0 draw`, `waiting for its far draws`) ne sont plus comptées qu'une fois par bloc, et `never dealt with` est réparti en trois : cascade 0 dessinée après la dernière soumission du bloc (passe jouée avant les ombres de l'image), image dessinée dont les dessins lointains ne sont jamais venus, et blocs dont aucun dessin n'a les axes (une autre lumière ou une autre vue, pas l'atlas du soleil : à ignorer). Exe : `C:\Dev\essai-gel4\larp.exe` (MD5 `93c628149175ac3c1fa818d7ef49d515`), `shader-replace` identique. **Vu en jeu le 11/12 (17h11)** : compteurs propres (`changed` ≈ 2 × les vues dessinées, âge 1,5, une fois 4 et une fois 5 ; restes : `far draws never came` 0,25 à 5,3, `another view` 0 à 4), de petits clignotements restent.
- **5e version (11/12, avant une 2e capture)** : (1) `Atlas` ne gardait sa décision « dessinée ou au repos » que pour une image (`frame`, `draws`) ; avec `LARP_DEFER_LISTS`, nos fils traduisent des listes de deux images à la fois, et une liste de l'image d'avant, revenue après une de la suivante, faisait redécider l'image d'avant, parfois dans l'autre sens (cascades lointaines dessinées à moitié). Elle garde maintenant les décisions des 8 dernières images (`decided`), `drawn`, `filled` et `cleared` ne reculent plus (test `far_cells_keep_their_frames_decision_when_lists_interleave`). (2) Un âge de 4 ou 5 voulait dire qu'une image dessinée n'avait pas été notée (ses vues jamais traitées) : les images de repos suivantes étaient corrigées d'après le dessin d'avant, alors que l'atlas en tenait un plus récent. Chaque bloc retient maintenant le dernier dessin décidé jusqu'à son image (`Atlas::last_drawn(frame)`) ; s'il est plus récent que le dessin noté, le bloc est laissé (`its drawing missed`), s'il est plus ancien, c'est `too old`. (3) Dans un exe avec diagnostics, chaque bloc de lecteurs donne des lignes `shadowfreeze:` dans `frame-N-ops.txt` des images capturées : premier bind (avec sa liste), ce qui en a été fait, et pour un bloc changé les mots avant et après. Exe de capture : `C:\Dev\diag-gel4\larp.exe` (profil `diag`, `--features diagnostics`, MD5 `93dd8fe9b9474f40d3cf2c04ffd0085f`) ; même code en release : `C:\Dev\essai-gel5\larp.exe` (MD5 `eee7dfbe928d4cf9c361552a3516ff8f`). Vidéos du joueur sur gel4 (17h20), analysées (doublons retirés, images voisines recalées par flot optique) : bascules d'une seule image de grandes zones (route à 5-40 m et la voiture elle-même, déjà en cascade 2 : cascade 0 ≈ 12 m de côté, 1 ≈ 27 m), irrégulières, pas au rythme de 3 ; pas de tremblement au bord de l'atlas lointain. Cohérent avec (1).
- **Vu en jeu le 11/12 (18h, gel5, sans VODKA, même trajet au soleil)** : 21,5 img/s contre 20,6 en ombres pleines, mais la route à 5-25 m bascule encore par moments, et l'ombre paraît « granuleuse ». Vidéo de 18h19 (gel5 avec VODKA, soleil bas, presque à l'arrêt) : clignotement aussi sur les façades, cette fois lié au rythme de 3 (score par rang modulo 3 : 30 / 21 / 6). Journal : `its drawing missed` 0,5 à 1,1 par image, `far draws never came` 0,1 à 1,2, `cascade 0 drawn after` 0,2 à 3,5.
- **6e version (11/12), dernière tentative** :
  - **Cause retenue** (relecture de la capture de 14h, `frame-*-bytes.txt` : axes de chaque vue de 656 octets et de chaque dessin de cascade, dans l'ordre d'enregistrement) : le titre lie des vues de lecteurs **de l'image d'avant** au début de l'image suivante (6 vues à la trame 6446, 2 à la 7479), et une passe en retard lie des vues **de deux images avant** (axes 3eb3f841 liés aux trames 7479, 7480 et 7481). Le gel 2 à 5 donnait à chaque vue le numéro de l'image **en cours d'enregistrement** à son premier lien. Une image sur trois, celle d'avant un dessin, ses vues tardives passaient pour des vues de l'image dessinée : laissées telles quelles, sur un atlas qui tenait encore le dessin d'avant (bascule d'une image de grandes zones, au rythme de 3 quand peu de choses bougent). Les mêmes vues faisaient manquer le dessin (`its drawing missed`), et donc deux images de repos entières sans correction.
  - **Correction : plus aucun numéro d'image.** Ce qui compte est lu dans le contenu et dans l'ordre d'envoi à la carte :
    - un dessin vers une cellule lointaine (la cellule vient de la fenêtre du dessin, `State::atlas_cell`, passée par `draw.rs` `stage_lists`) met son dessin « sur la carte » à la soumission de sa liste (`CARD`). Les dessins lointains d'une image au repos ne sont jamais liés (sautés avant), donc rien de faux n'y entre ;
    - un dessin vers une cellule proche note la cascade pour l'image de ses axes (`FRAMES`, 16 images) : le soleil bouge, les axes sont propres à une image ;
    - une vue de lecteurs est traitée à **chaque** soumission d'une liste qui la lie, tant que la carte a changé : son image est celle de ses axes, sa caméra la cascade 0 de cette image ; une cascade lointaine dont le dessin sur la carte est de sa propre image garde les mots du titre, les autres sont déplacées vers le dessin sur la carte. Une vue changée avant l'arrivée du dessin de son image reprend les mots du titre (`changed again later`).
    - Les échelles sont prises dans la vue du dessin (x et y divisés par 2, profondeur changée de signe, 4e mot = 1 / profondeur) : vérifié au bit près sur les cascades 0, 2 et 3 de la capture (test `cells_give_the_readers_scales`).
    - Les vues de la passe en retard sont traitées comme les autres (déplacées vers le dessin sur la carte, avec leur propre caméra) : l'écart reste alors le même à chaque image, au lieu de changer avec le rythme de 3.
  - **Ligne de journal** : `shadows: far cascades frozen with the atlas (6th), a frame: … far drawings put on the card X …; readers' views read with their own frame's far drawing A, changed B (C frames after the drawing, D at most), changed again later E; left: no cascade 0 draw of their frame F, …`. Attendu : X ≈ 0,67 (2 cascades une image sur 3), A + B ≈ le nombre de vues par image (une vingtaine), C entre 1 et 2, D ≤ 2, F petit (vues d'une autre caméra). `frames the sun's axes do not tell apart` doit rester à 0 : sinon le soleil est immobile (heure figée) et le gel ne distingue plus les images.
  - **« Granuleux »** : pas de cause trouvée dans le calcul (décalages justes à 1e-6, soit 0,001 texel). Deux causes possibles, propres au rythme et que le gel ne peut pas corriger : les ombres de ce qui bouge (branches, véhicules, piétons) n'avancent qu'une image sur 3 dans les cascades lointaines, et l'upscaler temporel mélange un motif d'ombre qui change par sauts au lieu de changer à chaque image.
  - Tests : `shadowfreeze::tests` (8), dont `a_view_follows_the_drawing_on_the_card`, `own_frame_keeps_the_titles_words`, `views_left_as_written`.
  - Exe : `C:\Dev\essai-gel6\larp.exe` (MD5 `5ff46cc768625946d3b9f61038135dfb`), `shader-replace` identique. **Règle d'arrêt décidée** : si cette version clignote encore en jeu, l'idée est abandonnée (ombres pleines, ou `GTX10_OMBRES=far`).
- **Vu en jeu le 11/12 (18h41, gel6 avec VODKA)** : clignote encore. Vidéo de 18h46 (8 s, la voiture ralentit puis s'arrête) : sur le pignon d'une maison, une ombre tramée couvre la façade pendant **3 images de jeu de suite** (un tour complet du rythme), disparaît, puis revient **une seule image** une vingtaine d'images plus tard. Vidéo de 18h45 (en roulant) : bascules d'une image sur la route. Le rang modulo 3 n'a pas pu être lu : la vidéo perd des images de jeu.
  - Journal, deux régimes. En déplacement (27 lignes sur 37) : `far drawings put on the card` 0,51 à 0,63 par image au lieu de 0,67 (**16 % de dessins lointains en moins** en moyenne), `no cascade 0 draw of their frame` pour 23 % des vues, âge maximal 16 (un dessin dont l'image n'a pas été notée). À un endroit, à l'arrêt : 0,67, aucune vue sans cascade 0, mais `frames the sun's axes do not tell apart` 0,6 par image, 18 vues sur 29 « de l'image du dessin » et 11 changées, l'inverse de ce qu'un dessin une image sur trois doit donner.
- **7e version (11/12) : la cause lue dans les octets de la capture** (la règle d'arrêt de la 6e a été levée à la demande du joueur, à condition de prouver la cause avant de corriger) :
  - **Cause principale, prouvée sur la capture de 14h.** La constante 0,5 de la vue d'un dessin de cascade (mot 30) est un produit calculé par le titre : elle sort à 0,5 ou une unité du dernier bit en dessous (`3effffff`), dans **6 vues de dessin sur 38** de la capture (16 %, le chiffre du journal). Le gel, depuis sa 1re version, ne reconnaissait une vue de dessin qu'avec 0,5 au bit près : c'est la même cause qui donnait, version après version, les restes du journal (`far draws never came`, `its drawing missed`, `no cascade 0 draw`). Les deux défauts vus en sortent :
    - un dessin **lointain** non reconnu n'arrive pas « sur la carte » : pendant tout son tour (3 images, image dessinée comprise), les lecteurs sont envoyés vers le dessin d'avant. Rejoué sur la trame 7481 de la capture (cascade 2 arrondie) : 56 texels d'écart ;
    - une **cascade 0** non reconnue laisse son image sans caméra : dans une image de repos, ses vues gardent les mots du titre sur un atlas qui tient un dessin plus ancien. Rejoué sur la trame 6447 : 20 et 28 texels d'écart (des texels entiers : le titre cale ses cascades sur la grille), et la profondeur (0,008 et 0,026 de la plage). Une seule image fausse.
    - Les échelles tirées de la vue du dessin ne sont pas non plus égales au bit près à celles des lecteurs (une unité du dernier bit d'écart sur 9 trames sur 15) : le test de la 6e ne passait que sur la trame choisie.
  - **Cause secondaire, prouvée par le journal.** Une vue était tenue pour « de l'image du dessin », et laissée telle quelle, quand ses axes égalaient ceux du dessin sur la carte. Presque à l'arrêt, les images partagent leurs axes au bit près : avec 0,60 image indiscernable par image et 29 vues, cela donne 18,9 vues laissées et 10,1 changées ; le journal dit 18,3 et 10,7. De même une seule image était gardée par jeu d'axes : sa cascade 0 servait aux vues de toutes les images de mêmes axes.
  - **Petite cause (lecture du code)** : la note qui évitait à une liste de remettre deux fois le même dessin sur la carte ne gardait que 3 bits du centre de la cascade ; deux dessins différents pouvaient passer pour le même.
  - **Correction** (`shadowfreeze.rs` seul, rien dans `draw.rs`) :
    - une vue de dessin est reconnue avec 0,5 à l'arrondi près (1e-6) ;
    - une vue de lecteurs est appariée aux dessins des cascades 0 et 1 qui ont ses axes et ses échelles **et** dont l'écart des centres est celui que donnent ses propres décalages (`paired`). Sur la capture : 9e-6 m au plus pour les dessins de sa propre image (329 couples), 0,018 m au moins pour ceux d'une autre (26 000 couples) ; seuil 2e-4 m. Les images de mêmes axes sont ainsi distinguées ;
    - une cascade lointaine garde les mots du titre seulement quand ce sont ceux qu'on calcule depuis le dessin sur la carte (2e-6 de cellule, échelles à 1e-6 près), quels que soient les axes ; sinon elle est déplacée vers ce dessin ;
    - la note d'une liste porte son numéro et la cellule entière ;
    - garde-fou : une vue de 480 octets aux axes du soleil, liée dans un dessin de l'atlas et toujours pas reconnue, est comptée ; une cascade lointaine dessinée avec une telle vue est tenue pour inconnue (ses lecteurs gardent les mots du titre) au lieu de passer pour le dessin d'avant.
  - **Tests** : `shadowfreeze::tests` (15), sur les octets de la capture : trames 6446 à 6448 (un dessin puis deux repos, avec les vues arrondies : décalages attendus calculés à part), 7478/7479, 7481 ; reconnaissance des 6 vues arrondies ; image de repos dont le dessin a les mêmes axes (laissée telle quelle par la 6e, déplacée ici) ; deux images de mêmes axes et de mêmes échelles distinguées par les décalages ; échelles à une unité du dernier bit ; note d'une liste.
  - **Ligne de journal** : `shadows: far cascades frozen with the atlas (7th), a frame: … (cascade draws' A, with the sun's axes but not recognised B; far drawings put on the card X, unknown ones U) … readers' views whose words are the card's drawings' O, changed P (by … of a cell at most), changed again later E; left: no cascade 0 and 1 draws of their frame F, none agreeing with their offsets G; a far cascade left: … unknown drawing V …; frames the sun's axes do not tell apart S, views paired among them with more than one camera agreeing T`. Attendu : **B, U et V à 0,00** ; **X ≈ 0,67 aussi en roulant** ; F petit (les vues liées avant les ombres de leur image, plus le quart des vues) ; G et T à 0 ; en mouvement O ≈ un tiers des vues traitées et P ≈ deux tiers. S peut ne pas être nul : ce n'est plus un défaut.
  - **Ce qui n'est pas prouvé** : aucun essai en jeu de cette version (le joueur jouait). Les deux causes sont établies sur les données et la correction rejoue les octets de la capture, mais seul le journal d'une séance dira s'il reste autre chose. L'aspect « granuleux » n'a pas de cause établie : une ombre tramée sur toute une façade est ce que donne une profondeur décalée, donc peut-être le même défaut. Restent, par nature du rythme : les ombres de ce qui bouge n'avancent qu'une image sur 3 dans les cascades lointaines.
  - **Si le journal est propre (B, U, V, G à 0, X à 0,67) et que l'écran bascule encore**, la cause est hors du gel (le rythme lui-même : effacement et dessins d'une cellule décidés dans deux listes), et l'idée s'arrête là.
  - Exe : `C:\Dev\essai-gel7\larp.exe` (MD5 `d0e445acdd285e3e1d53e6678368363a`), `shader-replace` identique.
- **Gel7 validé en jeu le 11/12 au soir.** Il devient le choix par défaut du pack v1.1.

### Ligne « Ombres lointaines » du menu F10 (branche `essai-f10-ombres`)

- **Les trois choix, tous en direct** (en cours de partie, sans redémarrer) :
  - **complètes** (`full` dans le fichier) : cascades lointaines dessinées à chaque image, comme larp sans réglage ;
  - **optimisées** (avant le 12/12 : « une image sur trois » ; `one in three` dans le fichier) : `LARP_SHADOW_FAR_EVERY=3` avec le gel 7 (`LARP_SHADOW_FAR_FREEZE=1`) ;
  - **allégées** (`light`) : `LARP_SKIP_SHADOW_MESH=far`, aucun objet mesh dans les 2 cascades lointaines.
- **Défaut** : ce que disent les variables d'environnement au lancement (celles du lanceur), comme avant. Le menu affiche « défaut (optimisées) » si elles valent l'un des trois choix.
- **Où le choix est gardé** : `settings.ini` du jeu (dossier de données de larp, à côté des autres lignes du menu), clé `far_shadows`. **Différence avec les autres lignes** : ailleurs, une variable d'environnement passe avant le fichier. Ici, c'est l'inverse : un choix fait dans le menu passe avant les variables du lanceur, sinon le lanceur l'écraserait à chaque partie. Remettre la ligne sur « défaut » rend la main au lanceur.
- **Comment le changement se fait** (`larp-gpu/src/farshadows.rs`) :
  - les trois lectures « une fois au lancement » (`far_every`, `far_shadow_keep`, `shadowfreeze::first_far`) lisent maintenant le choix de l'image en cours d'enregistrement (`draw::recorded_frame`) ;
  - un choix fait pendant l'image N vaut à partir de N+1 ; les listes de N ou d'avant, traduites plus tard par nos fils (`LARP_DEFER_LISTS`), gardent l'ancien choix. Aucune image ne mêle deux choix (effacement, dessins lointains et gel décidés ensemble) ;
  - chaque changement de ce qui est fait augmente une génération. L'atlas vu sous une génération plus ancienne repart de zéro (`Atlas::under`) : ses cascades lointaines sont dessinées tout de suite. Le gel oublie les dessins « sur la carte », les cellules proches et les vues de lecteurs (`shadowfreeze::renew`) : pendant les images complètes ou allégées, il ne voyait rien, et son état ne disait plus ce que tient l'atlas ;
  - passer du défaut du lanceur à « optimisées » (la même chose) ne change pas la génération : l'atlas garde son rythme ;
  - huit images après un changement, le choix est figé (chemin rapide : lecture d'un seul mot atomique par vue de constantes liée).
- **Tests** (tous verts, `larp-core`, `larp-game`, `larp-hle`, `larp-gpu`) : `farshadows::tests` (6 : le changement vaut à l'image suivante, même chose redemandée sans nouvelle génération, deux changements dans la même image, fin du changement à 8 images, variables du lanceur = choix du menu), `draw::far_every_tests::an_atlas_seen_under_another_choice_starts_anew`, `shadowfreeze::tests::a_new_choice_forgets_the_drawings_of_the_last`, `settings::tests::far_shadows_changes_at_once_and_reads_its_words`. Les tests existants du gel (15) et de l'atlas restent verts.
- **Textes** : `larp/locales/*.json` (11 langues ; le test de `larp-core` exige chaque clé partout). FR : « Ombres lointaines », « complètes », « une image sur trois », « allégées », « défaut (celui du lanceur) ». **Renommé le 12/12** (décision du joueur) : le choix « une image sur trois » s'affiche « optimisées » (EN « optimized » ; DE « optimiert », ES « optimizadas », IT « ottimizzate », PL « zoptymalizowane », PT-BR « otimizadas », RU « оптимизированные », TR « optimize », zh-CN « 优化 », zh-TW « 最佳化 »), en minuscules comme les deux autres ; le texte d'aide suit. La valeur écrite dans `settings.ini` ne change pas (`far_shadows = one in three`) : les fichiers déjà écrits restent lus tels quels.
- **Exe** : `C:\Dev\essai-f10-ombres\larp.exe` (MD5 `f6eb98bf75afe281a7eea39cbbc8e2ee`), `shader-replace` identique à celui de `essai-gel7`.
- **Non essayé en jeu.** À vérifier : passer d'un choix à l'autre en roulant (aucune image noire ni ombre fausse au moment du changement, sinon une seule image), puis la ligne du journal `shadows: far shadows … from frame …`.

### Ombres lointaines, 8e version : la ville (branche `essai-gel8`)

- **Constat (11/12 au soir)** : le gel 7, validé en campagne, clignote de nouveau en ville, par périodes.
- **Données lues** : trois journaux du gel 7 (lignes de 5 s, heures UTC des fichiers) et les vidéos du joueur. Aucune capture d'octets en ville : la seule capture est celle de 14h, en campagne.
  - `larp-20261211-200130.log`, campagne : 52 lignes de jeu, le gel y traite les vues partout.
  - `larp-20261211-201135.log`, entrée en ville : bon jusqu'à 19:18:47, puis le gel décroche.
  - `dred-larp-20261211-205330.log`, ville, 33 min : 328 lignes de jeu, dont 81 bonnes.
- **Ce qui est prouvé** :
  - **Le clignotement est le rythme sans le gel.** Dans les périodes fautives, le rythme continue de laisser les cascades lointaines au repos (0,67 effacement réduit par image, 200 à 1 000 dessins laissés de côté) alors que le gel ne change plus aucune vue de lecteurs : toutes restent « no cascade 0 and 1 draws of their frame ». L'écran montre alors le défaut d'avant le gel (lecteurs sur les cascades de l'image, atlas d'une image plus ancienne). Séance DRED : c'est le cas de 235 lignes sur 247 fautives. Les vidéos du joueur (20:11:55 à 20:15:18 UTC) tombent dans une telle période.
  - **Le gel décroche par paliers**, toujours dans le même ordre, et se rétablit d'un coup (séance DRED) :
    - palier A (55 lignes) : les deux cascades lointaines arrivent encore sur la carte (0,66 par image), mais 160 vues de 480 octets par image (jusqu'à 290), **liées dans des dessins des cellules proches de l'atlas et portant les axes du soleil, ne sont pas reconnues** ; 88 % des vues de lecteurs restent sans leurs cascades 0 et 1 ;
    - palier B (89 lignes) : quelques vues de dessin reconnues par image (2 en médiane, contre 320 quand tout va bien), une seule cascade lointaine sur la carte par tour (0,33), plus aucune vue changée ;
    - palier C (103 lignes) : plus aucune vue de dessin reconnue.
  - Au palier A, c'est donc le **contenu** de vues de cascade qui n'a plus la forme de la capture de campagne (elles sont lues, elles ont les bons axes, et un autre de leurs mots est refusé).
  - **Le compteur du gel 7 se taisait** : « with the sun's axes but not recognised » comparait les axes à ceux de la dernière cascade 0 reconnue. Dès que la cascade 0 elle-même n'est plus reconnue, il compare à des axes vieux de plusieurs secondes et ne compte plus rien (non nul dans 53 lignes sur 55 au palier A, 3 sur 89 au palier B, aucune au palier C). La ligne avait l'air propre alors que le gel ne voyait rien.
  - Ce n'est pas l'usure de la séance : la séance DRED décroche une première fois dès 19:57:36 (une minute), et ses deux grandes bascules (bon → palier A à 20:05, palier C → bon à 20:27) suivent chacune un écran sans jeu (menu ou chargement). Cela ressemble à un changement de lieu, sans que le journal le dise.
- **Ce qui n'est pas prouvé** :
  - **Quels mots diffèrent en ville.** Aucune donnée ne les contient. Hypothèse seulement : une plage de profondeur qui n'est plus centrée sur le centre de la cascade (mot 30 autre que 0,5), par exemple allongée vers le soleil pour les immeubles. Dans la capture, la demi-plage vaut une hauteur fixe divisée par le sinus de la hauteur du soleil, centrée.
  - Aux paliers B et C, le compteur étant muet, on ne sait même pas si les vues sont encore liées comme des blocs de 480 octets en table.
  - Dans le journal de 20h11, après 45 s de palier B, la plupart des lignes (72 sur 100) ne montrent **aucun** dessin de cellule lointaine laissé de côté ni effacement réduit : là, rien n'était au repos, donc pas de clignotement dû au rythme. Ce que le titre dessinait à ce moment n'est pas connu (pendant 90 s il ne lie même aucun bloc de lecteurs de la forme connue).
  - Écarté : les dessins indirects (ils respectent le repos, vérifié par le premier aide) ; l'atlas couleur 384x1536 (cellule 3 redessinée à chaque image avec la vue de l'image : il a des cibles couleur, ni le rythme ni le gel ne le touchent).
- **Correction** (`shadowfreeze.rs`, `draw.rs`). Elle ne repose pas sur l'hypothèse :
  - **Règle de prudence** (`shadowfreeze::sees`, demandée par `Atlas::draws`) : les cellules lointaines d'un atlas ne restent au repos que si, dans les 4 dernières images, une vue de cascade proche a été reconnue dans un dessin vers **cet** atlas et une vue de lecteurs a été traitée en entier, et si rien n'a échoué récemment (vue sans ses cascades 0 et 1, cascade lointaine laissée telle quelle, bloc réécrit par le titre). Sinon l'image est dessinée en entier, comme sans le rythme : les ombres sont celles du titre. Après un échec, 16 images dessinées ; si un nouvel échec arrive peu après la fin d'une telle période, la suivante dure deux fois plus (jusqu'à 512 images) : un endroit où le gel va et vient finit dessiné en continu.
  - **Limite de la règle** : elle répond avec une ou deux images de retard (une vue est traitée à la soumission de sa liste, après la décision de son image). À chaque perte, une ou deux images de repos peuvent donc encore être fausses avant que tout soit redessiné.
  - **Les octets inconnus vont dans le journal ordinaire** (plus besoin de l'exe de diagnostic ni de F7) : une vue de 480 octets liée dans un dessin de l'atlas du soleil et qui n'est pas une vue de cascade est comptée **quels que soient ses axes**, et les premières de chaque sorte sont écrites avec leurs 64 premiers mots et la raison du refus ; de même les premières vues de lecteurs laissées, avec leurs mots et ce qui est gardé des cellules proches. Au plus 4 fois par sorte, à 300 images d'écart.
  - La ligne compte aussi les dessins vers l'atlas, et les tailles des autres blocs de constantes que ces dessins lisent sont dites une fois : si les vues de cascade passent par un autre chemin, le journal le montrera (des dessins, et aucune vue).
  - Une cellule lointaine dessinée avec une vue non reconnue est tenue pour inconnue quels que soient ses axes (le gel 7 ne le faisait qu'avec les axes du soleil : sinon l'ancien dessin restait « sur la carte »).
  - **Forme de l'hypothèse, sous preuve** : une vue dont le mot 30 n'est pas 0,5 (entre 0 et 1) est prise avec sa propre constante à la place de 0,5. Pour les cascades proches, c'est l'appariement par les décalages qui tranche (une mauvaise forme ne s'apparie pas). Pour une cascade lointaine, elle ne déplace aucune vue tant que 6 cascades de vues n'ont pas montré, sur leurs propres mots, que le calcul tombe juste à 2e-6 de cellule ; en attendant, la règle de prudence dessine. Si l'hypothèse est fausse, rien ne change à l'écran et le journal donne les mots.
- **Coût de la règle** : le gain du rythme perdu pendant les images dessinées en entier, soit ce que vaut `GTX10_OMBRES=far` (mesuré les 10 et 11/12 : +5 % à 0.58, 18,8 → 19,8 img/s ; +2 à 5 % à 0.4). **Non mesuré en jeu** (jeu jamais lancé pour cette version). Estimation sur le journal de campagne : des échecs isolés dans 9 lignes sur 52, donc au plus un quart des images de repos redessinées, moins de 1,5 % d'img/s. En ville, tant que le gel ne reconnaît rien : les img/s des ombres complètes. La ligne du rythme donne la part réelle.
- **Tests** (tous verts : `larp-gpu` 531, `larp-core` 33, `larp-game` 64, `larp-hle` 319) : `shadowfreeze::tests` passe de 16 à 24, `draw::far_every_tests` de 5 à 6.
  - Cas « ville » : `the_far_cells_rest_only_where_the_frames_are_known` (les trois paliers : plus aucune cascade, cascade proche vue mais vues laissées, retour), `far_cells_do_not_rest_where_the_freeze_does_not_know_the_frames` (l'atlas est dessiné à chaque image, puis reprend son rythme), `where_it_goes_wrong_again_soon_the_far_cells_are_drawn_longer`, `the_suns_axes_are_the_last_near_cells` (le compteur muet).
  - Journal : `a_view_that_is_not_a_cascades_says_why`, `what_is_not_known_is_said_a_few_times`, `other_views_sizes_are_said_once`, `the_suns_atlas_form`.
  - Hypothèse : `a_depth_range_not_centred_is_taken_with_its_own_constant`, sur les trames 6446 et 6447 de la capture avec la constante déplacée (appariement, preuve, suivi du dessin ; et constante fausse : ni appariement ni preuve).
  - Sur données réelles, seule la capture de campagne existe : les tests du gel 7 la rejouent toujours à l'identique. La correction pour la ville n'a pas pu être rejouée sur des octets de ville.
- **Lignes de journal** :
  - `shadows: far cascades drawn one frame in 3: … ; X frames a frame that would rest drawn whole, the freeze not knowing them` : X = part des images dessinées en entier par prudence (1 quand toutes le sont). Attendu : proche de 0 en campagne ; proche de 1 en ville tant que le gel ne reconnaît pas les vues.
  - `shadows: far cascades frozen with the atlas (8th), a frame: draws to the cells of an atlas of the sun's form D; views bound of 480 bytes A (cascade draws' B, of them with a depth range not centred B2; in the sun's atlas but not a cascade's U, of them with the sun's axes U2; …` : en ville, **U** dit combien de vues sont refusées, B2 si l'hypothèse est la bonne ; D grand avec B et U nuls : les vues passent par un autre chemin.
  - `shadows: far cascades frozen with the atlas (8th), not known (frame N): …` : **les mots des vues inconnues**. Ce sont ces lignes qui donneront la cause en ville.
  - `… (8th): far drawings whose depth range is not centred are what the readers' views of their frame look up …` : l'hypothèse est prouvée par le jeu lui-même, le gel la suit à partir de là.
- **Exe** : `C:\Dev\essai-gel8\larp.exe` (MD5 `02cc6dfbbf063659f76ad81524bdeaf0`), `shader-replace` identique à celui de `essai-f10-ombres`. Rien d'installé, jeu jamais lancé.
- **À essayer** :
  - en ville, là où le gel 7 clignotait : plus de clignotement continu (au pire une ou deux images fausses quand le gel perd pied, de plus en plus rarement), img/s des ombres complètes tant que X est proche de 1 ; garder le journal, les lignes `not known` servent à la 9e version, qui rendra le gain en ville ;
  - en campagne : comme le gel 7, X proche de 0.

### Ombres fines plus loin : agrandir la cascade 2 ? (12/12, branche `essai-ombres-zone`)

- **Constat** : en roulant, cascades de 12 / 27 / 81 / 266 m ; les ombres des petits objets (poteaux, barrières) s'arrêtent à 50-60 m, au bout de la cascade 2. La cascade 3 est dessinée, mais sans eux. Écartés avant : le biais (`farbias=`, branche `essai-ombres-biais`), le gel (« Ombres lointaines : complètes »), la distance de détail, les ombres écran, le seuil des petits objets. Idée testée ici : agrandir la cascade 2 à 100-120 m, à la fois pour le dessin et pour les lecteurs.
- **Données** : relecture de la capture du 11/12 (trames 6445 à 7537, `frame-N-ops.txt` et `frame-N-bytes.txt`, campagne, à l'arrêt). Rien de lancé.
- **Établi, le dessin** : chaque cellule de l'atlas a sa propre vue de 480 octets (`s1+16`), écrite par le processeur dans le tas graphique du jeu. Disposition complète : mots 0-15 la rotation du soleil (ligne 3 = 0 0 0 1), 16-31 la projection (2s en 16 et 21, −s en profondeur en 26, (−0, −0, 0,5, 1) en 28-31), 32-47 la rotation transposée, 48-51 le centre C de la cascade dans le monde, 52-54 O − C avec O une origine du monde arrondie (2272, 5536, 0 dans la capture), 56-71 la rotation, 72-87 l'identité, **88-103 le produit rotation × projection** (colonne 0 = x, 1 = y, 2 = profondeur ; vérifié au chiffre près), 104-119 la rotation. La vue de la caméra a la même disposition.
- **Établi, le tri des objets** : **c'est le jeu, sur le processeur, qui fait la liste de chaque cascade.**
  - Trame 6446 : 315 / 676 / 1 211 / 209 dessins dans les cellules 0 à 3, **36 / 41 / 42 / 7 programmes** différents, 156 / 349 / 645 / 56 blocs d'objet (`s1+0`) différents, peu partagés d'une cellule à l'autre. Trames 7478 et 7481 : 3 programmes seulement dans la cellule 3 (40 dessins), 18 à 21 dans la 2. Des familles entières d'objets ne sont jamais envoyées à la cascade 3 : le jeu les laisse au lancer de rayons, que larp fait rater sur GTX 10 (`LARP_RT_MISS=1`).
  - Aucun programme commun entre la vue de la caméra et les cellules : les ombres ont leurs propres programmes (profondeur seule).
  - Une partie des dessins (501 sur 1 211 dans la cellule 2, 17 dans la 3) prend son nombre de groupes sur la carte : avant chaque cellule, `9146291b38ea9ce1` efface un tampon d'arguments de 32 Ko, puis `764ca63daec9c616` et `87bf9e3f2bf2f052` le remplissent à partir d'une liste du processeur (456 octets) et d'un **bloc de tri de 288 octets propre à la cascade**, posé 0x5c0 octets après sa vue de 480 : demi-largeurs 2,15 / 7,76 / 32,5 / 111,8 m (mots 0-1), plage de profondeur ±58 / ±116 / ±150 / ±231 m (mots 2-3, 13-14), axes du soleil multipliés par les demi-largeurs (mots 4-12), cinq plans (mots 40-59, sans doute ceux de la caméra), puis des constantes identiques pour les 4 cascades (1,5 0,95 0,45 0,0125 0,004 0,035… : seuils de taille ? hypothèse). Mais le nombre de ces dessins par cellule (98 / 238 / 501 / 17) est décidé par le processeur.
  - Un seul tri d'instances pour le soleil par image (`17af15c4015cb4b6`, `55679a0547649d0b`, `89d08e561897d4e5`, comme pour la caméra), avec une vue de 480 octets centrée sur la cascade 2, ~61 m de côté, profondeur étirée vers le soleil (mot 30 = 0,97).
- **Conclusion : pas faisable proprement, rien d'écrit dans le code.** Réécrire la cascade 2 plus grande (vue de dessin : mots 16, 21 et colonnes x, y de 88-103 ; lecteurs : mots 36-37 et 52-53 + 4i ; bloc de tri ; vue de tri du soleil) donnerait un dessin cohérent, mais la couronne gagnée (60 à 120 m) ne contiendrait que ce que le jeu a déjà listé pour la cascade d'origine. Les lecteurs y prendraient la cascade 2 au lieu de la 3 : **les ombres des immeubles et gros objets disparaîtraient entre 60 et 120 m**, et les poteaux n'y viendraient que si leurs lots, triés sur la carte, étaient déjà dans la liste. Probabilité d'un gain sans perte : faible (≈ 10 %).
- **Pistes, de la plus prometteuse à la plus chère** :
  1. **Trouver dans la mémoire du jeu les paramètres d'où il tire ses cascades** (distances de coupure, portée), et les changer en direct : le jeu ferait alors lui-même la liste des objets et toutes les constantes (dessin, tri, lecteurs) d'une cascade 2 plus grande, cohérentes par construction. Coût : un outil de recherche en direct dans la mémoire du jeu (clé d'`ambient-live.txt` : chercher des nombres dans une plage, garder ceux qui suivent les largeurs des cascades, puis les écrire), une demi-journée ; puis une séance de jeu d'une heure. Chance de les trouver : moyenne (ils peuvent être des constantes du code et non des données).
  2. Test bon marché, chance faible : `rt_directional_shadows` (champ 0x588) à une valeur hors de low…ultra au démarrage, pour voir si le jeu remet les petits objets dans la cascade 3 quand il ne compte plus sur les rayons. Une petite option de larp et un lancement. Un titre Xbox Series a toujours les rayons : il n'a sans doute pas d'autre chemin.
  3. Redessiner dans la cascade 3 les petits objets vus par la caméra : programmes de la caméra à recompiler en profondeur seule, arguments indirects réécrits à chaque passe, ordre des listes à respecter. Plusieurs jours, risqué.

### Shaders fp16

- **Les deux interrupteurs entrent dans la clé du cache** (`larp_shader::SWITCHES`).
  - Chaque combinaison a donc sa propre traduction.
  - Tout coupé, la traduction est identique octet pour octet : le pilote ne recompile aucune pipeline (voir « Effet sur le cache » plus haut). Il y aura seulement la retraduction d'environ 7 min au premier lancement, comme pour tout nouvel exe.
- **Comptes hors du jeu** (`compter-passes`, 19 072 programmes, vagues de 32, `LARP_RT_MISS=1`, comme plus haut) :

  | Réglage | Programmes changés | Octets des programmes changés | Pipelines touchées (sur 88 890) |
  |---|---|---|---|
  | aucun | **0** (identique octet pour octet à `corpus-shaders\base.txt`, l'exe de `shaders`) | — | 0 |
  | `LARP_SHADER_F16_RNE=1` | 5 949 | −1,9 % | 15 498 |
  | `LARP_SHADER_F16_RTZ=1` | 3 501 | −1,5 % | 10 240 |

  Les listes sont dans `C:\Dev\corpus-shaders\essai-1112\`. Aucune traduction ne tombe en erreur. Une précompilation avec l'un ou l'autre prendrait environ 10 à 15 min.
- **Tests** : `larp-shader` 72 réussis et 4 ignorés, avec et sans `--features host`, hors tests sur la carte. `larp-gpu` : 494 réussis et 32 ignorés.
- **Pas encore fait** :
  - les tests fp16 sur la carte (`cargo test -p larp-shader --features host -- f16`, jeu fermé). Un essai, lancé par erreur pendant que le jeu tournait, a échoué : à refaire jeu fermé avant d'activer un interrupteur ;
  - la validation DXIL. Le `dxil.dll` du SDK Windows plante au chargement, et celui de `C:\Dev\outils\dxc` vient d'un téléchargement.
- **Validation** : ni l'une ni l'autre n'a jamais tourné en jeu. #3825 est validée en amont sur RADV, #5343 sur NVIDIA. Un défaut d'image (couleurs, halos, brouillard) les désigne.

### Écarté

- **#3458 (constantes à la racine, avec le correctif du relecteur)** : c'est une réécriture lourde.
  - Elle n'a pas d'interrupteur en amont.
  - Elle change environ 1 200 lignes, plus 900 pour le correctif, dans les chemins de liaison les plus chauds (`draw.rs`, `pipeline/host.rs`, `host.rs`).
  - Elle fait passer le format du cache de v2 à v3, et demande une traduction à part pour les shaders de remplacement.
  - Sur notre base, 6 morceaux ne s'appliquent qu'approximativement, et un mainteneur posait encore des questions de validation le 11/12.
  - À reprendre sur une branche à part, une fois fusionnée en amont.
- **#1512** : même idée que #5343, déjà reprise.
- **#936 (regroupement des petites écritures du tas alimenté)** :
  - 3 morceaux sur 8 sont refusés, dans `Feed::queue`, `take_for_send` et `send`, les fonctions mêmes que notre reprise de #3859 (`LARP_OPT_FEED_UNLOCKED`, −7 % mesuré la nuit) a modifiées ;
  - et elle est active par défaut (`LARP_HEAP_COALESCE=0` pour la couper) : c'est un changement de performance, pas un correctif.

## Lossless Scaling (génération d'images sur une 2e carte)

Profil qui marche : LSFG 3, adaptatif 30, flow scale 100, capture DXGI, génération sur la 2e carte. À 15–22 img/s de base, les mouvements rapides de caméra déforment (il faut 30–40 vraies images/s pour bien faire). Essais possibles : Queue target 1, ou X2 fixe.

## Telephone vide de jour (corrigé 9/12)

- Build diag, telephone ouvert (contacts), dump de toutes les cibles : l'interface du telephone est bien dessinee dans sa cible 512x1024 sRGB (f29) : heure, icones, "Rappels". Le dessin de l'UI marche.
- L'ecran du telephone dans le monde reste uniforme (albedo 0c0408, aucune trace d'UI dans la couleur HDR 768x432) : la texture est mal lue ou trop faible a l'ecran.
- Exposition de jour lue dans la cible 1x1 : 0.00036 (log2 -11.45). Piste : l'emissif de l'ecran n'est pas compense par l'exposition (visible la nuit seulement). Relecture CPU de l'exposition saine (copyback : 1 Map/image, copies arrivees).
- Suite : meme dump la nuit (jeu relance 00:09 dans le dossier de test, save a 13h22, nuit dans ~13 min) et comparer ; si l'UI apparait la nuit, chercher d'ou vient le multiplicateur d'emissif.
- Crash titre (larp-image+0x53e16e8, lecture 0xffffffff00000009) 4 min apres le dump, meme famille que les precedents.

### Suite (9/12, nuit puis lever du jour)
- Ce n'est pas un écran noir : l'UI est dessinée mais trop faible de jour, sous le reflet du ciel sur la vitre. Elle s'efface progressivement au lever du jour (vu par le joueur, 7 h en jeu).
- `raymiss=0` change le voile gris (c'est le reflet). `ambient=0` rend l'UI un peu plus lisible. `most`, `evsoft` et `specular` n'y font rien.
- La texture de l'UI (512x1024 f29) n'est lisible que pendant quelques draws G-buffer. Le seul propre au téléphone ouvert vu le 9/12 est le pixel `90487027c0920b4c`, qui ne tourne que ~2 s à l'ouverture. Rien de l'UI dans le G-buffer en fin d'image, jour comme nuit.
- Les essais `skip=` en direct ne prouvent rien (image figée, voir CLAUDE.md).
- Piste « constantes périmées NVIDIA » (USER_ZERO) : compilée, pas testée, **écartée** (la cause était 909d, plus bas). Peu probable vu la baisse progressive avec le jour ; elle force aussi à recompiler tout le cache de pipelines. Le code est gardé comme trace dans la branche `piste-user-zero`, à ne pas fusionner.
- À faire : trouver le programme qui lit l'UI (accès par le tas, absent des tables). Pour ça, enregistrer les draws de la fenêtre où l'UI est lisible (`LARP_RECORD`, F8) et comparer jour et nuit.

### Cause et correctif (9/12)
- Le programme de l'écran est le pixel `909d7b7af414d9e0` (PS_DeferredTextured, mesh `5cbcffe7dfa18da4`), dessiné en « corner » (meshemu, ExecuteIndirect) juste après le corps du téléphone (`68cf7088c42fc83f`, qui n'écrit que l'albédo noir de l'écran). En build diag, les draws corner n'apparaissent ni dans `frame-N-ops.txt` ni dans l'enregistreur : d'où les fausses pistes (68cf, compute matériau).
- Cause : 909d écrit dans le G-buffer (mrt5) un émissif = couleur de l'UI × 1/L. 1/L est le 2e dword du buffer lux de `3fe821a8916a4564` ([L, 1/L, 8, 1/8], L plafonné à 256). L'éclairage remultiplie par L, donc à l'écran l'UI ne vaut plus que sa couleur × l'exposition. À midi l'exposition est 1,97e-4 contre 0,205 le soir : l'UI est ~1000 fois plus sombre et noyée sous le reflet du ciel.
- Correctif dans `by_hash/code.rs` : 3 entrées `Code` pour 909d (len 7040, fnv 0x9d88_3fda_e7bb_eed0). Elles prennent max(1/L, L^1,5/512) au lieu de 1/L dans les deux chemins (0x1638, et 0x172c/0x176c). L^1,5 est calculé sur les bits du flottant : b + b/2 moins 0x24400000. Rien ne change jusqu'à L ≈ 12 (soir, nuit). À L = 256 le facteur vaut 8 au lieu de 1/256 : l'écran doit être environ 2 fois plus lumineux que le soir (l'exposition baisse à peu près en L^-2,2 entre les deux mesures). Les entrées 68cf (plancher 0,1) sont retirées : c'était le mauvais programme.
- Vérifié en jeu avec une première version, max(1/L, L/128), en diag puis en release (dossier de test à part) :
  - midi (save 02:15, 12 h 55) : écran lisible ; émissif mesuré 0,286 contre 0,00056 avant ;
  - matin (8 h) : lisible ;
  - soir (save 01:41, 18 h 49) : inchangé (0,0137).
- Version L^1,5 (celle du dépôt) testée en jeu par le joueur le 9/12 : écran lisible de jour.
- Méthode de mesure fiable : `skip=` en direct, puis lecture chiffrée de l'entrée émissive du composite (`f0c91b4d2578f5bf`, t0+158) avec `LARP_RECORD`. Sauter 909d met l'émissif à 0. Méthode complète : `DIAGNOSTIC.md`.
- À faire :
  - Vérifier d'autres écrans (télé, ordinateur) s'ils utilisent ce programme : ils seraient eux aussi plus lumineux de jour.
  - Faire apparaître les draws corner dans les dumps et l'enregistreur diag. Un patch d'essai existe hors dépôt (draw.rs) ; il n'est pas reporté.
