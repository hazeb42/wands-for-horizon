// Tâche 3 : les modes, la couche et les limites, sur une grille de cases en mémoire.
use engine::*;
use std::collections::HashSet;

/// Un monde minuscule : un ensemble de cases du même bloc, tout le reste est de l'air. `unloaded_from_x`
/// fait passer les cases à partir de cet x pour « pas chargées » (`None`), pour `same_type` comme pour
/// `front_free`.
#[derive(Default)]
struct Grid {
    blocks: HashSet<Pos>,
    unloaded_from_x: Option<i32>,
    front_unloaded_from_x: Option<i32>,
}

impl Grid {
    fn from_cells(cells: impl IntoIterator<Item = Pos>) -> Grid {
        Grid { blocks: cells.into_iter().collect(), ..Grid::default() }
    }

    fn unloaded(&self, pos: Pos, from: Option<i32>) -> bool {
        from.is_some_and(|x| pos[0] >= x)
    }
}

impl LayerView for Grid {
    fn same_type(&self, pos: Pos) -> Option<bool> {
        if self.unloaded(pos, self.unloaded_from_x) {
            return None;
        }
        Some(self.blocks.contains(&pos))
    }

    // `layer` demande la case de devant elle-même (c + n) : elle est libre si aucun bloc ne s'y trouve.
    fn front_free(&self, pos: Pos) -> Option<bool> {
        if self.unloaded(pos, self.front_unloaded_from_x) {
            return None;
        }
        Some(!self.blocks.contains(&pos))
    }
}

/// Un carré 5×5 du même bloc, centré sur l'origine (0, 0, 0), dans le plan perpendiculaire à la face.
fn square(face: Face) -> Grid {
    let mut cells = Vec::new();
    for a in -2..=2 {
        for b in -2..=2 {
            cells.push(match face.axis() {
                Axis::Y => [a, 0, b],
                Axis::X => [0, a, b],
                Axis::Z => [a, b, 0],
            });
        }
    }
    Grid::from_cells(cells)
}

#[test]
fn faces() {
    let faces = [Face::Down, Face::Up, Face::North, Face::South, Face::West, Face::East];
    for face in faces {
        assert_eq!(Face::from_normal(face.normal()), Some(face), "{face:?}");
    }
    assert_eq!(Face::Up.normal(), [0, 1, 0]);
    assert_eq!(Face::Down.normal(), [0, -1, 0]);
    assert_eq!(Face::North.normal(), [0, 0, -1]);
    assert_eq!(Face::South.normal(), [0, 0, 1]);
    assert_eq!(Face::West.normal(), [-1, 0, 0]);
    assert_eq!(Face::East.normal(), [1, 0, 0]);
    assert_eq!(Face::Up.axis(), Axis::Y);
    assert_eq!(Face::Down.axis(), Axis::Y);
    assert_eq!(Face::North.axis(), Axis::Z);
    assert_eq!(Face::South.axis(), Axis::Z);
    assert_eq!(Face::West.axis(), Axis::X);
    assert_eq!(Face::East.axis(), Axis::X);
    assert_eq!(Face::from_normal([0, 0, 0]), None);
    assert_eq!(Face::from_normal([1, 1, 0]), None);
    assert_eq!(Face::from_normal([2, 0, 0]), None);
}

