// Tâche 4 : les blocs de construction, l'état posé et le paiement (§7.0 à §7.2, §7.4).
use engine::*;
use std::collections::HashSet;

/// Un bloc de test : id, famille, cube plein, entité de bloc, puis ses propriétés dans leur état par défaut.
fn info(id: &str, family: Family, full_cube: bool, has_block_entity: bool, props: &[(&str, &str)]) -> BlockInfo {
    BlockInfo {
        id: id.to_string(),
        props: props.iter().map(|&(k, v)| (k.to_string(), v.to_string())).collect(),
        full_cube,
        family,
        has_block_entity,
    }
}

/// Un bloc de la famille donnée, sans entité de bloc.
fn block(id: &str, family: Family, full_cube: bool, props: &[(&str, &str)]) -> BlockInfo {
    info(id, family, full_cube, false, props)
}

fn stone() -> BlockInfo {
    block("minecraft:stone", Family::Plain, true, &[])
}

fn stone_stairs(facing: &str, half: &str) -> BlockInfo {
    block(
        "minecraft:stone_stairs",
        Family::Stairs,
        false,
        &[("facing", facing), ("half", half), ("shape", "straight"), ("waterlogged", "false")],
    )
}

fn oak_stairs() -> BlockInfo {
    // L'état par défaut du jeu : facing=north, half=bottom.
    block(
        "minecraft:oak_stairs",
        Family::Stairs,
        false,
        &[("facing", "north"), ("half", "bottom"), ("shape", "straight"), ("waterlogged", "false")],
    )
}

fn oak_log() -> BlockInfo {
    block("minecraft:oak_log", Family::Plain, true, &[("axis", "y")])
}

fn stone_slab(kind: &str) -> BlockInfo {
    block("minecraft:stone_slab", Family::Slab, false, &[("type", kind), ("waterlogged", "false")])
}

fn oak_slab(kind: &str) -> BlockInfo {
    block("minecraft:oak_slab", Family::Slab, false, &[("type", kind), ("waterlogged", "false")])
}

fn oak_leaves() -> BlockInfo {
    block(
        "minecraft:oak_leaves",
        Family::Leaves,
        true,
        &[("distance", "7"), ("persistent", "false"), ("waterlogged", "false")],
    )
}

fn grass_block() -> BlockInfo {
    block("minecraft:grass_block", Family::Grassy, true, &[("snowy", "false")])
}

fn torch() -> BlockInfo {
    block("minecraft:torch", Family::Plain, false, &[])
}

fn carved_pumpkin() -> BlockInfo {
    block("minecraft:carved_pumpkin", Family::Plain, true, &[("facing", "north")])
}

fn get<'a>(props: &'a [(String, String)], key: &str) -> Option<&'a str> {
    props.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// La pose d'un bloc sur une face, sans eau ni neige, regard au sud.
fn place(target: &BlockInfo, placed: &BlockInfo, face: Face) -> Vec<(String, String)> {
    placed_props(target, placed, face, Face::South, false, false, false)
}

// ---------------------------------------------------------------------------------------------
// §7.0 : les blocs de construction
// ---------------------------------------------------------------------------------------------

#[test]
fn building_rule_accepts() {
    assert!(is_building_block(&stone()), "pierre : cube plein, aucune propriété");
    assert!(is_building_block(&stone_stairs("east", "bottom")), "escalier : facing, half, shape, waterlogged");
    assert!(is_building_block(&stone_slab("double")));
    assert!(is_building_block(&oak_log()), "chêne : axis");
    assert!(is_building_block(&oak_leaves()), "feuilles : distance, persistent, waterlogged");
    assert!(is_building_block(&grass_block()), "herbe : snowy");
    assert!(is_building_block(&carved_pumpkin()), "citrouille sculptée : facing horizontal, cube plein");
    // Les formes d'escalier que le mod sait calculer.
    for shape in ["straight", "inner_left", "inner_right", "outer_left", "outer_right"] {
        let mut stairs = stone_stairs("north", "top");
        stairs.props.retain(|(k, _)| k != "shape");
        stairs.props.push(("shape".to_string(), shape.to_string()));
        assert!(is_building_block(&stairs), "shape={shape}");
    }
}

#[test]
fn building_rule_refuses() {
    // Torche : pas un cube plein.
    assert!(!is_building_block(&torch()));
    // Coquelicot : une plante, pas un cube plein.
    assert!(!is_building_block(&block("minecraft:poppy", Family::Plain, false, &[])));
    // Porte : half=lower. Cube plein pour que seule la propriété la refuse.
    assert!(!is_building_block(&block(
        "minecraft:oak_door",
        Family::Plain,
        true,
        &[("facing", "north"), ("half", "lower"), ("hinge", "left"), ("open", "false"), ("powered", "false")]
    )));
    // Coffre : entité de bloc, même avec des propriétés permises.
    assert!(!is_building_block(&info("minecraft:chest", Family::Plain, true, true, &[("facing", "north")])));
    // Un bloc de construction par ses propriétés, mais à entité de bloc : refusé.
    assert!(!is_building_block(&info("minecraft:stone", Family::Plain, true, true, &[])));
    assert!(!is_building_block(&info("minecraft:oak_stairs", Family::Stairs, false, true, &[("facing", "north")])));
    // Minerai de redstone : lit.
    assert!(!is_building_block(&block("minecraft:redstone_ore", Family::Plain, true, &[("lit", "false")])));
    // Trappe : open. Cube plein pour que seule la propriété la refuse.
    assert!(!is_building_block(&block(
        "minecraft:oak_trapdoor",
        Family::Plain,
        true,
        &[("facing", "north"), ("half", "bottom"), ("open", "false")]
    )));
}

#[test]
fn building_rule_needs_a_full_cube_for_plain_leaves_and_grassy() {
    assert!(!is_building_block(&block("minecraft:stone", Family::Plain, false, &[])));
    assert!(!is_building_block(&block("minecraft:oak_leaves", Family::Leaves, false, &[("persistent", "false")])));
    assert!(!is_building_block(&block("minecraft:grass_block", Family::Grassy, false, &[("snowy", "false")])));
    // Les escaliers et les dalles ne sont pas des cubes pleins et restent des blocs de construction.
    assert!(is_building_block(&block("minecraft:oak_slab", Family::Slab, false, &[("type", "top")])));
}

