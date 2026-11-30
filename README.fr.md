# Wands for Horizon

[English version](README.md)

## Ce que fait le mod

Un mod pour [Horizon](https://playhorizon.dev), Minecraft 26.3 réécrit en Rust. Il ajoute cinq baguettes. Un clic droit
sur une face prolonge la surface visée d'une couche de blocs ; un clic gauche retire cette couche. Un aperçu montre ce
qui va se passer, sept modes de verrouillage choisissent les directions que suit la couche, et une touche annule vos
derniers coups.

| Baguette | Id de l'objet | Blocs par coup | Durabilité | Enchantabilité | Réparation à l'enclume |
|---|---|---|---|---|---|
| Baguette en pierre | `wands_for_horizon:stone_wand` | 9 | 131 | 5 | matériau des outils en pierre |
| Baguette en fer | `wands_for_horizon:iron_wand` | 27 | 250 | 14 | lingot de fer |
| Baguette en diamant | `wands_for_horizon:diamond_wand` | 81 | 1561 | 10 | diamant |
| Baguette en netherite | `wands_for_horizon:netherite_wand` | 243 | 2031 | 15 | lingot de netherite |
| Baguette incassable | `wands_for_horizon:unbreakable_wand` | jusqu'à 4096 | aucune usure | non enchantable | aucune |

Les baguettes ne s'empilent pas. La baguette en netherite résiste au feu et à la lave. Les textes sont en français et en
anglais, selon la langue du jeu ; les autres langues affichent l'anglais.

**Installer :** mettez `wands_for_horizon.hmod` dans le dossier `horizon-mods/` de votre instance (ou glissez-le sur la
fenêtre du launcher), puis activez le mod dans Options > Mods. Il le faut sur le serveur et chez les joueurs.
Testé avec Horizon `nightly-2026-11-22-f1bb66f`.

### Poser

- La baguette pose le bloc de votre main gauche s'il fait partie des blocs pris en charge, sinon une copie du bloc visé.
  En survie, si vous visez de l'herbe, du mycélium ou du podzol sans avoir ce bloc, elle prend de la terre.
- Les blocs viennent de l'inventaire principal, de la barre d'objets, des bundles, des shulker boxes, puis de la main
  gauche. Chaque bloc coûte 1 objet (2 pour une dalle double) et 1 point de durabilité. En créatif, rien n'est consommé.
- Blocs pris en charge : blocs pleins simples (pierre, planches, verre, laine, etc.), dalles, escaliers, bûches et piliers, feuilles, blocs d'herbe, et les barrières,
  vitres, barreaux et murets de vanilla.
- Une baguette ne se casse jamais à l'usage : à 1 de durabilité elle s'arrête et affiche « Baguette usée » jusqu'à la
  réparation.
- Un coffre, une porte ou un levier gardent leur action au clic droit. Accroupissez-vous pour utiliser la baguette. Une
  baguette en main gauche ne fait rien.

### Casser

- La baguette casse les blocs pris en charge et les minerais que les outils de vanilla de son matériau récoltent (la
  baguette incassable compte comme de la netherite). Sur le reste, le clic gauche agit comme à main nue :
  minage lent en survie, casse immédiate habituelle en créatif.
- Un bloc pris en charge rend le bloc lui-même (2 dalles pour une dalle double), comme avec Toucher de soie. Un minerai
  donne le butin et l'XP d'une pioche non enchantée du matériau de la baguette. Les objets vont dans l'inventaire ; le
  surplus tombe à vos pieds. En créatif, la casse ne donne rien et n'use pas la baguette.
- L'améthyste bourgeonnante, l'ardoise des abîmes renforcée, les blocs infestés et tout bloc avec une entité de bloc
  (coffres, fours, etc.) ne sont jamais cassés par la baguette.

### Annuler

L'annulation défait votre dernier coup, jusqu'à 10 coups. Annuler une pose retire les blocs encore en place et rend ce
qu'ils ont coûté. Annuler une casse remet les blocs et reprend les objets ; un bloc que vous ne pouvez plus payer reste
vide, et les minerais ne sont jamais remis. La durabilité n'est pas rendue. L'historique est effacé à la déconnexion ou
à l'arrêt du serveur, et un coup ne s'annule que dans la dimension où il a eu lieu.

### Les sept modes

Un mode autorise certaines directions. La couche suit les directions autorisées qui sont dans le plan de la face visée ;
s'il n'en reste aucune, la baguette ne fait rien sur cette face.

| Mode | Sur un sol ou un plafond | Mur face est ou ouest | Mur face nord ou sud |
|---|---|---|---|
| Nord-Sud | ligne nord-sud | rangée | rien |
| Nord-Sud + vertical | ligne nord-sud | tout le mur | colonne |
| Est-Ouest | ligne est-ouest | rien | rangée |
| Est-Ouest + vertical | ligne est-ouest | colonne | tout le mur |
| Horizontal | rien | rangée | rangée |
| Vertical | rien | colonne | colonne |
| Sans verrou | toute la surface | tout le mur | tout le mur |

Vous commencez en « Sans verrou ». Le mode appartient au joueur, pas à la baguette, et dure jusqu'à la fermeture du jeu.

## Les touches

| Action | Effet |
|---|---|
| Clic droit sur une face, baguette en main principale | Pose une couche |
| Clic gauche sur un bloc, baguette en main principale | Casse une couche |
| **M** | Mode suivant |
| **²** maintenue (la touche au-dessus de Tab ; **`** en QWERTY) et molette, baguette en main principale | Molette vers le bas : mode suivant. Vers le haut : mode précédent. |
| **U** | Annuler |

Les trois touches se changent dans Options > Commandes, catégorie « Wands for Horizon ». L'infobulle de la baguette
indique le mode, et les touches pour changer de mode et annuler (pas celle de la molette).

La touche par défaut de la molette est aussi celle de [Mine for Horizon](https://github.com/hazeb42/mine-for-horizon).
Avec une baguette en main principale, Mine for Horizon ne fait rien : la touche est à la baguette.

## La recette

Les cinq baguettes ont la même forme à l'établi (le miroir marche aussi) :

```
. . X      X = le matériau ci-dessous
. | .      | = bâton
| . R      R = poudre de redstone
```

| Baguette | `X` |
|---|---|
| Pierre | tout matériau des outils en pierre (`#minecraft:stone_tool_materials`) |
| Fer | lingot de fer |
| Diamant | diamant |
| Netherite | lingot de netherite |
| Incassable | étoile du Nether |

## Ce qui change par rapport à l'original

- **Annulation avec U**, en survie aussi, sans duplication d'objets.
- **La casse est intégrée aux mêmes baguettes :** le clic gauche retire la couche, dans la limite de ce que les outils de
  vanilla du même matériau récoltent.
- **Une baguette en netherite**, 243 blocs par coup.
- **Durabilité :** 1 point par bloc, avec la durabilité des outils de vanilla. Solidité et Raccommodage fonctionnent.
- **Bloc de la main gauche :** il est posé à la place d'une copie du bloc visé.
- **Pose à travers** l'eau, les hautes herbes et une couche de neige d'une seule épaisseur.
- **Les blocs sont aussi pris dans les shulker boxes et les bundles** de l'inventaire.
- **Contours blancs** sur les blocs que le clic droit pose, **contours rouges** sur ceux que le clic gauche casse, et un
  texte sous le viseur.
- **Changement de mode à la molette.**
- **Barrières, vitres, barreaux et murets connectés** comme posés à la main (blocs de vanilla).
- **Maintenir le bouton ne répète pas :** une couche par clic.
- **Les minerais cassés à la baguette donnent leur butin normal** et leur XP.

## Limites connues

- **Les autres mods ne voient pas les changements de la baguette comme des changements ordinaires.** Les blocs écrits par
  la baguette ne déclenchent pas les événements de pose des autres mods. Les blocs cassés à la baguette n'atteignent pas
  non plus leurs événements de casse : la baguette annule le clic gauche et retire les blocs directement du monde. Cela
  vaut aussi pour les mods de protection qui s'appuient sur ces événements.
- **Le mod ne contrôle pas la protection du spawn.** Il ne fait lui-même aucun contrôle de la protection du spawn pour la
  couche qu'il pose ou casse. Cette protection ne concerne que les serveurs dédiés, pas le solo ni le LAN.
- **Barrières, vitres, barreaux et murets :** seuls ceux de vanilla sont posés ou cassés. Les vitres et barreaux d'autres
  mods ne sont pas reconnus comme voisins, et les murets d'autres mods seulement s'ils sont dans le tag
  `minecraft:walls`. Si le jeu ne sait pas dire ce qu'est un voisin (par exemple un chunk pas chargé), la case n'est pas
  posée et ne coûte rien.
- **Blocs non pris en charge :** torches, plantes, cultures, tapis, couches de neige (les blocs de neige sont pris en
  charge), boutons, leviers, rails, poudre de redstone, répéteurs, comparateurs, lampes à redstone et pistons (les blocs
  de redstone sont pris en charge), trappes, portillons, blocs avec une entité de bloc et blocs sur plusieurs cases. La
  baguette ne peut pas poser de minerai de redstone, mais elle le casse comme les autres minerais.
- **L'aperçu peut différer du résultat** près des cadres et des tableaux, et contre la bordure du monde. C'est le serveur
  qui décide. Juste après avoir pris un nouveau bloc plein en main gauche, le texte ne montre que le mode pendant un ou
  deux ticks, sans contour ; un clic droit pendant ce temps est tranché par le serveur.
- **Les messages de diagnostic** ne s'affichent que dans un build natif. Le `.hmod` distribué est en WebAssembly et n'en
  affiche aucun.
- **Les mondes qui ont utilisé une version antérieure de ce mod sous l'id `builderswand`** affichent « missing mods »
  (mods manquants) à l'ouverture, et les anciens objets `builderswand` disparaissent. Ils ne sont pas convertis.

## Vérifier le fichier téléchargé

Les versions publiées sont signées avec [minisign](https://jedisct1.github.io/minisign/). Avec le `.hmod` et son fichier `.minisig` dans le même dossier :

```
minisign -Vm wands_for_horizon.hmod -P RWTudkCfz2gZmKGAbpXjbpYoVR/kjOHX8iWDoIXD+nQJVbgt1+VYhQl/
```

## Construire et tester

Il faut :

- Rust 1.99.1 avec le composant `rust-src` (utilisé par le build WebAssembly) ;
- Python 3.11 ou plus récent ;
- `cargo-horizon-mod`, l'outil de mods d'Horizon, dans le `PATH` (ou son chemin dans `CARGO_HORIZON_MOD`). Installez-le
  en suivant [le guide officiel d'Horizon pour créer un mod](https://playhorizon.dev/docs/make-a-mod).

**Le SDK Horizon :** le mod est construit avec la révision
`f00125f61f794aaa3d4e950d301f353b35b6ee3d` du SDK Horizon (19 novembre 2026), nommée dans `[native]` de
`mod/horizon-mod.toml`. `cargo-horizon-mod` le télécharge dans un dossier `.horizon/` à sa première exécution. Si le téléchargement
échoue et que vous avez déjà une copie du dossier `.horizon/` de ce SDK, placez-la dans `mod/.horizon` (ignoré par
git) : les deux scripts la copient dans leur dossier de travail.

- `tools/check.sh` vérifie que le mod compile pour l'hôte et pour WebAssembly, sans l'exécuter.
- `tools/hmod.sh` construit `dist/wands_for_horizon.hmod`.
- `cargo test --manifest-path tests/engine/Cargo.toml` lance les tests du moteur, sans le jeu.

**Tests en jeu** (Linux). Il faut la nightly `nightly-2026-11-22-f1bb66f` installée par le launcher d'Horizon, et le
fichier `horizon-graphics.txt` que le jeu garde dans `~/.local/share/horizon/`. Les scripts lancent une copie de cette
version (environ 1 Go) dans le dossier désigné par `E2E_HOME`, avec une fenêtre cachée ; les données de votre jeu sont
seulement lues.

```
export E2E_HOME="$PWD/target/e2e"
mkdir -p "$E2E_HOME"
tools/test_instance.sh build
tools/test_instance.sh play
python3 tools/e2e.py            # ou : python3 tools/e2e.py <noms de scénarios>
tools/test_instance.sh stop
```

- Chaque scénario écrit `nom ok`, `nom FAIL: …` ou `nom SKIP: …`.
- Les scénarios de compatibilité ne tournent que si le jeu a été lancé avec
  `E2E_MINE=<chemin de mine_for_horizon.hmod>`.
- Un scénario compare des captures d'écran et demande Pillow. Les scénarios d'aperçu écrivent aussi des captures dans
  `$E2E_HOME/shots/`, à vérifier à l'œil.
- Si vous réutilisez un dossier de test dont le monde a été créé avec d'autres mods ou d'anciens ids, le jeu s'arrête sur
  « missing mods » : supprimez `$E2E_HOME/saves/arene`.

Le code est dans `mod/src/` : `engine.rs` (couches, modes, paiement, connexions et annulation, sans rien du jeu),
`view.rs` (le monde et l'inventaire), `server.rs` (pose, casse, annulation), `client.rs` (touches, aperçu, infobulle),
`net.rs` (messages) et `lib.rs` (points d'accroche). Il n'utilise que l'API publique d'Horizon. Les commentaires du code
sont en français.

## Crédit et licence

Inspiré de Better Builder's Wands par Portablejim. Ni code ni image n'en sont repris.

Publié sous [licence MIT](LICENSE).
