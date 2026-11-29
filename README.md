# Builder's Wand pour Horizon

Mod en Rust pour Horizon (Minecraft 26.3 réécrit en Rust) qui retrouve les baguettes de Better Builder's Wands : un clic
droit prolonge la surface visée d'une couche de blocs, un clic gauche la retire. Cinq baguettes (pierre, fer, diamant,
netherite, incassable), sept modes de verrouillage, un aperçu des blocs posés et cassés, une annulation. Réécrit à
partir du comportement, sans code de l'original.

**État :** le projet est monté (manifeste, outils, jeu de test) et les cinq baguettes existent comme objets (durabilité,
enchantement, recettes, textures, noms) ; elles ne font encore rien au clic. Le reste vient avec les tâches suivantes du
plan (`docs/superpowers/plans/2026-11-27-builderswand.md`).

**Recette :** pour les cinq baguettes, `["  X", " | ", "| R"]` avec `|` = bâton et `R` = poudre de redstone ; `X` est le
matériau de la baguette. La diagonale d'origine seule (sans la redstone) est celle des lances de vanilla 26.3, qui
l'emportaient à l'établi : la redstone évite le conflit (décision du joueur).

## Fonctionnement

Même organisation qu'Ultimine : `mod/` (`horizon-mod.toml` avec `[native]`, `Cargo.toml`, `src/`), API publique
d'Horizon seulement, sans mixin.

| Fichier | Rôle |
|---|---|
| `mod/src/engine.rs` | Le moteur : couches, modes, paiement, annulation. Rien du jeu : il se teste seul (`tests/engine`). |
| `mod/src/lib.rs` | `BuilderWand`, qui implémente `mod_api::Hooks`, et la macro `diag!` (sortie d'erreur du jeu). |
| `mod/data/builderswand/` | Les cinq objets (`horizon/item/`, un bâton qui change de composants) et leurs recettes. |
| `mod/data/minecraft/tags/item/enchantable/durability.json` | Les quatre baguettes usables prennent Solidité et Raccommodage. |
| `mod/assets/builderswand/` | Textures, modèles, définitions d'objets et langues (`fr_fr`, `en_us`, touches comprises). |

Le même code se construit en mod natif ou en WebAssembly. Pour le wasm, il n'utilise pas `std::time` : les délais se
comptent en ticks.

## Barrières, vitres et murets

La baguette pose et casse aussi les barrières, les vitres, les barreaux et les murets, parce que leurs connexions sont
exactement celles d'une pose à la main (`CONNECTED_ENABLED = true` dans `engine.rs`). Le mod calcule l'état de chaque case
juste avant de l'écrire, comme `getStateForPlacement` de vanilla, d'après ses quatre voisins (face pleine, barrière de la
même sorte, portillon de bout, vitre, muret) et, pour un muret, le bloc du dessus (hauteur des côtés, poteau) ; le jeu
met ensuite à jour les voisins, comme à la main. Le moteur (`connections`) est testé sur des valeurs relevées dans le jeu
de test pour des poses à la main ; les scénarios `place_fence_*` et `break_fence_undo` de `tools/e2e.py` posent, cassent
et annulent la même rangée, couche ou carré à la main et à la baguette, et comparent chaque case.

Les limites :
- seuls les blocs de vanilla (`minecraft:`) : un bloc d'un autre mod peut avoir d'autres règles de connexion, il est
  refusé ;
- si le jeu ne dit pas un voisin (un chunk pas chargé au bord de la couche), la case n'est pas posée et son paiement est
  rendu : vanilla chargerait le chunk, l'API ne le permet pas ;
- les règles d'exclusion de vanilla (feuilles, citrouilles, pastèque, barrière invisible, shulkers) sont recopiées, l'API
  ne les donne pas. Une version du jeu qui en ajouterait une demande de relancer les scénarios.

## Construire

Il faut `cargo-horizon-mod` (`~/.local/bin`, voir le README d'Ultimine) et le Rust du launcher
(`~/.local/share/horizon-launcher/rust/1.99.1-x86_64-unknown-linux-gnu/bin` dans le `PATH`).

**Le SDK.** Le mod vise le SDK de la nightly du 19 novembre 2026 (`f00125f`, `[native]` de `mod/horizon-mod.toml`), le
seul disponible : les releases GitHub d'Horizon ne répondent plus, donc celui de la nightly du 22 (`f1bb66f`, la version
du joueur) ne se télécharge pas. Le jeu `f1bb66f` charge pourtant les mods construits avec le SDK `f00125f` (Ultimine,
TreeAssist, Upcycle). Avant le premier build, on copie le SDK en cache d'Ultimine dans `mod/.horizon` (ignoré par git) :

```
cp -a ~/Documents/Claude/horizon-ultimine/target/check/.horizon mod/.horizon
```

Les deux scripts le recopient dans leur dossier de travail (`target/check/`, `target/hmod/`) s'il n'y est pas déjà.

- **Vérifier**, sans rien exécuter : `tools/check.sh` (`cargo check` pour l'hôte et pour wasm32, les règles du format, ce
  que le mod utilise de l'API).
- **En `.hmod` :** `tools/hmod.sh` écrit `dist/builderswand.hmod`. On le glisse sur la fenêtre du launcher, ou on le copie
  dans `horizon-mods/` de l'instance.
- `cargo-horizon-mod fits` ne marche pas non plus sans téléchargement : la preuve que le mod convient à `f1bb66f` est le
  scénario `mod_loaded` ci-dessous.

## Tests

- **Moteur :** `cargo test --manifest-path tests/engine/Cargo.toml`, avec le Rust du launcher.
- **En jeu :** `tools/test_instance.sh play`, puis `python3 tools/e2e.py [scénarios]`, puis `tools/test_instance.sh stop`,
  avec `E2E_HOME` sur un dossier temporaire (par exemple `E2E_HOME=$PWD/target/e2e`). Le jeu de test est une copie de
  `nightly-2026-11-22-f1bb66f` dans `E2E_HOME`, avec `dist/builderswand.hmod` : la fenêtre reste cachée, et ni le launcher
  ni les données du joueur ne sont touchés. `E2E_ULTIMINE=<ultimine.hmod>` charge aussi Ultimine. Chaque scénario réussi
  écrit `nom ok` ; `mod_loaded` vérifie que le jeu a chargé `builderswand`, sans panique. `wands_exist` vérifie les cinq
  objets (pile de 1, durabilité, enchantement, pas de combustion au four, recettes, fabrication de la baguette en pierre).