#[test]
fn building_rule_values_are_checked() {
    // facing doit être horizontal.
    assert!(!is_building_block(&block("minecraft:observer", Family::Plain, true, &[("facing", "up")])));
    assert!(!is_building_block(&block("minecraft:barrel", Family::Plain, true, &[("facing", "down")])));
    // half : top ou bottom seulement.
    assert!(!is_building_block(&block("minecraft:x", Family::Stairs, false, &[("half", "upper")])));
    // type : top, bottom ou double seulement (un coffre a single, left, right).
    assert!(!is_building_block(&block("minecraft:x", Family::Slab, false, &[("type", "single")])));
    // Un rail a un shape qui n'est pas celui des escaliers.
    assert!(!is_building_block(&block("minecraft:rail", Family::Plain, true, &[("shape", "north_south")])));
}

#[test]
fn building_rule_connected() {
    let fence = block(
        "minecraft:oak_fence",
        Family::Connected,
        false,
        &[("north", "false"), ("east", "false"), ("south", "false"), ("west", "false"), ("waterlogged", "false")],
    );
    let wall = block(
        "minecraft:stone_brick_wall",
        Family::Connected,
        false,
        &[("north", "none"), ("east", "none"), ("south", "none"), ("west", "none"), ("up", "true"), ("waterlogged", "false")],
    );
    // Ouverts : leurs connexions sont celles d'une pose à la main (`connections`, mesurées en jeu).
    assert!(CONNECTED_ENABLED);
    assert!(is_building_block(&fence));
    assert!(is_building_block(&wall));
    // Une valeur que `connections` ne sait pas écrire ferme la porte.
    let strange = block("minecraft:oak_fence", Family::Connected, false, &[("north", "maybe")]);
    assert!(!is_building_block(&strange));
    // Un bloc à entité de bloc n'en est jamais un.
    assert!(!is_building_block(&info("minecraft:oak_fence", Family::Connected, false, true, &[("north", "false")])));
    // Les connexions ne passent jamais sur une autre famille.
    let plain_with_connection = block("minecraft:stone", Family::Plain, true, &[("north", "false")]);
    assert!(!is_building_block(&plain_with_connection));
}

#[test]
fn connected_kind_reads_tags_and_ids() {
    // (id, barrière, barrière en bois, muret, barreaux) -> la sorte.
    let kind = |id: &str, fences, wooden, walls, bars| connected_kind(id, fences, wooden, walls, bars);
    assert_eq!(kind("minecraft:oak_fence", true, true, false, false), Some("wooden_fence"));
    assert_eq!(kind("minecraft:nether_brick_fence", true, false, false, false), Some("fence"));
    assert_eq!(kind("minecraft:stone_brick_wall", false, false, true, false), Some("wall"));
    // Les barreaux ont un tag ; les vitres, aucun : leur id dit `glass_pane`.
    assert_eq!(kind("minecraft:iron_bars", false, false, false, true), Some("pane"));
    assert_eq!(kind("minecraft:glass_pane", false, false, false, false), Some("pane"));
    assert_eq!(kind("minecraft:red_stained_glass_pane", false, false, false, false), Some("pane"));
    assert_eq!(kind("minecraft:stone", false, false, false, false), None);
    // Les blocs d'un autre mod ont peut-être d'autres règles de connexion : refusés.
    assert_eq!(kind("othermod:oak_fence", true, true, false, false), None);
    assert_eq!(kind("othermod:glass_pane", false, false, false, false), None);
}

// ---------------------------------------------------------------------------------------------
// §7.2 : les connexions des barrières, vitres et murets
// ---------------------------------------------------------------------------------------------
// Les valeurs attendues sont celles d'une pose à la main dans le jeu de test (nightly 2026-11-22), relevées par
// `horizon-ctl place` : une barrière en chêne, une vitre et un muret en pierre posés un à un, voisins mis en place
// avant avec `setblock`, puis l'état de la case lu une fois les mises à jour de voisins faites. Les escaliers sont droits :
// un escalier en coin se recalcule quand la barrière est posée, et la mise à jour en retour rend la même barrière.

/// Un voisin du vocabulaire du relevé, par nom : `solid` (pierre, planches, verre), `leaves`, `pumpkin`, `fence`,
/// `nether`, `pane`, `bars`, `wall`, `gate_ns` (portillon `facing=north`), `gate_ew` (`facing=east`), `stair_toward`
/// (escalier dont le dos plein est contre la case), `stair_away` et `stair_side` (sa marche, ou son flanc, contre la
/// case), `slab` (une dalle simple) et `air`. `same` est la sorte du bloc posé.
fn neighbour(name: &str, same: &str) -> NeighbourInfo {
    let solid = NeighbourInfo { sturdy: true, ..NeighbourInfo::default() };
    match name {
        "air" | "stair_away" | "stair_side" | "slab" => NeighbourInfo::default(),
        "solid" | "stair_toward" => solid,
        // Pleins, mais exclus de toute connexion (`isExceptionForConnection`).
        "leaves" | "pumpkin" => NeighbourInfo { exception: true, ..solid },
        "fence" => NeighbourInfo { fence: Some(true), ..NeighbourInfo::default() },
        "nether" => NeighbourInfo { fence: Some(false), ..NeighbourInfo::default() },
        "pane" | "bars" => NeighbourInfo { pane: true, ..NeighbourInfo::default() },
        "wall" => NeighbourInfo { wall: true, ..NeighbourInfo::default() },
        "gate_ns" => NeighbourInfo { gate: Some(Face::North), ..NeighbourInfo::default() },
        "gate_ew" => NeighbourInfo { gate: Some(Face::East), ..NeighbourInfo::default() },
        "same" => neighbour(
            match same {
                "wooden_fence" => "fence",
                "fence" => "nether",
                "pane" => "pane",
                _ => "wall",
            },
            same,
        ),
        other => panic!("voisin inconnu : {other}"),
    }
}

/// Les quatre voisins, nord, est, sud, ouest.
fn around(same: &str, names: [&str; 4]) -> [NeighbourInfo; 4] {
    names.map(|name| neighbour(name, same))
}

