# Méthode de travail (pour Claude Code)

Ce dépôt est un pack pour larp (traducteur qui fait tourner le jeu sur PC) visant les cartes **GTX 10 (Pascal)**. Le joueur décrit ce qu'il voit en jeu ; on cherche la cause, on mesure, on corrige sans casser ce qui marche.

## Disposition

- `larp/` : sources de larp. Le commit « larp … d'origine » = amont intact (sa version est dans le message), le suivant = patch GTX10. Le code qu'on touche le plus : `crates/larp-gpu/src/ambient.rs` (lumière de substitution, HLSL dans la constante `SOURCE`), `planes.rs` (exposition), `meshemu.rs`, `draw.rs`, `pipeline.rs` (skips).
- `meshemu/` : patch mesh shaders (d3d12.dll), intact.
- `jeu/` : ce qui va dans le dossier Larp du joueur (lanceur, clavier, réglages).
- `outils/` : compilation, banc, captures, touches, relance, scan d'infos personnelles.
- `docs/` : `REGLAGES.md` (clés de `ambient-live.txt`), `NOTES.md` (mesures, défauts connus), `COMPILER.md`, `DIAGNOSTIC.md` (trouver et corriger un shader du jeu).

## Règles

- **Ne jamais modifier les fichiers du jeu** ni ses sauvegardes. Rien du jeu dans le dépôt : pas de pipelines, pas de `meshemu\cache` ni `dump`, pas de logs.
- **Rien de personnel** dans ce qui est publié : lancer `outils\scan-perso.ps1` (et `-Binaires` sur `paquet\`) avant chaque commit ou release. Commits avec l'adresse `noreply` de GitHub.
- Ne pas toucher aux pilotes, à l'alimentation du GPU, aux écrans.
- Prévenir le joueur avant de fermer ou relancer le jeu ; il peut être en train de jouer.
- Toujours remettre les réglages du joueur après un essai (le banc le fait seul).
- Montrer les vraies sorties et mesures ; dire quand un essai ne prouve rien.

## Boucle de travail

1. **Voir** : `outils\capture.ps1` (écran) puis lire l'image. Le jeu doit être au premier plan.
2. **Régler en direct** d'abord : `ambient-live.txt` est relu en 0,5 s, le log confirme (`updated live`). Clés : `docs/REGLAGES.md`.
3. **Mesurer en A/B** : `outils\banc.ps1 -Configs '','cle=valeur','' -Zones @{...}` sur une **vue fixe** :
   - au chargement le personnage est souvent assis (vue immobile) ;
   - viser (clic droit / touche de visée) fige la caméra ;
   - après ~30 s sans entrée le jeu passe en **caméra d'inactivité** (bandes noires) : taper une touche ;
   - répéter la référence au début et à la fin (l'accumulation du jeu dérive de plusieurs secondes) ;
   - si le joueur bouge pendant le banc, les chiffres ne valent rien : regarder les captures.
4. **Coder** si aucun réglage ne suffit : modifier `ambient.rs` etc., `outils\valider-shaders.ps1` (HLSL en secondes), `outils\compiler-larp.ps1 -Cpu native` pour un essai local, copier l'exe dans le dossier Larp **jeu fermé**, relancer (`outils\relancer.ps1`), Entrée au sélecteur de profil (`outils\touches.ps1 -Seq 'd:0D,w:300,u:0D'`).
   Si le défaut vient d'un programme du jeu (aucun réglage n'y fait rien) : `docs/DIAGNOSTIC.md` (build diag, dumps, enregistreur, désassemblage, entrée `by_hash`).
5. **Ajouter un réglage live** plutôt qu'une constante : cellule `AtomicU32` + clé dans `watch_live`, défaut neutre (0 = coupé), mot de plus dans le cbuffer `Set` (`WORDS` et `num32BitConstants`).
6. **Faire valider par le joueur** dans les situations qui comptent : jour/nuit, dedans/dehors, en roulant, l'eau.
7. Noter la mesure et la décision dans `docs/NOTES.md` ; committer.

## Pièges connus

- `skip=` en direct **gèle** le tampon du programme sauté : l'image ne change pas, ça ne prouve rien. Tester un skip en le mettant dans `ambient-live.txt` **avant** de lancer. Exception : une cible effacée à chaque image (G-buffer) qui tombe à 0 en direct, c'est une preuve.
- Les draws « corner » de meshemu n'apparaissent ni dans `frame-N-ops.txt` ni dans l'enregistreur diag.
- F10 relâche la capture souris de larp : `F6` après le menu. Chaque option F10 « (reset) » fait monter la VRAM : relancer après ~10.
- `ambient` au-delà de ~8 s'emballe (jaune/rose) : casser la boucle par `ambient=0` 4 s.
- Le log est verrouillé pendant que larp tourne : `Get-Content -Tail`, pas `ReadAllText`. Ses lignes sont coupées : les joindre avant une regex.
- PowerShell : les noms de variables ignorent la casse (`$zone` écrase `$Zone`).
- L'heure du jeu avance entre deux lancements (la sauvegarde auto) : comparer des captures prises dans la même session.
- Clé du cache de shaders = sources de larp-shader + version + certaines variables (`LARP_RT_MISS`, `LARP_NAN_SCRUB`…) : les changer = 30 min à 2 h de recompilation des pipelines. `ambient.rs` n'y entre pas (compilé au lancement).