#[test]
fn table_6_3() {
    // Pour chaque mode : le nombre de cases sur un sol, un plafond, un mur est, un mur nord.
    // Les colonnes de §6.3 : sol ou plafond, mur est/ouest, mur nord/sud.
    let expected = [
        (Mode::NorthSouth, [5, 5, 0]),
        (Mode::NorthSouthVertical, [5, 25, 5]),
        (Mode::EastWest, [5, 0, 5]),
        (Mode::EastWestVertical, [5, 5, 25]),
        (Mode::Horizontal, [0, 5, 5]),
        (Mode::Vertical, [0, 5, 5]),
        (Mode::NoLock, [25, 25, 25]),
    ];
    let faces = [(Face::Up, 0), (Face::Down, 0), (Face::East, 1), (Face::North, 2)];
    for (mode, counts) in expected {
        for (face, column) in faces {
            let grid = square(face);
            let cells = layer(&grid, [0, 0, 0], face, mode, 4096);
            assert_eq!(cells.len(), counts[column], "{mode:?} sur {face:?}");
            // La couche reste dans le carré, sans doublon.
            let unique: HashSet<Pos> = cells.iter().copied().collect();
            assert_eq!(unique.len(), cells.len(), "{mode:?} sur {face:?} : doublons");
            assert!(cells.iter().all(|c| grid.blocks.contains(c)), "{mode:?} sur {face:?}");
        }
    }
}

#[test]
fn axes_follow_the_table() {
    assert_eq!(axes(Mode::NoLock, Face::Up), vec![Axis::X, Axis::Z]);
    assert_eq!(axes(Mode::NoLock, Face::East), vec![Axis::Y, Axis::Z]);
    assert_eq!(axes(Mode::NoLock, Face::North), vec![Axis::X, Axis::Y]);
    assert_eq!(axes(Mode::NorthSouth, Face::North), vec![]);
    assert_eq!(axes(Mode::NorthSouthVertical, Face::South), vec![Axis::Y]);
    assert_eq!(axes(Mode::Horizontal, Face::Up), vec![]);
    assert_eq!(axes(Mode::Horizontal, Face::Down), vec![]);
    assert_eq!(axes(Mode::Horizontal, Face::West), vec![Axis::Z]);
    assert_eq!(axes(Mode::Horizontal, Face::South), vec![Axis::X]);
    assert_eq!(axes(Mode::Vertical, Face::Up), vec![]);
    assert_eq!(axes(Mode::Vertical, Face::East), vec![Axis::Y]);
}

#[test]
fn edges_only() {
    // Deux carrés de 2×2 qui ne se touchent que par un coin : (1, 0, 1) et (2, 0, 2).
    let a = [[0, 0, 0], [1, 0, 0], [0, 0, 1], [1, 0, 1]];
    let b = [[2, 0, 2], [3, 0, 2], [2, 0, 3], [3, 0, 3]];
    let grid = Grid::from_cells(a.iter().chain(b.iter()).copied());
    let from_a: HashSet<Pos> = layer(&grid, [0, 0, 0], Face::Up, Mode::NoLock, 4096).into_iter().collect();
    assert_eq!(from_a, a.iter().copied().collect::<HashSet<Pos>>());
    let from_b: HashSet<Pos> = layer(&grid, [3, 0, 3], Face::Up, Mode::NoLock, 4096).into_iter().collect();
    assert_eq!(from_b, b.iter().copied().collect::<HashSet<Pos>>());
}

#[test]
fn front_blocked_cells_skipped() {
    // Une rangée de cinq cases ; devant la troisième, un bloc. La troisième n'entre pas, et le parcours
    // ne la traverse pas : les deux dernières, du même bloc et libres devant, restent hors de la couche.
    let mut grid = Grid::from_cells((0..5).map(|x| [x, 0, 0]));
    grid.blocks.insert([2, 1, 0]);
    let cells = layer(&grid, [0, 0, 0], Face::Up, Mode::NoLock, 4096);
    assert_eq!(cells, vec![[0, 0, 0], [1, 0, 0]]);
    // L'origine suit la même règle : devant elle, un bloc, et la couche est vide.
    assert_eq!(layer(&grid, [2, 0, 0], Face::Up, Mode::NoLock, 4096), Vec::<Pos>::new());
}

#[test]
fn origin_must_be_of_the_type() {
    // Une origine qui n'est pas du type visé (par exemple de l'air) ne donne rien.
    let grid = square(Face::Up);
    assert_eq!(layer(&grid, [10, 0, 10], Face::Up, Mode::NoLock, 4096), Vec::<Pos>::new());
}