/// Le bloc au-dessus : air, `stone` (le dessous de sa forme est plein), `slab_top` (sans dessous : sa forme
/// commence à mi-hauteur), `fence` (le poteau de 4 × 4), `torch` (du tag `wall_post_override`, sans collision),
/// `wall_up` et `wall_low_ew` (un muret avec `up=true`, ou `up=false` et deux bras bas est-ouest), et `chest`.
fn above(name: &str) -> AboveInfo {
    match name {
        "air" | "slab_top" => AboveInfo::default(),
        "stone" => AboveInfo { bottom: vec![[0.0, 0.0, 1.0, 1.0]], ..AboveInfo::default() },
        "fence" => AboveInfo { bottom: vec![[0.375, 0.375, 0.625, 0.625]], ..AboveInfo::default() },
        "torch" => AboveInfo { post_override: true, ..AboveInfo::default() },
        // Son poteau 6 à 10 est là (`up=true`) : le dessous couvre le poteau, pas les bras.
        "wall_up" => AboveInfo { wall_up: true, bottom: vec![[0.375, 0.375, 0.625, 0.625]], ..AboveInfo::default() },
        // Deux bras bas de 3 de large, d'un bord à l'autre de la case.
        "wall_low_ew" => AboveInfo { bottom: vec![[0.0, 0.40625, 1.0, 0.59375]], ..AboveInfo::default() },
        // Un coffre : 1 à 15 de large, il n'atteint aucun bord de la case.
        "chest" => AboveInfo { bottom: vec![[0.0625, 0.0625, 0.9375, 0.9375]], ..AboveInfo::default() },
        other => panic!("dessus inconnu : {other}"),
    }
}

/// Les propriétés `north`, `east`, `south`, `west` (et `up` s'il y est) comme chaîne `north=true,east=false…`.
fn text(props: &[(String, String)]) -> String {
    props.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(",")
}

/// Une barrière ou une vitre : les côtés joints, dans l'ordre nord, est, sud, ouest.
fn joined(props: &[(String, String)]) -> String {
    props.iter().filter(|(_, v)| v == "true").map(|(k, _)| k.chars().next().unwrap()).collect()
}

/// Un muret : les côtés joints (`n:low`…) et `up`.
fn wall_text(props: &[(String, String)]) -> String {
    props
        .iter()
        .filter(|(k, v)| (k != "up" && v != "none") || (k == "up" && v == "true"))
        .map(|(k, v)| if k == "up" { "up".to_string() } else { format!("{}:{v}", k.chars().next().unwrap()) })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Un relevé : le nom du cas, les quatre voisins (nord, est, sud, ouest), et ce que donne une barrière en chêne
/// (côtés joints), une vitre, puis un muret avec de l'air au-dessus (côtés et `up`).
const MEASURED: &[(&str, [&str; 4], &str, &str, &str)] = &[
    // Au bout d'une ligne, au milieu, en coin.
    ("between_solid", ["air", "solid", "air", "solid"], "ew", "ew", "e:low w:low"),
    ("between_solid_ns", ["solid", "air", "solid", "air"], "ns", "ns", "n:low s:low"),
    ("end_of_line", ["air", "air", "air", "same"], "w", "w", "w:low up"),
    ("mid_line", ["air", "same", "air", "same"], "ew", "ew", "e:low w:low"),
    ("corner", ["same", "same", "air", "air"], "ne", "ne", "n:low e:low up"),
    ("alone", ["air", "air", "air", "air"], "", "", "up"),
    // Un portillon ne se joint que par son bout : `facing=north` à l'est, `facing=east` au nord.
    ("gate_ns_east", ["air", "gate_ns", "air", "air"], "e", "", "e:low up"),
    ("gate_ew_east", ["air", "gate_ew", "air", "air"], "", "", "up"),
    ("gate_ew_north", ["gate_ew", "air", "air", "air"], "n", "", "n:low up"),
    ("gate_ns_north", ["gate_ns", "air", "air", "air"], "", "", "up"),
    ("line_then_gate", ["air", "gate_ns", "air", "same"], "ew", "w", "e:low w:low"),
    // Un escalier se joint par son dos plein, pas par sa marche ni son flanc.
    ("stair_toward_north", ["stair_toward", "air", "air", "air"], "n", "n", "n:low up"),
    ("stair_away_north", ["stair_away", "air", "air", "air"], "", "", "up"),
    ("stair_side_north", ["stair_side", "air", "air", "air"], "", "", "up"),
    ("stair_toward_east", ["air", "stair_toward", "air", "air"], "e", "e", "e:low up"),
    ("stair_toward_both", ["stair_toward", "air", "stair_toward", "air"], "ns", "ns", "n:low s:low"),
    // Les autres familles : la barrière ne se joint qu'à la sienne, la vitre aux vitres et aux murets, le muret à tout.
    ("mixed", ["solid", "fence", "pane", "wall"], "ne", "nsw", "n:low s:low w:low up"),
    ("mixed2", ["nether", "bars", "gate_ns", "solid"], "w", "ew", "e:low w:low"),
    // Les feuilles et la citrouille sont pleines, mais exclues.
    ("exceptions", ["leaves", "pumpkin", "air", "solid"], "w", "w", "w:low up"),
    ("slabs", ["slab", "slab", "solid", "air"], "s", "s", "s:low up"),
    ("all_solid", ["solid", "solid", "solid", "solid"], "nesw", "nesw", "n:low e:low s:low w:low"),
    ("all_same", ["same", "same", "same", "same"], "nesw", "nesw", "n:low e:low s:low w:low"),
];

#[test]
fn fence_connections_are_those_of_a_hand_placement() {
    for (name, names, fence, _, _) in MEASURED {
        let props = connections("wooden_fence", around("wooden_fence", *names), &AboveInfo::default());
        assert_eq!(joined(&props), *fence, "barrière en chêne, {name}");
        // Quatre propriétés, dans l'ordre, toutes booléennes.
        let keys: Vec<&str> = props.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["north", "east", "south", "west"], "{name}");
        assert!(props.iter().all(|(_, v)| v == "true" || v == "false"), "{name} : {}", text(&props));
    }
}

