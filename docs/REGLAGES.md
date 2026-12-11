# Réglages en direct : `ambient-live.txt`

larp relit `ambient-live.txt` (dans le dossier Larp) environ toutes les 0,5 s quand il change : on règle la lumière **sans relancer le jeu**. Le fichier est aussi lu au lancement. Une ligne `clé=valeur` par réglage ; le log de larp confirme chaque changement (`updated live`).

Valeurs du pack (`jeu/ambient-live-defaut.txt`), validées sur une GTX 1080 de jour comme de nuit, dedans comme dehors :

```
ambient=6
neutral=2
chroma=1
raymiss=1
specular=0.4
replaced=0
self=0.8
hue=1.6
calm=0.7
knee=0
evsoft=1
most=12
night=0.05
```

## Lumière indirecte de substitution

Sans ray tracing matériel, la lumière indirecte du jeu laisse les intérieurs presque noirs. larp estime la lumière à partir de l'image elle-même et la mêle à celle du jeu.

| Clé | Pack | Effet |
|---|---|---|
| `ambient` | 6 | Niveau de l'estimation. 0 = coupé. **Au-delà de ~8 la boucle s'emballe** (image jaune ou rose qui reste) : mettre `ambient=0` 4 s puis remettre. |
| `self` | 0.8 | Part de sa propre lumière que l'estimation retire à l'image suivante (anti-emballement). Sous 0.5 : emballement jaune sous les lampes. |
| `hue` | 1.6 | Aucun canal au-dessus de 1,6 × la luminance : pas de dérive de couleur. |
| `calm` | 0.7 | Lissage dans le temps de l'estimation (0 = image par image). |
| `chroma` | 1 | Efface les valeurs vert acide / cyan laissées par des sondes non construites. |
| `most` | 12 | Plafond de la lumière du jeu, en multiples de l'estimation. Plus bas : intérieurs plus sombres de jour, mais bas d'écran et vue plongeante noirs dehors (4 était trop bas). |
| `least` | (1) | Plancher, en multiples de l'estimation. 0 ou absent = 1. |
| `knee` | 0 | N'abaisse le plancher que dans les scènes claires. Si l'éclairage dehors varie de jour en roulant : essayer `knee=0.3`. |
| `night` | 0.05 | Plancher absolu, légèrement bleuté (clair de lune), indépendant de l'écran : les coins sans lampe la nuit ne sont plus noirs. 0.01 = rien ; 0.1 = nettement plus clair ; 1 et plus = la nuit devient un jour gris. Sans effet de jour. |
| `neutral` | 2 | Remplacement neutre des sondes (inactif dans cette version ; gardé tel quel). |

## Reflets

| Clé | Pack | Effet |
|---|---|---|
| `specular` | 0.4 | Part de l'estimation de la pièce donnée aux rayons de reflet qui ratent. 1 = sols mouillés / paillettes ; 0 = coupé. |
| `raymiss` | 1 | Garde le programme du jeu pour les rayons de reflet qui ratent. 0 = coupé : plaques orange « braises » après un mouvement de caméra. |
| `replaced` | 0 | Saute ce programme quand l'estimation le remplace (gain mesuré nul). |

## Image

| Clé | Pack | Effet |
|---|---|---|
| `evsoft` | 1 | Exposition (F10 > Image > Exposition) à épaule douce : le sombre prend tout le gain, le blanc ne brûle plus. 0 = ancien EV qui coupe. |

## Essais repris de VODKA (branche `vodka`)

Voir `NOTES.md`, « Reprises de VODKA ». Une clé retirée du fichier garde sa dernière valeur : la remettre à son défaut plutôt que l’effacer.

| Clé | Défaut | Effet |
|---|---|---|
| `fencewait` | 1 | Le jeu dort au lieu de tourner en boucle quand il attend la carte. 0 = sa propre attente. |
| `byteviews` | 1 | Une liste réutilise la vue faite pour un même enregistrement. 0 = une vue à chaque fois. |
| `xmalead` | 60 | Son : millisecondes décodées d'avance par voix XMA. 0 = coupé. |
| `xmahold` | 50 | Son : millisecondes pendant lesquelles une voix à sec garde son décodeur. 0 = coupé. |
| `xmaprio` | 2 | Son : priorité du fil du décodeur XMA, de -2 à 2 (2 = la plus haute ; 1 = l'ancien réglage). |
| `xmapool` | 1 | Son : les tampons d'une voix XMA arrêtée servent à la suivante. 0 = refaits à chaque fois. |

Au lancement seulement (`config-gtx10.cmd` ou `campagne.ps1`) : `LARP_DEFER_LISTS` (0 par défaut ; `1` ou `auto` : listes traduites par des fils de larp), `LARP_AUDIO_ASYNC` (actif ; `0` : Opus et réverbération de nouveau sur le fil son du jeu), `LARP_DENORMALS` (`keep` : dénormaux laissés tels quels).

Ombres lointaines du soleil, au lancement (`config-gtx10.cmd`, vide = coupé) : `GTX10_OMBRES_RYTHME=2` (ou `3`) redessine les cascades lointaines une image sur 2 (ou 3) ; entre deux, rien n'y est dessiné ni effacé et l'ombre de l'image d'avant reste. `3,keep=1` : à partir de la 2e cascade (2 par défaut). Le lanceur la passe en `LARP_SHADOW_FAR_EVERY`. Se combine avec `GTX10_OMBRES=far`. Le journal dit ce qui est laissé : ligne `shadows: far cascades drawn one frame in N`.

## Diagnostic

| Clé | Effet |
|---|---|
| `skip=<hash>,<hash>` | Saute des programmes du jeu (hash de `logs\shader-names.txt`). ⚠ En direct, le tampon du programme sauté **garde sa dernière image** : un effet vu ou non vu ne prouve rien. Pour un vrai test, mettre la ligne **avant** de lancer le jeu (le fichier est lu au démarrage). |
| `keep=1` | Garde engagée la mémoire rendue (gain mesuré nul). |
