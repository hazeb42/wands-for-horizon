// Tâche 6 : l'historique et le plan d'annulation (§9).
use engine::*;

const OVERWORLD: &str = "minecraft:overworld";
const NETHER: &str = "minecraft:the_nether";

fn placed(pos: Pos, block: &str, cost: u32, fluid: Option<&str>) -> Placed {
    Placed {
        pos,
        block: block.to_string(),
        orient: vec![("facing".to_string(), "north".to_string())],
        item: block.to_string(),
        cost,
        fluid: fluid.map(|f| f.to_string()),
    }
}

fn broken(pos: Pos, block: &str, given: u32, ore: bool) -> Broken {
    Broken { pos, block: block.to_string(), orient: Vec::new(), item: block.to_string(), given, ore }
}

fn place_action(dim: &str, x: i32) -> Action {
    Action::Place { dim: dim.to_string(), cells: vec![placed([x, 64, 0], "minecraft:stone", 1, None)] }
}

/// Le x de la première case d'une pose : sert à reconnaître l'action rendue.
fn first_x(action: &Action) -> i32 {
    match action {
        Action::Place { cells, .. } => cells[0].pos[0],
        Action::Break { cells, .. } => cells[0].pos[0],
    }
}

/// Une vue de test : les cases listées dans `gone` ne contiennent plus le bloc posé, celles de
/// `occupied` ne sont plus libres.
struct View {
    gone: Vec<Pos>,
    occupied: Vec<Pos>,
}

impl UndoView for View {
    fn still_there(&self, p: &Placed) -> bool {
        !self.gone.contains(&p.pos)
    }
    fn free(&self, pos: Pos) -> bool {
        !self.occupied.contains(&pos)
    }
}

fn untouched() -> View {
    View { gone: Vec::new(), occupied: Vec::new() }
}

#[test]
fn history_keeps_ten() {
    let mut history = History::default();
    for x in 0..12 {
        history.push(place_action(OVERWORLD, x));
    }
    // Les 10 derniers (11 à 2), le plus récent d'abord ; les deux premiers (0 et 1) sont oubliés.
    for expected in (2..12).rev() {
        let action = history.pop(OVERWORLD).expect("une action de plus");
        assert_eq!(first_x(&action), expected);
    }
    assert!(history.pop(OVERWORLD).is_none());
}

#[test]
fn other_dimension() {
    let mut history = History::default();
    history.push(place_action(OVERWORLD, 0));
    assert!(history.pop(NETHER).is_none());
    // L'action n'est pas perdue : elle reste là pour sa dimension.
    assert_eq!(first_x(&history.pop(OVERWORLD).expect("encore là")), 0);
    assert!(history.pop(OVERWORLD).is_none());
}

#[test]
fn other_dimension_keeps_older_unreachable() {
    // Le coup le plus récent est dans le Nether : U dans l'Overworld ne saute pas vers l'ancien coup de
    // l'Overworld, et ne jette pas celui du Nether.
    let mut history = History::default();
    history.push(place_action(OVERWORLD, 0));
    history.push(place_action(NETHER, 1));
    assert!(history.pop(OVERWORLD).is_none());
    assert_eq!(first_x(&history.pop(NETHER).expect("le coup du Nether")), 1);
    assert_eq!(first_x(&history.pop(OVERWORLD).expect("puis celui de l'Overworld")), 0);
}

#[test]
fn clear_empties() {
    let mut history = History::default();
    history.push(place_action(OVERWORLD, 0));
    history.push(place_action(OVERWORLD, 1));
    history.clear();
    assert!(history.pop(OVERWORLD).is_none());
}

#[test]
fn undo_place_skips_changed() {
    let action = Action::Place {
        dim: OVERWORLD.to_string(),
        cells: vec![
            placed([0, 64, 0], "minecraft:stone", 1, None),
            placed([1, 64, 0], "minecraft:stone", 1, None),
            placed([2, 64, 0], "minecraft:stone", 1, None),
        ],
    };
    // La case du milieu a été cassée à la main depuis.
    let view = View { gone: vec![[1, 64, 0]], occupied: Vec::new() };
    let plan = undo_plan(&action, &view, false);
    assert_eq!(plan.remove, vec![([0, 64, 0], None), ([2, 64, 0], None)]);
    assert_eq!(plan.refund, vec![("minecraft:stone".to_string(), 2)]);
    assert_eq!(plan.done, 2);
    assert_eq!(plan.total, 3);
    // Une pose ne remet et ne reprend rien.
    assert!(plan.restore.is_empty());
    assert!(plan.take.is_empty());
}