#[test]
fn pane_connections_are_those_of_a_hand_placement() {
    for (name, names, _, pane, _) in MEASURED {
        let props = connections("pane", around("pane", *names), &AboveInfo::default());
        assert_eq!(joined(&props), *pane, "vitre, {name}");
    }
}

#[test]
fn wall_connections_are_those_of_a_hand_placement() {
    for (name, names, _, _, wall) in MEASURED {
        let props = connections("wall", around("wall", *names), &AboveInfo::default());
        assert_eq!(wall_text(&props), *wall, "muret en pierre, {name}");
        let keys: Vec<&str> = props.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["north", "east", "south", "west", "up"], "{name}");
    }
}

#[test]
fn nether_fence_only_joins_nether_fences() {
    // `isSameFence` : une barrière en bois ne se joint pas à celle du Nether, et l'inverse.
    let wood = connections("wooden_fence", around("wooden_fence", ["nether", "fence", "air", "air"]), &AboveInfo::default());
    assert_eq!(joined(&wood), "e");
    let nether = connections("fence", around("fence", ["nether", "fence", "air", "air"]), &AboveInfo::default());
    assert_eq!(joined(&nether), "n");
    // Le plein, lui, les joint toutes les deux.
    let nether_solid = connections("fence", around("fence", ["solid", "air", "air", "air"]), &AboveInfo::default());
    assert_eq!(joined(&nether_solid), "n");
}

#[test]
fn wall_height_follows_the_block_above() {
    // Mesuré : un muret entre deux blocs pleins, avec au-dessus de l'air (bas), un bloc plein (haut), une dalle du haut
    // (bas : sa forme ne touche pas le dessous), une barrière (bas : son poteau ne couvre pas le bras) et une torche.
    let line = ["air", "same", "air", "same"];
    let wall = |over: &str| wall_text(&connections("wall", around("wall", line), &above(over)));
    assert_eq!(wall("air"), "e:low w:low");
    assert_eq!(wall("stone"), "e:tall w:tall");
    assert_eq!(wall("slab_top"), "e:low w:low");
    assert_eq!(wall("fence"), "e:low w:low up", "le poteau de la barrière couvre celui du muret");
    assert_eq!(wall("torch"), "e:low w:low up", "wall_post_override");
    // Un muret au-dessus, avec `up=true`, force le poteau ; avec deux bras bas est-ouest, ses bras couvrent la bande
    // est-ouest : haut.
    assert_eq!(wall("wall_up"), "e:low w:low up");
    assert_eq!(wall("wall_low_ew"), "e:tall w:tall");
}

#[test]
fn wall_height_per_side_and_post_follow_the_block_above() {
    // Mesuré, avec un bloc plein au-dessus : tous les côtés joints sont hauts, et le poteau suit.
    let tall = |names| wall_text(&connections("wall", around("wall", names), &above("stone")));
    assert_eq!(tall(["air", "air", "air", "same"]), "w:tall up");
    assert_eq!(tall(["same", "same", "air", "air"]), "n:tall e:tall up");
    assert_eq!(tall(["stair_toward", "air", "air", "air"]), "n:tall up");
    // Deux côtés opposés hauts : pas de poteau.
    assert_eq!(tall(["air", "same", "air", "same"]), "e:tall w:tall");
    assert_eq!(tall(["same", "air", "same", "air"]), "n:tall s:tall");
}

#[test]
fn wall_height_each_side_needs_its_whole_strip() {
    // Mesuré : sous un coffre (qui n'atteint aucun bord), les quatre côtés sont bas, quel que soit le côté ; sous un bloc
    // plein, ils sont hauts. Chaque bande est testée jusqu'au bord de la case.
    let walls = |names: [&str; 4], over: &str| wall_text(&connections("wall", around("wall", names), &above(over)));
    assert_eq!(walls(["same", "same", "same", "air"], "chest"), "n:low e:low s:low up");
    assert_eq!(walls(["air", "same", "same", "same"], "chest"), "e:low s:low w:low up");
    assert_eq!(walls(["same", "same", "air", "same"], "chest"), "n:low e:low w:low up");
    assert_eq!(walls(["same", "air", "same", "air"], "chest"), "n:low s:low up", "le poteau est couvert : levé");
    assert_eq!(walls(["air", "same", "same", "same"], "stone"), "e:tall s:tall w:tall up");
    assert_eq!(walls(["same", "same", "air", "same"], "stone"), "n:tall e:tall w:tall up");
}

#[test]
fn wall_post_without_sides_or_with_opposite_sides() {
    // Mesuré : sans côté, ou avec un seul côté, ou en coin, le poteau est levé ; en ligne droite, il ne l'est pas, sauf
    // si le bloc du dessus l'impose (torche, poteau de barrière).
    let up = |names: [&str; 4], over: &str| {
        connections("wall", around("wall", names), &above(over)).iter().any(|(k, v)| k == "up" && v == "true")
    };
    assert!(up(["air", "air", "air", "air"], "air"));
    assert!(up(["air", "air", "air", "same"], "air"));
    assert!(up(["same", "same", "air", "air"], "air"));
    assert!(!up(["air", "same", "air", "same"], "air"));
    assert!(!up(["same", "air", "same", "air"], "air"));
    assert!(!up(["same", "same", "same", "same"], "air"));
    assert!(up(["air", "same", "air", "same"], "torch"));
    assert!(up(["air", "same", "air", "same"], "fence"));
    assert!(up(["air", "same", "air", "same"], "wall_up"));
    assert!(!up(["air", "same", "air", "same"], "stone"));
}

#[test]
fn unknown_family_gives_nothing() {
    assert!(connections("stone", around("wall", ["solid", "air", "air", "air"]), &AboveInfo::default()).is_empty());
}

