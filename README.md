# Builder's Wand pour Horizon

Mod en Rust pour Horizon (Minecraft 26.3 réécrit en Rust) qui retrouve les baguettes de Better Builder's Wands : un clic
droit prolonge la surface visée d'une couche de blocs, un clic gauche la retire. Cinq baguettes (pierre, fer, diamant,
netherite, incassable), sept modes de verrouillage, un aperçu des blocs posés et cassés, une annulation. Réécrit à
partir du comportement, sans code de l'original.

La conception complète est dans `docs/superpowers/specs/2026-11-27-builderswand-design.md`, le plan dans
`docs/superpowers/plans/2026-11-27-builderswand.md`.

**État :** fait, pas encore installé : l'installation dans le jeu du joueur attend son accord (voir « Installer »). Les
cinq baguettes se fabriquent, posent, cassent et s'annulent ; les modes, l'aperçu, le texte sous le viseur, l'infobulle
et les barrières, vitres et murets sont faits. Ultimine 0.2.1 ne fait rien quand une baguette est en main. À la dernière
passe, le 29 novembre 2026, les 89 tests du moteur et les 51 scénarios en jeu passaient, avec Ultimine 0.2.1 chargé
(voir « Tester ») : c'est le résultat de cette passe, à refaire après tout changement, pas une garantie.

## Les baguettes