#[test]
fn undo_place_fluid() {
    let action = Action::Place {
        dim: OVERWORLD.to_string(),
        cells: vec![
            placed([0, 64, 0], "minecraft:stone", 1, Some("minecraft:water")),
            placed([1, 64, 0], "minecraft:stone", 1, None),
        ],
    };
    let plan = undo_plan(&action, &untouched(), false);
    assert_eq!(
        plan.remove,
        vec![([0, 64, 0], Some("minecraft:water".to_string())), ([1, 64, 0], None)]
    );
}

#[test]
fn undo_place_refund_sums_cost_by_item() {
    // Une dalle sur une dalle double coûte 2 ; deux objets différents sont rendus chacun à part, dans
    // l'ordre où ils apparaissent.
    let action = Action::Place {
        dim: OVERWORLD.to_string(),
        cells: vec![
            placed([0, 64, 0], "minecraft:oak_slab", 2, None),
            placed([1, 64, 0], "minecraft:stone", 1, None),
            placed([2, 64, 0], "minecraft:oak_slab", 1, None),
            placed([3, 64, 0], "minecraft:stone", 1, None),
        ],
    };
    let plan = undo_plan(&action, &untouched(), false);
    assert_eq!(
        plan.refund,
        vec![("minecraft:oak_slab".to_string(), 3), ("minecraft:stone".to_string(), 2)]
    );
    assert_eq!(plan.done, 4);
    assert_eq!(plan.total, 4);
}

#[test]
fn undo_place_creative_refunds_nothing() {
    let action = Action::Place {
        dim: OVERWORLD.to_string(),
        cells: vec![
            placed([0, 64, 0], "minecraft:stone", 1, None),
            placed([1, 64, 0], "minecraft:stone", 1, None),
        ],
    };
    let plan = undo_plan(&action, &untouched(), true);
    // Les blocs sont retirés, mais rien n'est rendu (#31).
    assert_eq!(plan.remove.len(), 2);
    assert!(plan.refund.is_empty());
    assert_eq!(plan.done, 2);
    assert_eq!(plan.total, 2);
}

#[test]
fn undo_break_ores_never() {
    let action = Action::Break {
        dim: OVERWORLD.to_string(),
        cells: vec![
            broken([0, 64, 0], "minecraft:stone", 1, false),
            broken([1, 64, 0], "minecraft:diamond_ore", 1, true),
            broken([2, 64, 0], "minecraft:stone", 1, false),
        ],
    };
    let plan = undo_plan(&action, &untouched(), false);
    // Le minerai n'est ni remis ni repris, mais il compte dans le total.
    assert_eq!(plan.restore.len(), 2);
    assert!(plan.restore.iter().all(|(_, block, _)| block == "minecraft:stone"));
    assert_eq!(plan.take, vec![("minecraft:stone".to_string(), 2)]);
    assert_eq!(plan.done, 2);
    assert_eq!(plan.total, 3);
    // Une casse ne retire et ne rend rien.
    assert!(plan.remove.is_empty());
    assert!(plan.refund.is_empty());
}

#[test]
fn undo_break_needs_free() {
    let action = Action::Break {
        dim: OVERWORLD.to_string(),
        cells: vec![
            broken([0, 64, 0], "minecraft:stone", 1, false),
            broken([1, 64, 0], "minecraft:stone", 1, false),
        ],
    };
    // Quelqu'un a posé quelque chose sur la deuxième case.
    let view = View { gone: Vec::new(), occupied: vec![[1, 64, 0]] };
    let plan = undo_plan(&action, &view, false);
    assert_eq!(plan.restore.len(), 1);
    assert_eq!(plan.restore[0].0, [0, 64, 0]);
    // Rien n'est repris pour la case ignorée.
    assert_eq!(plan.take, vec![("minecraft:stone".to_string(), 1)]);
    assert_eq!(plan.done, 1);
    assert_eq!(plan.total, 2);
}