#[test]
fn limit_and_order() {
    // Un sol de 9×9, l'origine au centre, limite 9 : l'origine, ses quatre voisines (+X, −X, +Z, −Z),
    // puis les voisines de la première (+X, +Z, −Z) et de la deuxième (−X), dans l'ordre du parcours.
    let grid = Grid::from_cells((0..9).flat_map(|x| (0..9).map(move |z| [x, 0, z])));
    let expected = vec![
        [4, 0, 4],
        [5, 0, 4],
        [3, 0, 4],
        [4, 0, 5],
        [4, 0, 3],
        [6, 0, 4],
        [5, 0, 5],
        [5, 0, 3],
        [2, 0, 4],
    ];
    for _ in 0..100 {
        assert_eq!(layer(&grid, [4, 0, 4], Face::Up, Mode::NoLock, 9), expected);
    }
    // Une limite nulle ne donne rien ; une limite plus grande que la couche rend toute la couche.
    assert!(layer(&grid, [4, 0, 4], Face::Up, Mode::NoLock, 0).is_empty());
    assert_eq!(layer(&grid, [4, 0, 4], Face::Up, Mode::NoLock, 1000).len(), 81);
}

#[test]
fn limit_is_exact_for_every_n() {
    // Sur un sol de 9×9 sans verrou, `limit = n` rend exactement n cases, de 0 à 81, et c'est toujours le
    // début de la liste complète : l'origine ne passe pas devant la limite, et un coup à 1 case en pose 1.
    let grid = Grid::from_cells((0..9).flat_map(|x| (0..9).map(move |z| [x, 0, z])));
    let full = layer(&grid, [4, 0, 4], Face::Up, Mode::NoLock, 81);
    assert_eq!(full.len(), 81);
    for n in 0..=81 {
        let cells = layer(&grid, [4, 0, 4], Face::Up, Mode::NoLock, n);
        assert_eq!(cells.len(), n, "limit = {n}");
        assert_eq!(cells[..], full[..n], "limit = {n} : pas le début de l'ordre complet");
    }
    // Aussi sur un mode qui limite les axes, et sur un mur.
    let wall = square(Face::East);
    let full = layer(&wall, [0, 0, 0], Face::East, Mode::EastWestVertical, 4096);
    assert_eq!(full.len(), 5);
    for n in 0..=5 {
        let cells = layer(&wall, [0, 0, 0], Face::East, Mode::EastWestVertical, n);
        assert_eq!(cells[..], full[..n], "mur, limit = {n}");
    }
}

#[test]
fn unloaded_stops() {
    // Un sol de 10×10 dont les cases à partir de x = 3 ne sont pas chargées : la couche s'arrête à x < 3.
    let mut grid = Grid::from_cells((0..10).flat_map(|x| (0..10).map(move |z| [x, 0, z])));
    grid.unloaded_from_x = Some(3);
    let cells = layer(&grid, [0, 0, 0], Face::Up, Mode::NoLock, 4096);
    assert_eq!(cells.len(), 30);
    assert!(cells.iter().all(|c| c[0] < 3));
    // Même chose quand c'est la case de devant qui n'est pas chargée.
    let mut grid = Grid::from_cells((0..10).flat_map(|x| (0..10).map(move |z| [x, 0, z])));
    grid.front_unloaded_from_x = Some(3);
    let cells = layer(&grid, [0, 0, 0], Face::Up, Mode::NoLock, 4096);
    assert_eq!(cells.len(), 30);
    assert!(cells.iter().all(|c| c[0] < 3));
    // Une origine non chargée ne donne rien, sans panique.
    assert!(layer(&grid, [5, 0, 5], Face::Up, Mode::NoLock, 4096).is_empty());
}

