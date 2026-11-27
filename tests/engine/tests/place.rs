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
fn building_rule_connected_waits_for_task_11() {
    let fence = block(
        "minecraft:oak_fence",
        Family::Connected,
        false,
        &[("north", "false"), ("east", "false"), ("south", "false"), ("west", "false"), ("waterlogged", "false")],
    );
    // Refusé tant que la tâche 11 n'a pas ouvert les connexions ; il suit ensuite la constante.
    assert_eq!(is_building_block(&fence), CONNECTED_ENABLED);
    assert!(!CONNECTED_ENABLED, "fermé jusqu'à la tâche 11");
    // Les connexions ne passent jamais sur une autre famille.
    let plain_with_connection = block("minecraft:stone", Family::Plain, true, &[("north", "false")]);
    assert!(!is_building_block(&plain_with_connection));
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