#[test]
fn undo_break_restores_orientation_and_takes_given() {
    let action = Action::Break {
        dim: OVERWORLD.to_string(),
        cells: vec![
            Broken {
                pos: [0, 64, 0],
                block: "minecraft:oak_slab".to_string(),
                orient: vec![("type".to_string(), "double".to_string())],
                item: "minecraft:oak_slab".to_string(),
                given: 2,
                ore: false,
            },
            Broken {
                pos: [1, 64, 0],
                block: "minecraft:oak_stairs".to_string(),
                orient: vec![("facing".to_string(), "east".to_string())],
                item: "minecraft:oak_stairs".to_string(),
                given: 1,
                ore: false,
            },
            broken([2, 64, 0], "minecraft:oak_slab", 1, false),
        ],
    };
    let plan = undo_plan(&action, &untouched(), false);
    assert_eq!(
        plan.restore,
        vec![
            ([0, 64, 0], "minecraft:oak_slab".to_string(), vec![("type".to_string(), "double".to_string())]),
            ([1, 64, 0], "minecraft:oak_stairs".to_string(), vec![("facing".to_string(), "east".to_string())]),
            ([2, 64, 0], "minecraft:oak_slab".to_string(), Vec::new()),
        ]
    );
    // Exactement ce que la casse avait rendu : 2 + 1 dalles, 1 escalier, dans l'ordre d'apparition.
    assert_eq!(
        plan.take,
        vec![("minecraft:oak_slab".to_string(), 3), ("minecraft:oak_stairs".to_string(), 1)]
    );
}

#[test]
fn undo_break_creative_takes_nothing() {
    let action = Action::Break {
        dim: OVERWORLD.to_string(),
        cells: vec![
            broken([0, 64, 0], "minecraft:stone", 1, false),
            broken([1, 64, 0], "minecraft:stone", 1, false),
        ],
    };
    let plan = undo_plan(&action, &untouched(), true);
    assert_eq!(plan.restore.len(), 2);
    assert!(plan.take.is_empty());
    assert_eq!(plan.done, 2);
    assert_eq!(plan.total, 2);
}

fn plan(done: usize, total: usize) -> UndoPlan {
    UndoPlan { remove: Vec::new(), refund: Vec::new(), restore: Vec::new(), take: Vec::new(), done, total }
}

#[test]
fn messages() {
    let nothing = Msg { key: "wands_for_horizon.undo.nothing", args: vec![] };
    assert_eq!(undo_message(Some(&plan(27, 27))), Msg { key: "wands_for_horizon.undo.done", args: vec![MsgArg::Count(27)] });
    assert_eq!(
        undo_message(Some(&plan(25, 27))),
        Msg { key: "wands_for_horizon.undo.partial", args: vec![MsgArg::Count(25), MsgArg::Count(27)] }
    );
    assert_eq!(undo_message(None), nothing);
    // Un plan vide n'a rien à annuler non plus.
    assert_eq!(undo_message(Some(&plan(0, 0))), nothing);
}

#[test]
fn messages_when_everything_skipped() {
    // Des cases existaient mais aucune n'a pu être annulée : le message le dit, il ne parle pas de rien.
    assert_eq!(
        undo_message(Some(&plan(0, 3))),
        Msg { key: "wands_for_horizon.undo.partial", args: vec![MsgArg::Count(0), MsgArg::Count(3)] }
    );
}

#[test]
fn message_from_real_plans() {
    let action = Action::Break {
        dim: OVERWORLD.to_string(),
        cells: vec![
            broken([0, 64, 0], "minecraft:stone", 1, false),
            broken([1, 64, 0], "minecraft:stone", 1, false),
            broken([2, 64, 0], "minecraft:diamond_ore", 1, true),
        ],
    };
    let p = undo_plan(&action, &untouched(), false);
    assert_eq!(
        undo_message(Some(&p)),
        Msg { key: "wands_for_horizon.undo.partial", args: vec![MsgArg::Count(2), MsgArg::Count(3)] }
    );
}