| Baguette | Blocs par coup | Durabilité | Enchantabilité | `X` de la recette (et réparation à l'enclume) |
|---|---|---|---|---|
| Pierre (`wands_for_horizon:stone_wand`) | 9 | 131 | 5 | pierres, roche noire ou pierres des abîmes (`#minecraft:stone_tool_materials`) |
| Fer (`iron_wand`) | 27 | 250 | 14 | lingot de fer |
| Diamant (`diamond_wand`) | 81 | 1561 | 10 | diamant |
| Netherite (`netherite_wand`) | 243 | 2031 | 15 | lingot de netherite |
| Incassable (`unbreakable_wand`) | 4096 | aucune usure | non enchantable | étoile du Nether (pas de réparation) |

**Recette :** pour les cinq baguettes, `["  X", " | ", "| R"]` avec `|` = bâton, `R` = poudre de redstone et `X` = le
matériau du tableau (le miroir marche aussi). La diagonale d'origine seule, sans la redstone, est celle des lances de
vanilla 26.3, qui l'emportaient à l'établi : la redstone évite le conflit (décision du joueur).

- Une seule baguette par case. La netherite résiste au feu et à la lave.
- Enchantements : Solidité et Raccommodage. L'incassable ne s'use pas. Une baguette ne se casse jamais elle-même : à 1 de
  durabilité elle ne fait plus rien et le texte dit « Baguette usée » jusqu'à la réparation.
- Noms : « Stone Wand », « Iron Wand », « Diamond Wand », « Netherite Wand » et « Unbreakable Wand » en anglais, « Baguette en pierre / en fer / … » et « incassable » en français.

## En jeu

| Action | Effet |
|---|---|
| Clic droit sur une face, baguette en main principale | Pose une couche de blocs devant la surface visée |
| Clic gauche sur un bloc, baguette en main principale | Casse la même couche, d'un coup |
| **M** | Mode suivant, en boucle |
| **`²`** maintenue + molette, baguette en main | Molette vers le bas : mode suivant ; vers le haut : mode précédent. La barre d'objets ne défile pas. |
| **U** | Annule le dernier coup (jusqu'à 10, en mémoire du serveur, perdus à la déconnexion) |

- Les trois touches (`mode` : M, `undo` : U, `wheel` : `²`, soit `key.keyboard.grave.accent`) se changent dans Options >
  Commandes, catégorie « Wands for Horizon ».
- **`²` est aussi la touche d'Ultimine.** Avec une baguette en main principale, Ultimine ne fait rien : ni forme, ni
  contours, ni texte, ni bloc de plus cassé (Ultimine 0.2.1 teste l'id de l'objet, préfixe `wands_for_horizon:`). Avec tout autre
  objet, `²` reste à Ultimine. Vérifié en jeu : Horizon donne la touche aux deux mods.
- Le mode appartient au joueur, pas à la baguette. Il reste jusqu'à la fermeture du jeu, « Sans verrou » au départ.
- Une baguette en main gauche ne fait rien. Un coffre, une porte ou un levier gardent leur action au clic droit ;
  accroupi, la baguette l'emporte.
- Le texte sous le viseur donne le mode et ce qui va se passer, par exemple `Nord-Sud · pose 27 · casse 27`,
  `Sans verrou · pose 0 (pas de pierre)`, `Est-Ouest · rien sur cette face`, ou « Baguette usée ». Les contours blancs sont
  les cases posées par le clic droit, les rouges celles que le clic gauche casserait. L'infobulle de la baguette rappelle
  les touches réellement assignées.

## Les sept modes

Chaque mode autorise des axes ; la couche suit ceux qui sont dans le plan de la face visée, et ne fait rien sur cette face
s'il n'en reste aucun. Les sept existent sur toutes les baguettes.

| Mode | Axes | Sur un sol ou un plafond | Mur face est ou ouest | Mur face nord ou sud |
|---|---|---|---|---|
| Nord-Sud | Z | ligne nord-sud | rangée | rien |
| Nord-Sud + vertical | Z, Y | ligne nord-sud | tout le mur | colonne |
| Est-Ouest | X | ligne est-ouest | rien | rangée |
| Est-Ouest + vertical | X, Y | ligne est-ouest | colonne | tout le mur |
| Horizontal | X, Z (pas sur un sol) | rien | rangée | rangée |
| Vertical | Y | rien | colonne | colonne |
| Sans verrou | X, Y, Z | toute la surface | tout le mur | tout le mur |

## Poser, casser, annuler

**Poser.**
- Le bloc posé est celui de la main gauche si c'est un bloc de construction, sinon une copie du bloc visé. Sur de l'herbe,
  du mycélium ou du podzol que le joueur n'a pas, la baguette prend de la terre.
- Les blocs viennent de l'inventaire principal, de la barre d'objets, des bundles, des shulker boxes, puis de la main
  gauche. 1 objet et 1 point d'usure par bloc (2 objets pour une dalle double). En créatif, rien n'est consommé.
- Toutes les cases sont posées dans le même tick, avec un seul son. Une case occupée (autre qu'air, eau, herbes et autres
  blocs remplaçables) ou contenant une entité n'est pas posée ; le joueur n'est jamais enfermé dans la couche.
- Une couche par clic : maintenir le bouton droit ne pose pas de couche de plus, même quand le viseur passe sur celle qui
  vient d'être posée. Relâcher, puis cliquer. Quand la baguette ne pose rien, le bouton maintenu reste celui de vanilla
  (la main gauche, par exemple).
- Avec un bloc plein en main gauche (pierre, planches, bûches, feuilles…), l'aperçu et le clic droit savent que c'est lui
  qui sera posé : le client demande au serveur, une fois par bloc, si celui de sa main gauche est un cube plein (il ne
  lit pas la forme d'un bloc qui n'est pas posé). Pendant cet aller-retour, un ou deux ticks après avoir pris un nouveau
  bloc en main gauche, le texte ne donne que le mode, sans contour, et un clic droit est laissé au serveur : si la
  baguette ne pose rien, la main gauche ne pose pas non plus son bloc à la main ce clic-là.
- La baguette ne pose que les blocs dont le mod calcule tout l'état : blocs pleins, dalles, escaliers, bûches et piliers,
  feuilles, herbe, et les barrières, vitres, barreaux et murets. Torches, plantes, cultures, tapis, neige, boutons,
  leviers, rails, redstone, trappes, portillons et tout bloc avec une entité de bloc ou sur plusieurs cases sont refusés :
  le clic droit ne fait rien.

**Casser.**
- La baguette casse un bloc de construction ou un minerai que sa matière récolte (comme l'outil de vanilla de ce matériau ;
  l'incassable compte comme de la netherite : pas d'obsidienne avant le diamant). Sinon, le clic gauche mine à la main,
  lentement, comme avant.
- Un bloc de construction rend 1 objet du bloc lui-même (2 pour une dalle double) : le butin d'un Toucher de soie. Un
  minerai rend le butin et l'XP d'un outil non enchanté du même matériau. Les objets vont dans l'inventaire, le surplus est
  posé aux pieds du joueur, sans élan.
- Ne sont pas cassés par la baguette, parce que leur butin au Toucher de soie n'est pas le bloc lui-même :
  l'améthyste bourgeonnante (`budding_amethyst`), la deepslate renforcée et les blocs infestés. Ils se minent à la main
  comme d'habitude.
  Un coffre, un four ou tout bloc avec une entité de bloc n'est jamais cassé non plus (pas de duplication).
- 1 point d'usure par bloc. Maintenir le bouton ne recommence pas : relâcher, puis cliquer.

**Annuler.** U annule le dernier coup, pose ou casse. Une pose retire les cases qui contiennent encore le bloc posé et rend
les objets payés ; la case cassée ou remplacée depuis est ignorée (rien n'est rendu pour elle). Une casse remet les blocs et
reprend ce qu'elle avait rendu. Les minerais ne sont jamais remis. L'usure n'est pas rendue. Les messages : « Annulé : N
blocs », « Annulé : N blocs sur T », « Rien à annuler » (aussi après un changement de dimension ou une reconnexion).

## Barrières, vitres et murets

La baguette pose et casse aussi les barrières, les vitres, les barreaux et les murets, parce que leurs connexions sont
exactement celles d'une pose à la main (`CONNECTED_ENABLED = true` dans `engine.rs`). Le mod calcule l'état de chaque case
juste avant de l'écrire, comme `getStateForPlacement` de vanilla, d'après ses quatre voisins (face pleine, barrière de la
même sorte, portillon de bout, vitre, muret) et, pour un muret, le bloc du dessus (hauteur des côtés, poteau) ; le jeu
met ensuite à jour les voisins, comme à la main. Le moteur (`connections`) est testé sur des valeurs relevées dans le jeu
de test pour des poses à la main ; les scénarios `place_fence_*` et `break_fence_undo` de `tools/e2e.py` posent, cassent
et annulent la même rangée, couche ou carré à la main et à la baguette, et comparent chaque case.

## Limites

- **Pas d'événements de pose, ni protection du spawn.** L'écriture par le mod ne déclenche pas l'événement de pose des
  autres mods (#66 de l'original). La protection du spawn d'un serveur dédié n'est pas vérifiée sur les cases d'une couche
  autres que la case visée. Sans effet en solo ni en LAN.
- **Barrières, vitres, barreaux et murets :** seuls les blocs de vanilla (`minecraft:`) sont posés ; ceux d'un autre mod,
  vitres, barreaux ou murets, ne sont pas reconnus comme voisins. Si le jeu ne dit pas un voisin (un chunk pas chargé au
  bord de la couche), la case n'est pas posée et son paiement est rendu. Les règles d'exclusion de vanilla (feuilles,
  citrouilles, pastèque, barrière invisible, shulkers) sont recopiées : une version du jeu qui en ajouterait une demande
  de relancer les scénarios.
- **Familles refusées :** torches, plantes, redstone, blocs avec une entité de bloc (voir « Poser »), et les trois blocs qui
  ne rendent pas leur propre objet (voir « Casser »).
- **L'aperçu peut différer du serveur** (le serveur décide, c'est son résultat qui compte) : avec des cadres et des
  tableaux (le client ne les voit pas comme occupant la case), et contre la bordure du monde (le client ne la lit pas). La
  forme d'un bloc plein en main gauche, elle, vient du serveur (voir « Poser »).
- **`diag!` ne dit rien dans le `.hmod`.** Les messages de diagnostic (une fonction que l'API ne permet pas, un voisin
  illisible…) partent sur la sortie d'erreur, qui n'existe pas dans un mod wasm : ils ne se voient que dans un build natif.
- Les objets n'existent que dans un monde où le mod est chargé : pas de baguette sur un serveur sans lui.

## Fonctionnement

Même organisation qu'Ultimine : `mod/` (`horizon-mod.toml` avec `[native]`, `Cargo.toml`, `src/`), API publique
d'Horizon seulement, sans mixin.

| Fichier | Rôle |
|---|---|
| `mod/src/engine.rs` | Le moteur : couches, modes, paiement, connexions, annulation. Rien du jeu : il se teste seul (`tests/engine`). |
| `mod/src/view.rs` | Le monde et l'inventaire tels que le moteur les voit, côté client (aperçu) et côté serveur. |
| `mod/src/server.rs` | Le mode et l'historique de chaque joueur, la pose au clic droit, la casse au clic gauche, l'annulation. |
| `mod/src/client.rs` | Les touches, la molette, l'aperçu (contours et texte sous le viseur), l'infobulle. |
| `mod/src/net.rs` | Les messages : du client au serveur, le mode (`wands_for_horizon:mode`) et U (`wands_for_horizon:undo`) ; la forme d'un bloc, que le client demande (`wands_for_horizon:shape_query`) et que le serveur lui dit (`wands_for_horizon:shape`). |
| `mod/src/lib.rs` | `WandsForHorizon`, qui implémente `mod_api::Hooks`, et la macro `diag!` (sortie d'erreur du jeu). |
| `mod/data/wands_for_horizon/` | Les cinq objets (`horizon/item/`, un bâton qui change de composants) et leurs recettes. |
| `mod/data/minecraft/tags/item/enchantable/durability.json` | Les quatre baguettes usables prennent Solidité et Raccommodage. |
| `mod/assets/wands_for_horizon/` | Textures, modèles, définitions d'objets et langues (`fr_fr`, `en_us`, touches comprises). |

Le même code se construit en mod natif ou en WebAssembly. Pour le wasm, il n'utilise pas `std::time` : les délais se
comptent en ticks.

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
- **En `.hmod` :** `tools/hmod.sh` écrit `dist/wands_for_horizon.hmod`.
- `cargo-horizon-mod fits` ne marche pas non plus sans téléchargement : la preuve que le mod convient à `f1bb66f` est le
  scénario `mod_loaded` ci-dessous.

## Installer

Rien de ce dépôt ne touche au jeu du joueur : l'installation se fait seulement avec son accord. Elle copie
`dist/wands_for_horizon.hmod` et l'`ultimine.hmod` 0.2.1 (celui qui s'efface devant une baguette, construit par `tools/hmod.sh`
du dépôt d'Ultimine) dans `~/.local/share/horizon/horizon-mods/`, et ajoute `mod.wands_for_horizon:true` à `horizon-mods.txt`.
Avec l'Ultimine 0.2.0, Ultimine agit aussi quand une baguette est en main : ses contours et son texte se superposent à
ceux de la baguette, il casse en plus les blocs voisins d'un minage à la main, et chargé avant la baguette il prend la
molette (le mode ne change plus). Avec la 0.2.1, la baguette l'emporte dans les deux ordres de chargement.

## Tester

- **Moteur :** `cargo test --manifest-path tests/engine/Cargo.toml`, avec le Rust du launcher.
- **En jeu :** `tools/test_instance.sh play`, puis `python3 tools/e2e.py [scénarios]`, puis `tools/test_instance.sh stop`,
  avec `E2E_HOME` sur un dossier temporaire (par exemple `E2E_HOME=$PWD/target/e2e`). Le jeu de test est une copie de
  `nightly-2026-11-22-f1bb66f` dans `E2E_HOME`, avec `dist/wands_for_horizon.hmod` : la fenêtre reste cachée, et ni le launcher
  ni les données du joueur ne sont touchés. Chaque scénario réussi écrit `nom ok`, un échec `nom FAIL: …`, un scénario
  qui ne peut pas tourner `nom SKIP: …`. `mod_loaded` vérifie que le jeu a chargé `wands_for_horizon`, sans panique ;
  `wands_exist` les cinq objets (pile de 1, durabilité, enchantement, pas de combustion au four, recettes, fabrication de
  la baguette en pierre).
- **Avec Ultimine :** `E2E_MINE=~/Documents/Claude/mine-for-horizon/dist/mine_for_horizon.hmod` charge aussi Ultimine. Les
  scénarios `mine_still_works` (pioche en fer, `²`, ligne de 5 pierres : les 5 cassent) et
  `mine_inert_with_wand` (baguette en main, `²` : la molette change le mode de la baguette et la barre d'objets ne
  défile pas, une rangée d'obsidienne minée à la main ne perd que le bloc visé) sont ignorés sans cette variable.
  L'absence des contours et du texte d'Ultimine se lit à la main sur la capture `mine_wand` : le scénario ne la
  vérifie pas.
  Pour les lancer, le jeu de test doit être démarré avec elle. Avec Ultimine chargé, `²` + molette avec un autre objet que
  la baguette va à Ultimine (la barre d'objets ne défile pas) : `mode_wheel` s'y adapte.
- **Aperçu :** les textes et les contours ne se lisent qu'à l'écran. `preview_screens` écrit des captures dans
  `E2E_HOME/shots/` (à lire à la main), `mine_*` aussi (`mine_wand`, `mine_pickaxe`).
  `place_offhand_full_block` compare deux captures, la pierre en main gauche et un contrôle qui doit afficher la même
  chose : leurs pixels blanc pur (le texte et les contours blancs) doivent être les mêmes (il faut Pillow, `python3-pil`).
- **Le surplus aux pieds :** `break_full_inventory` vérifie que ce qui ne rentre pas dans l'inventaire est à moins d'un
  bloc des pieds du joueur. Le mod le pose sans élan (`spawn_item_with_motion`, vitesse nulle) : le résultat ne dépend
  plus du hasard. Avec `spawn_item`, qui donne l'élan au hasard de vanilla, le scénario échouait environ une fois sur
  cinq.

## Licence

- Le code est réécrit d'après le comportement : aucune ligne de Java n'est reprise.