#[test]
fn covers_strips() {
    // Un bloc plein couvre toute bande ; rien n'en couvre aucune.
    let strip = [0.4375, 0.0, 0.5625, 0.5625];
    assert!(covers(&[[0.0, 0.0, 1.0, 1.0]], strip));
    assert!(!covers(&[], strip));
    // Le poteau 6 à 10 ne couvre pas une bande qui va jusqu'au bord.
    assert!(!covers(&[[0.375, 0.375, 0.625, 0.625]], strip));
    // Deux morceaux qui se touchent la couvrent ensemble ; avec un trou, non.
    assert!(covers(&[[0.0, 0.0, 1.0, 0.3], [0.0, 0.3, 1.0, 1.0]], strip));
    assert!(!covers(&[[0.0, 0.0, 1.0, 0.3], [0.0, 0.4, 1.0, 1.0]], strip));
    // Un bras bas de 3 de large couvre une bande de 2 de large ; un bras plus étroit non.
    assert!(covers(&[[0.0, 0.40625, 1.0, 0.59375]], [0.4375, 0.4375, 1.0, 0.5625]));
    assert!(!covers(&[[0.0, 0.4375, 1.0, 0.5]], [0.4375, 0.4375, 1.0, 0.5625]));
}

// ---------------------------------------------------------------------------------------------
// §7.2 : l'état posé
// ---------------------------------------------------------------------------------------------

#[test]
fn orientation_copied() {
    let target = stone_stairs("east", "top");
    let props = place(&target, &oak_stairs(), Face::Up);
    assert_eq!(get(&props, "facing"), Some("east"));
    assert_eq!(get(&props, "half"), Some("top"));
    // Le regard et la face visée ne comptent plus quand la cible a la propriété.
    let props = placed_props(&target, &oak_stairs(), Face::Down, Face::West, true, false, false);
    assert_eq!(get(&props, "facing"), Some("east"));
    assert_eq!(get(&props, "half"), Some("top"));
}

#[test]
fn orientation_copied_axis_and_slab_type() {
    // Bûche posée contre une bûche couchée : l'axe est copié, pas celui de la face.
    let target = block("minecraft:spruce_log", Family::Plain, true, &[("axis", "z")]);
    assert_eq!(get(&place(&target, &oak_log(), Face::Up), "axis"), Some("z"));
    // Dalle du haut copiée sur une dalle du haut, dalle double sur une dalle double.
    assert_eq!(get(&place(&stone_slab("top"), &oak_slab("bottom"), Face::Up), "type"), Some("top"));
    assert_eq!(get(&place(&stone_slab("double"), &oak_slab("bottom"), Face::Up), "type"), Some("double"));
    assert_eq!(get(&place(&stone_slab("bottom"), &oak_slab("top"), Face::Down), "type"), Some("bottom"));
}

#[test]
fn orientation_from_hand_rules() {
    // Cible pierre, escalier posé, regard sud, face du dessus : facing=south, half=bottom.
    let props = placed_props(&stone(), &oak_stairs(), Face::Up, Face::South, false, false, false);
    assert_eq!(get(&props, "facing"), Some("south"));
    assert_eq!(get(&props, "half"), Some("bottom"));
    // Bûche posée contre une face est : axis=x.
    assert_eq!(get(&place(&stone(), &oak_log(), Face::East), "axis"), Some("x"));
    assert_eq!(get(&place(&stone(), &oak_log(), Face::West), "axis"), Some("x"));
    assert_eq!(get(&place(&stone(), &oak_log(), Face::Up), "axis"), Some("y"));
    assert_eq!(get(&place(&stone(), &oak_log(), Face::North), "axis"), Some("z"));
    // Dalle contre une face du dessous : type=top.
    assert_eq!(get(&place(&stone(), &oak_slab("bottom"), Face::Down), "type"), Some("top"));
    assert_eq!(get(&place(&stone(), &oak_slab("bottom"), Face::Up), "type"), Some("bottom"));
}

#[test]
fn hand_rules_upper_hit() {
    // Sur une face latérale, le haut de la face donne un escalier ou une dalle du haut.
    let stairs = placed_props(&stone(), &oak_stairs(), Face::East, Face::West, true, false, false);
    assert_eq!(get(&stairs, "half"), Some("top"));
    let stairs = placed_props(&stone(), &oak_stairs(), Face::East, Face::West, false, false, false);
    assert_eq!(get(&stairs, "half"), Some("bottom"));
    let slab = placed_props(&stone(), &oak_slab("bottom"), Face::North, Face::South, true, false, false);
    assert_eq!(get(&slab, "type"), Some("top"));
    // Sur le dessus, c'est toujours le bas, comme à la main.
    let slab = placed_props(&stone(), &oak_slab("bottom"), Face::Up, Face::South, true, false, false);
    assert_eq!(get(&slab, "type"), Some("bottom"));
    // Sur le dessous, c'est toujours le haut.
    let stairs = placed_props(&stone(), &oak_stairs(), Face::Down, Face::South, false, false, false);
    assert_eq!(get(&stairs, "half"), Some("top"));
}

#[test]
fn hand_rules_facing() {
    // Les escaliers suivent le regard.
    for look in [Face::North, Face::South, Face::West, Face::East] {
        let props = placed_props(&stone(), &oak_stairs(), Face::Up, look, false, false, false);
        assert_eq!(get(&props, "facing"), Some(look.name()));
    }
    // La citrouille sculptée regarde le joueur : l'opposé de son regard.
    let pumpkin = |look| placed_props(&stone(), &carved_pumpkin(), Face::Up, look, false, false, false);
    assert_eq!(get(&pumpkin(Face::South), "facing"), Some("north"));
    assert_eq!(get(&pumpkin(Face::North), "facing"), Some("south"));
    assert_eq!(get(&pumpkin(Face::West), "facing"), Some("east"));
    assert_eq!(get(&pumpkin(Face::East), "facing"), Some("west"));
    // Et si la cible est une citrouille, son facing est copié.
    let target = block("minecraft:carved_pumpkin", Family::Plain, true, &[("facing", "west")]);
    let props = placed_props(&target, &carved_pumpkin(), Face::Up, Face::South, false, false, false);
    assert_eq!(get(&props, "facing"), Some("west"));
}