#[test]
fn mode_cycle() {
    let mut mode = Mode::NorthSouth;
    for _ in 0..6 {
        mode = mode.next();
    }
    assert_eq!(mode, Mode::NoLock);
    assert_eq!(mode.next(), Mode::NorthSouth);
    assert_eq!(Mode::NorthSouth.prev(), Mode::NoLock);
    for _ in 0..6 {
        mode = mode.prev();
    }
    assert_eq!(mode, Mode::NorthSouth);
    assert_eq!(Mode::from_u8(7), None);
    assert_eq!(Mode::from_u8(255), None);
    // Les codes vont de 0 à 6, dans l'ordre de §6.3, et le mode de départ est Sans verrou.
    let all = [
        Mode::NorthSouth,
        Mode::NorthSouthVertical,
        Mode::EastWest,
        Mode::EastWestVertical,
        Mode::Horizontal,
        Mode::Vertical,
        Mode::NoLock,
    ];
    for (code, mode) in all.into_iter().enumerate() {
        assert_eq!(mode.code(), code as u8);
        assert_eq!(Mode::from_u8(code as u8), Some(mode));
    }
    assert_eq!(Mode::DEFAULT, Mode::NoLock);
    assert_eq!(Mode::DEFAULT.code(), 6);
}

#[test]
fn mode_name_keys() {
    let keys: Vec<&str> = (0..7).map(|c| Mode::from_u8(c).unwrap().name_key()).collect();
    assert_eq!(
        keys,
        [
            "wands_for_horizon.mode.north_south",
            "wands_for_horizon.mode.north_south_vertical",
            "wands_for_horizon.mode.east_west",
            "wands_for_horizon.mode.east_west_vertical",
            "wands_for_horizon.mode.horizontal",
            "wands_for_horizon.mode.vertical",
            "wands_for_horizon.mode.no_lock",
        ]
    );
}

#[test]
fn tiers() {
    let items = [
        ("wands_for_horizon:stone_wand", Tier::Stone, 9, true),
        ("wands_for_horizon:iron_wand", Tier::Iron, 27, true),
        ("wands_for_horizon:diamond_wand", Tier::Diamond, 81, true),
        ("wands_for_horizon:netherite_wand", Tier::Netherite, 243, true),
        ("wands_for_horizon:unbreakable_wand", Tier::Unbreakable, 4096, false),
    ];
    for (id, tier, per_use, damageable) in items {
        assert_eq!(Tier::from_item(id), Some(tier), "{id}");
        assert_eq!(tier.per_use(), per_use, "{id}");
        assert_eq!(tier.damageable(), damageable, "{id}");
    }
    assert_eq!(Tier::from_item("minecraft:stick"), None);
    assert_eq!(Tier::from_item("wands_for_horizon:wooden_wand"), None);
    assert_eq!(Tier::from_item(""), None);
}

#[test]
fn limits() {
    assert_eq!(limit(Tier::Stone, Some(131), None), 9);
    assert_eq!(limit(Tier::Iron, Some(5), None), 4);
    assert_eq!(limit(Tier::Iron, Some(1), None), 0);
    assert_eq!(limit(Tier::Unbreakable, None, Some(5000)), 4096);
    assert_eq!(limit(Tier::Diamond, Some(1561), Some(10)), 10);
    // Une baguette à 0 de durabilité ne fait rien, sans dépassement de calcul.
    assert_eq!(limit(Tier::Iron, Some(0), None), 0);
    // Sans durabilité connue (créatif), seules les autres limites comptent.
    assert_eq!(limit(Tier::Netherite, None, None), 243);
    assert_eq!(limit(Tier::Netherite, None, Some(7)), 7);
    // L'incassable n'use rien : la durabilité n'entre pas dans le calcul.
    assert_eq!(limit(Tier::Unbreakable, Some(1), None), 4096);
    // Rien à payer : zéro.
    assert_eq!(limit(Tier::Stone, Some(131), Some(0)), 0);
}
