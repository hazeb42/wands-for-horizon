// Tâche 5 : les règles de casse et les minerais (§8.1 à §8.3).
use engine::*;

/// Un bloc de test, sans entité de bloc sauf demande.
fn block(id: &str, family: Family, full_cube: bool, has_block_entity: bool, props: &[(&str, &str)]) -> BlockInfo {
    BlockInfo {
        id: id.to_string(),
        props: props.iter().map(|&(k, v)| (k.to_string(), v.to_string())).collect(),
        full_cube,
        family,
        has_block_entity,
    }
}

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| t.to_string()).collect()
}

fn stone() -> BlockInfo {
    block("minecraft:stone", Family::Plain, true, false, &[])
}

#[test]
fn ores_detected() {
    // Par le tag commun, s'il existe.
    assert!(is_ore("minecraft:diamond_ore", &tags(&["c:ores"])));
    // Par chacun des tags vanilla, sans `c:ores`.
    for tag in [
        "minecraft:coal_ores",
        "minecraft:iron_ores",
        "minecraft:copper_ores",
        "minecraft:gold_ores",
        "minecraft:redstone_ores",
        "minecraft:emerald_ores",
        "minecraft:lapis_ores",
        "minecraft:diamond_ores",
    ] {
        assert!(is_ore("minecraft:some_ore", &tags(&["minecraft:mineable/pickaxe", tag])), "{tag}");
    }
    // Les deux minerais du Nether, par leur id : ils n'ont pas de tag de la liste.
    assert!(is_ore("minecraft:nether_quartz_ore", &[]));
    assert!(is_ore("minecraft:nether_gold_ore", &tags(&["minecraft:mineable/pickaxe"])));
    // La pierre n'en est pas un, ni un bloc de minerai (l'objet du bloc de fer).
    assert!(!is_ore("minecraft:stone", &[]));
    assert!(!is_ore("minecraft:stone", &tags(&["minecraft:mineable/pickaxe", "minecraft:base_stone_overworld"])));
    assert!(!is_ore("minecraft:iron_block", &tags(&["minecraft:mineable/pickaxe"])));
}

#[test]
fn tools_by_tier() {
    assert_eq!(
        vanilla_tools(Tier::Stone),
        ["minecraft:stone_pickaxe", "minecraft:stone_axe", "minecraft:stone_shovel", "minecraft:stone_hoe"]
    );
    assert_eq!(
        vanilla_tools(Tier::Iron),
        ["minecraft:iron_pickaxe", "minecraft:iron_axe", "minecraft:iron_shovel", "minecraft:iron_hoe"]
    );
    assert_eq!(
        vanilla_tools(Tier::Diamond),
        ["minecraft:diamond_pickaxe", "minecraft:diamond_axe", "minecraft:diamond_shovel", "minecraft:diamond_hoe"]
    );
    assert_eq!(vanilla_tools(Tier::Stone)[0], "minecraft:stone_pickaxe");
    // L'incassable compte comme de la netherite.
    assert_eq!(vanilla_tools(Tier::Unbreakable), vanilla_tools(Tier::Netherite));
    assert_eq!(vanilla_tools(Tier::Unbreakable)[0], "minecraft:netherite_pickaxe");
    assert_eq!(vanilla_tools(Tier::Netherite)[3], "minecraft:netherite_hoe");
}

#[test]
fn breakable_cases() {
    // Pierre récoltable : vrai.
    assert!(breakable(&stone(), false, 1.5, true));
    // Bedrock, dureté -1 : faux, même récoltable.
    let bedrock = block("minecraft:bedrock", Family::Plain, true, false, &[]);
    assert!(!breakable(&bedrock, false, -1.0, true));
    // Dureté nulle : permise (herbe haute, mais ici un cube plein).
    assert!(breakable(&stone(), false, 0.0, true));
    // Obsidienne non récoltable (pas de baguette en diamant) : faux.
    let obsidian = block("minecraft:obsidian", Family::Plain, true, false, &[]);
    assert!(!breakable(&obsidian, false, 50.0, false));
    assert!(breakable(&obsidian, false, 50.0, true));
    // Minerai de diamant : pas un bloc de construction (ici un état qu'on ne sait pas calculer),
    // mais minerai et récoltable : vrai.
    let diamond_ore = block("minecraft:diamond_ore", Family::Plain, false, false, &[]);
    assert!(!is_building_block(&diamond_ore));
    assert!(breakable(&diamond_ore, true, 3.0, true));
    // Ni minerai ni bloc de construction : faux.
    assert!(!breakable(&diamond_ore, false, 3.0, true));
    // Minerai non récoltable : faux.
    assert!(!breakable(&diamond_ore, true, 3.0, false));
    // Coffre : entité de bloc, jamais cassé, même si `ore` est vrai.
    let chest = block("minecraft:chest", Family::Plain, false, true, &[("facing", "north")]);
    assert!(!breakable(&chest, false, 2.5, true));
    assert!(!breakable(&chest, true, 2.5, true));
    // Un minerai avec entité de bloc ne se casse pas non plus.
    let ore_with_entity = block("minecraft:diamond_ore", Family::Plain, true, true, &[]);
    assert!(!breakable(&ore_with_entity, true, 3.0, true));
}

#[test]
fn breakable_refuses_blocks_silk_touch_does_not_return() {
    // Ces blocs sont des cubes pleins sans propriété : ce sont bien des blocs de construction, récoltables
    // et de dureté valide. Seul leur butin de Toucher de soie (pas le bloc lui-même) les fait refuser.
    for id in [
        "minecraft:budding_amethyst",
        "minecraft:reinforced_deepslate",
        "minecraft:infested_stone",
        "minecraft:infested_deepslate",
    ] {
        let b = block(id, Family::Plain, true, false, &[]);
        assert!(is_building_block(&b), "{id}");
        assert!(!breakable(&b, false, 1.5, true), "{id}");
        // Même passé pour un minerai.
        assert!(!breakable(&b, true, 1.5, true), "{id} (ore)");
    }
    // Un bloc proche par le nom, mais ordinaire, reste cassable : la pierre, l'améthyste et l'ardoise.
    assert!(breakable(&stone(), false, 1.5, true));
    let amethyst = block("minecraft:amethyst_block", Family::Plain, true, false, &[]);
    assert!(breakable(&amethyst, false, 1.5, true));
    let deepslate = block("minecraft:deepslate", Family::Plain, true, false, &[("axis", "y")]);
    assert!(breakable(&deepslate, false, 3.0, true));
}

#[test]
fn double_slab_drops_two() {
    let props = |kind: &str| vec![("type".to_string(), kind.to_string()), ("waterlogged".to_string(), "false".to_string())];
    assert_eq!(self_drop_count(&props("double")), 2);
    assert_eq!(self_drop_count(&props("bottom")), 1);
    assert_eq!(self_drop_count(&props("top")), 1);
    // Sans propriété `type` : 1.
    assert_eq!(self_drop_count(&[]), 1);
    assert_eq!(self_drop_count(&[("axis".to_string(), "y".to_string())]), 1);
}