#[test]
fn volatile_never_copied() {
    // La cible a des propriétés d'état qui ne se copient jamais ; le bloc posé les a aussi, par défaut.
    let target = block(
        "minecraft:target",
        Family::Plain,
        true,
        &[("facing", "east"), ("lit", "true"), ("powered", "true"), ("age", "7"), ("open", "true")],
    );
    let placed = block(
        "minecraft:placed",
        Family::Plain,
        true,
        &[("facing", "north"), ("lit", "false"), ("powered", "false"), ("age", "0"), ("open", "false")],
    );
    let props = place(&target, &placed, Face::Up);
    for key in ["lit", "powered", "age", "open"] {
        assert_eq!(get(&props, key), None, "{key} ne doit jamais sortir");
    }
    assert_eq!(get(&props, "facing"), Some("east"), "facing, lui, est copié");
    // Ce qui sort est toujours dans la liste permise.
    let permitted: HashSet<&str> =
        ["axis", "facing", "half", "shape", "type", "waterlogged", "persistent", "distance", "snowy"].into();
    for (key, _) in &props {
        assert!(permitted.contains(key.as_str()), "{key} hors liste");
    }
}

#[test]
fn only_the_properties_of_the_placed_block_come_out() {
    // La cible a facing et half, mais la pierre posée n'a aucune propriété.
    assert!(place(&stone_stairs("east", "top"), &stone(), Face::Up).is_empty());
    // Le bloc posé n'a pas `half` : seul son axis sort.
    let props = place(&stone_stairs("east", "top"), &oak_log(), Face::East);
    assert_eq!(props, vec![("axis".to_string(), "x".to_string())]);
}

#[test]
fn shape_is_left_to_stairs_shape() {
    // La forme dépend des voisins : elle reste à la valeur par défaut, `stairs_shape` la calcule ensuite.
    let props = place(&stone_stairs("east", "top"), &oak_stairs(), Face::Up);
    assert_eq!(get(&props, "shape"), None);
}

#[test]
fn waterlogged_and_leaves() {
    // Une source d'eau dans la case : waterlogged, si le bloc l'a.
    let wet = placed_props(&stone_stairs("east", "top"), &oak_stairs(), Face::Up, Face::South, false, true, false);
    assert_eq!(get(&wet, "waterlogged"), Some("true"));
    let dry = place(&stone_stairs("east", "top"), &oak_stairs(), Face::Up);
    assert_eq!(get(&dry, "waterlogged"), Some("false"));
    // Un bloc sans waterlogged n'en reçoit pas.
    let stone_in_water = placed_props(&stone(), &stone(), Face::Up, Face::South, false, true, false);
    assert!(stone_in_water.is_empty());
    // Une dalle double n'est jamais gorgée d'eau, comme à la main.
    let double = placed_props(&stone_slab("double"), &oak_slab("bottom"), Face::Up, Face::South, false, true, false);
    assert_eq!(get(&double, "type"), Some("double"));
    assert_eq!(get(&double, "waterlogged"), Some("false"));
    let single = placed_props(&stone_slab("top"), &oak_slab("bottom"), Face::Up, Face::South, false, true, false);
    assert_eq!(get(&single, "waterlogged"), Some("true"));

    // Feuilles : persistantes, distance 1, quelles que soient celles de la cible.
    let target = block(
        "minecraft:birch_leaves",
        Family::Leaves,
        true,
        &[("distance", "4"), ("persistent", "false"), ("waterlogged", "false")],
    );
    let leaves = place(&target, &oak_leaves(), Face::Up);
    assert_eq!(get(&leaves, "persistent"), Some("true"));
    assert_eq!(get(&leaves, "distance"), Some("1"));
    assert_eq!(get(&leaves, "waterlogged"), Some("false"));
    let leaves = placed_props(&target, &oak_leaves(), Face::Up, Face::South, false, true, false);
    assert_eq!(get(&leaves, "waterlogged"), Some("true"));
}

#[test]
fn grassy_snowy() {
    let snowy = placed_props(&grass_block(), &grass_block(), Face::Up, Face::South, false, false, true);
    assert_eq!(get(&snowy, "snowy"), Some("true"));
    let bare = placed_props(&grass_block(), &grass_block(), Face::Up, Face::South, false, false, false);
    assert_eq!(get(&bare, "snowy"), Some("false"));
    // De la terre n'a pas snowy.
    let dirt = block("minecraft:dirt", Family::Plain, true, &[]);
    assert!(placed_props(&grass_block(), &dirt, Face::Up, Face::South, false, false, true).is_empty());
}

// ---------------------------------------------------------------------------------------------
// §7.2 : la forme des escaliers, selon StairBlock.getStairsShape de vanilla
// ---------------------------------------------------------------------------------------------

/// Un escalier voisin, de la même moitié que celui qu'on pose.
fn nb(facing: Face, half: &str) -> Option<(Face, String)> {
    Some((facing, half.to_string()))
}

#[test]
fn stairs_shapes_straight() {
    assert_eq!(stairs_shape(Face::East, "bottom", None, None, None, None), "straight");
    // Un voisin dans le même sens, devant ou derrière : toujours droit.
    assert_eq!(stairs_shape(Face::East, "bottom", nb(Face::East, "bottom"), nb(Face::East, "bottom"), None, None), "straight");
    // Un voisin sur le même axe mais en sens contraire : droit.
    assert_eq!(stairs_shape(Face::East, "bottom", nb(Face::West, "bottom"), nb(Face::West, "bottom"), None, None), "straight");
    // Un voisin de l'autre moitié ne compte pas.
    assert_eq!(stairs_shape(Face::East, "bottom", nb(Face::North, "top"), nb(Face::North, "top"), None, None), "straight");
    // Les voisins de côté seuls ne font pas de coin.
    assert_eq!(
        stairs_shape(Face::East, "bottom", None, None, nb(Face::North, "bottom"), nb(Face::South, "bottom")),
        "straight"
    );
}

#[test]
fn stairs_shapes_outer() {
    // Un escalier tourné à gauche devant (nord, pour un escalier vers l'est) : coin extérieur gauche.
    assert_eq!(stairs_shape(Face::East, "bottom", nb(Face::North, "bottom"), None, None, None), "outer_left");
    // À droite (sud) : coin extérieur droit.
    assert_eq!(stairs_shape(Face::East, "bottom", nb(Face::South, "bottom"), None, None, None), "outer_right");
    // La moitié du haut se calcule de même.
    assert_eq!(stairs_shape(Face::East, "top", nb(Face::North, "top"), None, None, None), "outer_left");
    // Les quatre orientations : l'escalier vers le nord tourne à gauche vers l'ouest, à droite vers l'est.
    assert_eq!(stairs_shape(Face::North, "bottom", nb(Face::West, "bottom"), None, None, None), "outer_left");
    assert_eq!(stairs_shape(Face::North, "bottom", nb(Face::East, "bottom"), None, None, None), "outer_right");
    assert_eq!(stairs_shape(Face::South, "bottom", nb(Face::East, "bottom"), None, None, None), "outer_left");
    assert_eq!(stairs_shape(Face::South, "bottom", nb(Face::West, "bottom"), None, None, None), "outer_right");
    assert_eq!(stairs_shape(Face::West, "bottom", nb(Face::South, "bottom"), None, None, None), "outer_left");
    assert_eq!(stairs_shape(Face::West, "bottom", nb(Face::North, "bottom"), None, None, None), "outer_right");
}

#[test]
fn stairs_shapes_inner() {
    // Un escalier tourné à gauche derrière : coin intérieur gauche ; à droite : coin intérieur droit.
    assert_eq!(stairs_shape(Face::East, "bottom", None, nb(Face::North, "bottom"), None, None), "inner_left");
    assert_eq!(stairs_shape(Face::East, "bottom", None, nb(Face::South, "bottom"), None, None), "inner_right");
    assert_eq!(stairs_shape(Face::East, "top", None, nb(Face::South, "top"), None, None), "inner_right");
    assert_eq!(stairs_shape(Face::North, "bottom", None, nb(Face::West, "bottom"), None, None), "inner_left");
    assert_eq!(stairs_shape(Face::North, "bottom", None, nb(Face::East, "bottom"), None, None), "inner_right");
    assert_eq!(stairs_shape(Face::South, "bottom", None, nb(Face::East, "bottom"), None, None), "inner_left");
    assert_eq!(stairs_shape(Face::West, "bottom", None, nb(Face::North, "bottom"), None, None), "inner_right");
}

#[test]
fn stairs_shapes_blocked_by_a_side_neighbour() {
    // Devant, un escalier tourné au nord (gauche d'un escalier vers l'est) : la case de l'autre côté de ce
    // voisin est celle de droite (sud). Si elle porte le même escalier que le nôtre, pas de coin extérieur.
    let same = nb(Face::East, "bottom");
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::North, "bottom"), None, None, same.clone()),
        "straight"
    );
    // Un autre escalier ou une autre moitié de ce côté ne bloque pas.
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::North, "bottom"), None, None, nb(Face::South, "bottom")),
        "outer_left"
    );
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::North, "bottom"), None, None, nb(Face::East, "top")),
        "outer_left"
    );
    // Le côté gauche ne bloque pas ce coin-là.
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::North, "bottom"), None, same.clone(), None),
        "outer_left"
    );
    // Vers le sud : c'est la case de gauche (nord) qui compte.
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::South, "bottom"), None, same.clone(), None),
        "straight"
    );
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::South, "bottom"), None, None, same.clone()),
        "outer_right"
    );

    // Derrière, un escalier tourné au nord : la case vers le nord est celle de gauche.
    assert_eq!(stairs_shape(Face::East, "bottom", None, nb(Face::North, "bottom"), same.clone(), None), "straight");
    assert_eq!(stairs_shape(Face::East, "bottom", None, nb(Face::North, "bottom"), None, same.clone()), "inner_left");
    // Derrière, vers le sud : la case de droite compte.
    assert_eq!(stairs_shape(Face::East, "bottom", None, nb(Face::South, "bottom"), None, same.clone()), "straight");
    assert_eq!(stairs_shape(Face::East, "bottom", None, nb(Face::South, "bottom"), same, None), "inner_right");
}

#[test]
fn stairs_shapes_front_wins_and_falls_back_to_back() {
    // Devant et derrière donnent chacun un coin : celui de devant gagne, comme en vanilla.
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::North, "bottom"), nb(Face::South, "bottom"), None, None),
        "outer_left"
    );
    // Si celui de devant est bloqué (le même escalier à droite), celui de derrière prend le relais : un
    // escalier tourné au nord derrière, dont la case de gauche est libre, donne un coin intérieur gauche.
    let same = nb(Face::East, "bottom");
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::North, "bottom"), nb(Face::North, "bottom"), None, same.clone()),
        "inner_left"
    );
    // Les deux bloqués : droit.
    assert_eq!(
        stairs_shape(Face::East, "bottom", nb(Face::North, "bottom"), nb(Face::North, "bottom"), same.clone(), same),
        "straight"
    );
}

// ---------------------------------------------------------------------------------------------
// §7.1 : quel bloc, et §7.4 : le paiement
// ---------------------------------------------------------------------------------------------

/// Un inventaire de test : les objets que le joueur a.
fn inventory<'a>(items: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
    move |item| items.contains(&item)
}

#[test]
fn choose_rules() {
    let nothing = inventory(&[]);

    // Main gauche escalier en chêne, cible pierre : l'escalier, coût 1.
    let offhand = oak_stairs();
    let choice = choose(&stone(), Some(&offhand), &nothing).expect("un bloc");
    assert_eq!(choice, Choice { block: "minecraft:oak_stairs".into(), item: "minecraft:oak_stairs".into(), cost: 1 });

    // Main gauche torche, cible pierre : la cible est copiée.
    let offhand = torch();
    let choice = choose(&stone(), Some(&offhand), &nothing).expect("un bloc");
    assert_eq!(choice, Choice { block: "minecraft:stone".into(), item: "minecraft:stone".into(), cost: 1 });

    // Rien en main gauche : la cible est copiée.
    let choice = choose(&stone(), None, &nothing).expect("un bloc");
    assert_eq!(choice.block, "minecraft:stone");

    // Cible torche : rien, avec ou sans bloc en main gauche (§7.1, cible refusée).
    assert_eq!(choose(&torch(), None, &nothing), None);
    let offhand = oak_stairs();
    assert_eq!(choose(&torch(), Some(&offhand), &nothing), None);
    // Un coffre n'est pas non plus une cible.
    let chest = info("minecraft:chest", Family::Plain, true, true, &[("facing", "north")]);
    assert_eq!(choose(&chest, None, &nothing), None);
}

#[test]
fn choose_grass_falls_back_to_dirt() {
    let no_grass = inventory(&["minecraft:stone"]);
    let choice = choose(&grass_block(), None, &no_grass).expect("un bloc");
    assert_eq!(choice, Choice { block: "minecraft:dirt".into(), item: "minecraft:dirt".into(), cost: 1 });

    // Avec de l'herbe dans l'inventaire, on pose de l'herbe.
    let with_grass = inventory(&["minecraft:grass_block"]);
    let choice = choose(&grass_block(), None, &with_grass).expect("un bloc");
    assert_eq!(choice.block, "minecraft:grass_block");
    assert_eq!(choice.item, "minecraft:grass_block");

    // Mycélium et podzol de même, chacun avec son objet.
    let mycelium = block("minecraft:mycelium", Family::Grassy, true, &[("snowy", "false")]);
    let podzol = block("minecraft:podzol", Family::Grassy, true, &[("snowy", "false")]);
    assert_eq!(choose(&mycelium, None, &no_grass).unwrap().block, "minecraft:dirt");
    assert_eq!(choose(&podzol, None, &no_grass).unwrap().block, "minecraft:dirt");
    assert_eq!(choose(&mycelium, None, &inventory(&["minecraft:mycelium"])).unwrap().block, "minecraft:mycelium");
    assert_eq!(choose(&podzol, None, &inventory(&["minecraft:grass_block"])).unwrap().block, "minecraft:dirt");

    // Un bloc de construction en main gauche passe avant la terre.
    let offhand = oak_stairs();
    assert_eq!(choose(&grass_block(), Some(&offhand), &no_grass).unwrap().block, "minecraft:oak_stairs");
    // Une torche en main gauche n'est pas un bloc de construction : la terre.
    let offhand = torch();
    assert_eq!(choose(&grass_block(), Some(&offhand), &no_grass).unwrap().block, "minecraft:dirt");
}

#[test]
fn choose_double_slab_costs_two() {
    let nothing = inventory(&[]);
    // Cible dalle double : on pose une dalle double, 2 dalles.
    let choice = choose(&stone_slab("double"), None, &nothing).expect("un bloc");
    assert_eq!(choice, Choice { block: "minecraft:stone_slab".into(), item: "minecraft:stone_slab".into(), cost: 2 });
    // Une autre dalle en main gauche : dalle double aussi, 2 dalles de celle-là.
    let offhand = oak_slab("bottom");
    let choice = choose(&stone_slab("double"), Some(&offhand), &nothing).expect("un bloc");
    assert_eq!(choice, Choice { block: "minecraft:oak_slab".into(), item: "minecraft:oak_slab".into(), cost: 2 });
    // Un escalier en main gauche, cible dalle double : pas une dalle, 1 objet.
    let offhand = oak_stairs();
    assert_eq!(choose(&stone_slab("double"), Some(&offhand), &nothing).unwrap().cost, 1);
    // Une dalle simple coûte 1, de même qu'une dalle en main gauche sur une pierre.
    assert_eq!(choose(&stone_slab("top"), None, &nothing).unwrap().cost, 1);
    let offhand = oak_slab("bottom");
    assert_eq!(choose(&stone(), Some(&offhand), &nothing).unwrap().cost, 1);
}

#[test]
fn affordable_cases() {
    assert_eq!(affordable(2, 5, 10), 2);
    assert_eq!(affordable(1, 64, 9), 9);
    assert_eq!(affordable(2, 1, 3), 0);
    // Rien de disponible, ou rien à poser.
    assert_eq!(affordable(1, 0, 9), 0);
    assert_eq!(affordable(1, 9, 0), 0);
    // Pile exacte : le compte tombe juste.
    assert_eq!(affordable(2, 6, 3), 3);
    assert_eq!(affordable(2, 6, 4), 3);
    // Un coût nul ne limite pas.
    assert_eq!(affordable(0, 0, 7), 7);
}

#[test]
fn payment_at_the_end_of_a_stack() {
    // Il reste 1 dalle pour une dalle double : aucune case n'est payée entièrement, donc aucune n'est posée.
    let nothing = inventory(&[]);
    let cost = choose(&stone_slab("double"), None, &nothing).unwrap().cost;
    assert_eq!(cost, 2);
    assert_eq!(affordable(cost, 1, 27), 0);
    // La main gauche se vide en cours de coup : 5 dalles paient 2 cases doubles, pas 3.
    assert_eq!(affordable(cost, 5, 27), 2);
    // Le coup, tel que §6.4 le limite : le même nombre sert à l'aperçu et à la pose.
    assert_eq!(limit(Tier::Iron, Some(100), Some(affordable(cost, 5, 27))), 2);
    assert_eq!(limit(Tier::Iron, Some(100), Some(affordable(cost, 1, 27))), 0);
    // Une pile de 4 pierres pour une couche de 9 cases : 4 cases.
    assert_eq!(limit(Tier::Stone, Some(131), Some(affordable(1, 4, 9))), 4);
}

// ---------------------------------------------------------------------------------------------
// Les aides de Face
// ---------------------------------------------------------------------------------------------

#[test]
fn face_helpers() {
    assert_eq!(Face::North.name(), "north");
    assert_eq!(Face::Up.name(), "up");
    assert_eq!(Axis::X.name(), "x");
    assert_eq!(Face::North.opposite(), Face::South);
    assert_eq!(Face::East.opposite(), Face::West);
    assert_eq!(Face::Down.opposite(), Face::Up);
    // Dans le sens des aiguilles d'une montre, vu du dessus : nord, est, sud, ouest.
    assert_eq!(Face::North.clockwise(), Face::East);
    assert_eq!(Face::East.clockwise(), Face::South);
    assert_eq!(Face::South.clockwise(), Face::West);
    assert_eq!(Face::West.clockwise(), Face::North);
    assert_eq!(Face::North.counter_clockwise(), Face::West);
    assert_eq!(Face::West.counter_clockwise(), Face::South);
    assert_eq!(Face::South.counter_clockwise(), Face::East);
    assert_eq!(Face::East.counter_clockwise(), Face::North);
}
