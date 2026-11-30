// Le moteur de Wands for Horizon : les couches, les modes, le paiement, l'annulation et l'aperçu. Il
// n'importe rien du jeu, pour se tester seul (tests/engine).

// Le code du jeu n'utilise pas encore ces éléments : les tâches suivantes les branchent. À retirer
// quand tout est utilisé.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};

/// Une case du monde : x, y, z.
pub type Pos = [i32; 3];

/// Un axe du monde : X d'ouest en est, Y vers le haut, Z du nord au sud.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    /// Le nom d'un axe dans l'état d'un bloc (`axis=x`).
    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        }
    }
}

/// Une face de bloc, par sa normale vers l'extérieur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Face {
    /// La face dont la normale est ce vecteur unitaire, `None` pour tout autre vecteur.
    pub fn from_normal(normal: Pos) -> Option<Face> {
        match normal {
            [0, -1, 0] => Some(Face::Down),
            [0, 1, 0] => Some(Face::Up),
            [0, 0, -1] => Some(Face::North),
            [0, 0, 1] => Some(Face::South),
            [-1, 0, 0] => Some(Face::West),
            [1, 0, 0] => Some(Face::East),
            _ => None,
        }
    }

    /// La normale de la face, vers l'extérieur du bloc.
    pub fn normal(self) -> Pos {
        match self {
            Face::Down => [0, -1, 0],
            Face::Up => [0, 1, 0],
            Face::North => [0, 0, -1],
            Face::South => [0, 0, 1],
            Face::West => [-1, 0, 0],
            Face::East => [1, 0, 0],
        }
    }

    /// L'axe de la normale : le plan de la face lui est perpendiculaire.
    pub fn axis(self) -> Axis {
        match self {
            Face::Down | Face::Up => Axis::Y,
            Face::North | Face::South => Axis::Z,
            Face::West | Face::East => Axis::X,
        }
    }

    /// Le nom d'une face dans l'état d'un bloc (`facing=north`).
    pub fn name(self) -> &'static str {
        match self {
            Face::Down => "down",
            Face::Up => "up",
            Face::North => "north",
            Face::South => "south",
            Face::West => "west",
            Face::East => "east",
        }
    }

    /// La face d'en face.
    pub fn opposite(self) -> Face {
        match self {
            Face::Down => Face::Up,
            Face::Up => Face::Down,
            Face::North => Face::South,
            Face::South => Face::North,
            Face::West => Face::East,
            Face::East => Face::West,
        }
    }

    /// La face suivante dans le sens des aiguilles d'une montre vu du dessus : nord, est, sud, ouest. Sans
    /// effet sur le haut et le bas.
    pub fn clockwise(self) -> Face {
        match self {
            Face::North => Face::East,
            Face::East => Face::South,
            Face::South => Face::West,
            Face::West => Face::North,
            vertical => vertical,
        }
    }

    /// La face suivante dans le sens inverse : nord, ouest, sud, est. Sans effet sur le haut et le bas.
    pub fn counter_clockwise(self) -> Face {
        match self {
            Face::North => Face::West,
            Face::West => Face::South,
            Face::South => Face::East,
            Face::East => Face::North,
            vertical => vertical,
        }
    }
}

/// Les sept modes de l'original (§6.3), dans son ordre, codés de 0 à 6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    NorthSouth,
    NorthSouthVertical,
    EastWest,
    EastWestVertical,
    Horizontal,
    Vertical,
    NoLock,
}

impl Mode {
    /// Tous les modes, dans l'ordre de leur code.
    const ALL: [Mode; 7] = [
        Mode::NorthSouth,
        Mode::NorthSouthVertical,
        Mode::EastWest,
        Mode::EastWestVertical,
        Mode::Horizontal,
        Mode::Vertical,
        Mode::NoLock,
    ];

    /// Le mode de départ de chaque joueur : Sans verrou.
    pub const DEFAULT: Mode = Mode::NoLock;

    pub fn from_u8(code: u8) -> Option<Mode> {
        Mode::ALL.get(usize::from(code)).copied()
    }

    pub fn code(self) -> u8 {
        self as u8
    }

    /// Le mode suivant, en boucle : après Sans verrou, Nord-Sud.
    pub fn next(self) -> Mode {
        Mode::ALL[(usize::from(self.code()) + 1) % Mode::ALL.len()]
    }

    /// Le mode précédent, en boucle : avant Nord-Sud, Sans verrou.
    pub fn prev(self) -> Mode {
        Mode::ALL[(usize::from(self.code()) + Mode::ALL.len() - 1) % Mode::ALL.len()]
    }

    /// Le mode après `notches` crans de molette (§5) : vers le bas (négatif), `next` à chaque cran ; vers le haut,
    /// `prev`. Les crans se réduisent d'abord modulo 7 : une valeur absurde (un périphérique détraqué) ne fait pas
    /// boucler une fois par cran.
    pub fn scroll(self, notches: i32) -> Mode {
        let len = Mode::ALL.len();
        // Le nombre de modes à avancer, vers le bas : de 0 à 6.
        let forward = (-i64::from(notches)).rem_euclid(len as i64) as usize;
        Mode::ALL[(usize::from(self.code()) + forward) % len]
    }

    /// La clé de langue du nom du mode (§6.3) : le jeu la traduit dans la langue du joueur.
    pub fn name_key(self) -> &'static str {
        match self {
            Mode::NorthSouth => "wands_for_horizon.mode.north_south",
            Mode::NorthSouthVertical => "wands_for_horizon.mode.north_south_vertical",
            Mode::EastWest => "wands_for_horizon.mode.east_west",
            Mode::EastWestVertical => "wands_for_horizon.mode.east_west_vertical",
            Mode::Horizontal => "wands_for_horizon.mode.horizontal",
            Mode::Vertical => "wands_for_horizon.mode.vertical",
            Mode::NoLock => "wands_for_horizon.mode.no_lock",
        }
    }

    /// Les axes que le mode autorise, avant de les restreindre au plan de la face (§6.3).
    fn allowed(self, face: Face) -> &'static [Axis] {
        match self {
            Mode::NorthSouth => &[Axis::Z],
            Mode::NorthSouthVertical => &[Axis::Y, Axis::Z],
            Mode::EastWest => &[Axis::X],
            Mode::EastWestVertical => &[Axis::X, Axis::Y],
            // X et Z, sauf sur un sol ou un plafond, où le mode ne fait rien.
            Mode::Horizontal if face.axis() == Axis::Y => &[],
            Mode::Horizontal => &[Axis::X, Axis::Z],
            Mode::Vertical => &[Axis::Y],
            Mode::NoLock => &[Axis::X, Axis::Y, Axis::Z],
        }
    }
}

/// Les axes que suit le parcours d'une couche : ceux que le mode autorise et qui sont dans le plan de la
/// face, dans l'ordre X, Y, Z. Vide quand le mode ne fait rien sur cette face.
pub fn axes(mode: Mode, face: Face) -> Vec<Axis> {
    [Axis::X, Axis::Y, Axis::Z]
        .into_iter()
        .filter(|&axis| axis != face.axis() && mode.allowed(face).contains(&axis))
        .collect()
}

/// Ce que le parcours demande au monde. `None` veut dire « pas chargé » : le parcours s'y arrête.
pub trait LayerView {
    /// La case `pos` est-elle du même type de bloc que le bloc visé ?
    fn same_type(&self, pos: Pos) -> Option<bool>;
    /// La case `pos`, celle de devant une case de la couche (c + n), est-elle libre (§7.3), sans tenir
    /// compte des objets disponibles ?
    fn front_free(&self, pos: Pos) -> Option<bool>;
}

/// Les voisines par une arête, dans l'ordre fixe : +X, −X, +Y, −Y, +Z, −Z.
const NEIGHBOURS: [(Axis, Pos); 6] = [
    (Axis::X, [1, 0, 0]),
    (Axis::X, [-1, 0, 0]),
    (Axis::Y, [0, 1, 0]),
    (Axis::Y, [0, -1, 0]),
    (Axis::Z, [0, 0, 1]),
    (Axis::Z, [0, 0, -1]),
];

fn add(a: Pos, b: Pos) -> Pos {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// La couche de §6.2 : un parcours en largeur depuis `origin`, dans le plan de `face`, par les arêtes et
/// sur les axes de `axes(mode, face)` (aucune case si le mode ne fait rien sur cette face). Une case
/// entre si son bloc est du même type et si la case devant elle est libre ; l'origine suit la même règle.
/// Le parcours ne traverse pas une case qui n'entre pas, s'arrête sur une case pas chargée, et rend au
/// plus `limit` cases, les plus proches d'abord, dans un ordre fixe : le client et le serveur trouvent
/// la même liste.
pub fn layer(view: &dyn LayerView, origin: Pos, face: Face, mode: Mode, limit: usize) -> Vec<Pos> {
    let mut cells = Vec::new();
    let allowed = axes(mode, face);
    // Aucun axe ne reste : le mode ne fait rien sur cette face, pas même l'origine.
    if limit == 0 || allowed.is_empty() {
        return cells;
    }
    let normal = face.normal();
    let steps: Vec<Pos> =
        NEIGHBOURS.iter().filter(|(axis, _)| allowed.contains(axis)).map(|&(_, step)| step).collect();
    let enters = |pos: Pos| view.same_type(pos) == Some(true) && view.front_free(add(pos, normal)) == Some(true);

    // Chaque case n'est demandée qu'une fois, qu'elle entre ou non.
    let mut seen: HashSet<Pos> = HashSet::new();
    let mut queue: VecDeque<Pos> = VecDeque::new();
    seen.insert(origin);
    if enters(origin) {
        cells.push(origin);
        // L'origine compte dans la limite : à 1, elle est la seule case.
        if cells.len() >= limit {
            return cells;
        }
        queue.push_back(origin);
    }
    while let Some(cell) = queue.pop_front() {
        for &step in &steps {
            let next = add(cell, step);
            if !seen.insert(next) || !enters(next) {
                continue;
            }
            cells.push(next);
            if cells.len() >= limit {
                return cells;
            }
            queue.push_back(next);
        }
    }
    cells
}

/// Les cinq baguettes, de la pierre à l'incassable (§4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tier {
    Stone,
    Iron,
    Diamond,
    Netherite,
    Unbreakable,
}

impl Tier {
    /// La baguette d'un id d'objet `wands_for_horizon:*_wand`, `None` pour tout autre objet.
    pub fn from_item(id: &str) -> Option<Tier> {
        match id {
            "wands_for_horizon:stone_wand" => Some(Tier::Stone),
            "wands_for_horizon:iron_wand" => Some(Tier::Iron),
            "wands_for_horizon:diamond_wand" => Some(Tier::Diamond),
            "wands_for_horizon:netherite_wand" => Some(Tier::Netherite),
            "wands_for_horizon:unbreakable_wand" => Some(Tier::Unbreakable),
            _ => None,
        }
    }

    /// Les blocs par coup. L'incassable est plafonnée à 4096, la valeur de l'original (§6.4).
    pub fn per_use(self) -> usize {
        match self {
            Tier::Stone => 9,
            Tier::Iron => 27,
            Tier::Diamond => 81,
            Tier::Netherite => 243,
            Tier::Unbreakable => 4096,
        }
    }

    /// La baguette s'use-t-elle ? Seule l'incassable ne s'use pas.
    pub fn damageable(self) -> bool {
        self != Tier::Unbreakable
    }
}

/// La limite `N` d'un coup (§6.4) : le plus petit des blocs par coup, de la durabilité restante moins 1
/// (la baguette ne se casse jamais elle-même) et, pour la pose, du nombre de blocs payables. `None` veut
/// dire « pas de limite de ce côté » : la durabilité en créatif, ou la casse, qui ne se paie pas. La
/// durabilité n'entre pas dans le calcul d'une baguette qui ne s'use pas.
pub fn limit(tier: Tier, durability_left: Option<u32>, affordable: Option<usize>) -> usize {
    let mut n = tier.per_use();
    if tier.damageable() {
        if let Some(left) = durability_left {
            n = n.min(left.saturating_sub(1) as usize);
        }
    }
    if let Some(affordable) = affordable {
        n = n.min(affordable);
    }
    n
}

// ---------------------------------------------------------------------------------------------
// Les blocs de construction, l'état posé et le paiement (§7.0 à §7.2, §7.4)
// ---------------------------------------------------------------------------------------------

/// Les barrières, vitres et murets sont-ils des blocs de construction (§7.0) ? Seulement si leurs connexions sont
/// exactement celles d'une pose à la main ; sinon ces familles sont refusées. Elles sont ouvertes : `connections` les
/// calcule comme `getStateForPlacement` de vanilla, et les scénarios `place_fence_*` du jeu de test comparent chaque
/// case à une pose à la main (tâche 11).
pub const CONNECTED_ENABLED: bool = true;

/// La famille d'un bloc : ce que le mod sait calculer de son état.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Un bloc plein ou un pilier : au plus `axis` ou `facing`, et `waterlogged`.
    Plain,
    Stairs,
    Slab,
    Leaves,
    /// Herbe, mycélium, podzol : `snowy`.
    Grassy,
    /// Barrières, vitres et murets : leurs connexions (§7.0).
    Connected,
}

/// Ce que le jeu dit d'un bloc : son id, son état par défaut et ce qu'il faut pour le juger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockInfo {
    /// L'id du bloc, par exemple `minecraft:stone`. Pour un bloc de construction, c'est aussi celui de son
    /// objet.
    pub id: String,
    /// Les propriétés de l'état, nom puis valeur, avec leurs valeurs par défaut quand le bloc est celui
    /// que l'on va poser.
    pub props: Vec<(String, String)>,
    /// Sa forme de collision est-elle un cube plein ? Un fait fourni par le jeu.
    pub full_cube: bool,
    pub family: Family,
    pub has_block_entity: bool,
}

impl BlockInfo {
    /// La valeur d'une propriété, `None` si le bloc ne l'a pas.
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.props.iter().find(|(k, _)| k == key).map(|(_, value)| value.as_str())
    }
}

/// Les formes d'escalier que `stairs_shape` sait rendre.
const STAIRS_SHAPES: [&str; 5] = ["straight", "inner_left", "inner_right", "outer_left", "outer_right"];

/// La propriété `key` de valeur `value` est-elle dans la liste que le mod sait calculer (§7.0) ?
fn property_allowed(family: Family, key: &str, value: &str) -> bool {
    match key {
        "axis" => matches!(value, "x" | "y" | "z"),
        "facing" => matches!(value, "north" | "south" | "west" | "east"),
        "half" => matches!(value, "top" | "bottom"),
        "shape" => STAIRS_SHAPES.contains(&value),
        "type" => matches!(value, "top" | "bottom" | "double"),
        "waterlogged" | "persistent" | "snowy" => matches!(value, "true" | "false"),
        "distance" => matches!(value, "1" | "2" | "3" | "4" | "5" | "6" | "7"),
        "north" | "east" | "south" | "west" | "up" => {
            CONNECTED_ENABLED
                && family == Family::Connected
                && matches!(value, "true" | "false" | "none" | "low" | "tall")
        }
        _ => false,
    }
}

/// Un bloc de construction (§7.0) : sans entité de bloc, sans besoin de support, et dont chaque propriété
/// d'état est dans la liste que le mod sait calculer. Un cube plein est exigé pour `Plain`, `Leaves` et
/// `Grassy` : un bloc qui n'en est pas un (torche, plante, tapis) a besoin d'un support. Les escaliers, les dalles et
/// les blocs à connexions ne sont pas des cubes pleins, mais tiennent seuls. `Connected` suit `CONNECTED_ENABLED`.
pub fn is_building_block(b: &BlockInfo) -> bool {
    if b.has_block_entity {
        return false;
    }
    let shape_ok = match b.family {
        Family::Plain | Family::Leaves | Family::Grassy => b.full_cube,
        Family::Stairs | Family::Slab => true,
        Family::Connected => CONNECTED_ENABLED,
    };
    shape_ok && b.props.iter().all(|(key, value)| property_allowed(b.family, key, value))
}

/// Les propriétés à écrire pour le bloc `placed` posé contre `target` (§7.2), en plus de son état par
/// défaut ; seules celles du bloc posé et de la liste permise sortent, rien d'autre n'est jamais copié.
/// - `axis`, `facing`, `half` et `type` viennent de `target` quand il a la même propriété. Sinon elles se
///   calculent comme une pose à la main : `axis` est celui de `face`, `facing` des escaliers est `look`, et
///   celui d'un autre bloc (citrouille sculptée) est l'opposé de `look` : il regarde le joueur ;
///   `half` et `type` valent « haut » contre une face du dessous, ou sur une face latérale quand le point
///   visé est dans la moitié haute (`upper_hit`), sinon « bas ».
/// - `waterlogged` : vrai si la case contenait une source d'eau, sauf pour une dalle double.
/// - feuilles : `persistent=true`, `distance=1`. `snowy` : `snow_above`.
/// - `shape` et les connexions ne sortent pas : elles dépendent des voisins (`stairs_shape`, `connections`).
///
/// `look` est l'une des quatre faces horizontales.
pub fn placed_props(
    target: &BlockInfo,
    placed: &BlockInfo,
    face: Face,
    look: Face,
    upper_hit: bool,
    water_source: bool,
    snow_above: bool,
) -> Vec<(String, String)> {
    let half = if face == Face::Down || (face != Face::Up && upper_hit) { "top" } else { "bottom" };
    let facing = if placed.family == Family::Stairs { look } else { look.opposite() };
    let flag = |on: bool| if on { "true" } else { "false" };
    let mut out: Vec<(String, String)> = Vec::new();
    for (key, _) in &placed.props {
        // La valeur de la cible, si elle a la propriété et qu'elle est de celles que le mod comprend.
        let copied = target.prop(key).filter(|value| property_allowed(target.family, key, value));
        let value = match key.as_str() {
            "axis" => copied.unwrap_or(face.axis().name()),
            "facing" => copied.unwrap_or(facing.name()),
            "half" | "type" => copied.unwrap_or(half),
            "waterlogged" => flag(water_source),
            "persistent" => "true",
            "distance" => "1",
            "snowy" => flag(snow_above),
            _ => continue,
        };
        out.push((key.clone(), value.to_string()));
    }
    // Une dalle double ne contient pas d'eau.
    if out.iter().any(|(key, value)| key == "type" && value == "double") {
        for (_, value) in out.iter_mut().filter(|(key, _)| key == "waterlogged") {
            *value = "false".to_string();
        }
    }
    out
}

/// La forme d'un escalier de sens `facing` et de moitié `half`, d'après ses voisins, comme
/// `StairBlock.getStairsShape` de vanilla. Chaque voisin est un escalier (sens, moitié) ou `None` : `front`
/// est la case dans le sens de `facing`, `back` la case derrière, `left` et `right` celles de côté, vues
/// depuis l'arrière de l'escalier vers l'avant (gauche = sens inverse des aiguilles d'une montre).
/// - Un escalier de la même moitié devant, sur l'autre axe, fait un coin extérieur, sauf si la case de
///   l'autre côté de lui porte le même escalier que le nôtre.
/// - Sinon, la même chose derrière fait un coin intérieur.
/// - Sinon, droit.
pub fn stairs_shape(
    facing: Face,
    half: &str,
    front: Option<(Face, String)>,
    back: Option<(Face, String)>,
    left: Option<(Face, String)>,
    right: Option<(Face, String)>,
) -> &'static str {
    let left_of = facing.counter_clockwise();
    // Le sens d'un voisin de la même moitié et d'un autre axe : celui qui peut faire un coin.
    let turning = |neighbour: &Option<(Face, String)>| match neighbour {
        Some((dir, h)) if h == half && dir.axis() != facing.axis() => Some(*dir),
        _ => None,
    };
    // La case de côté vers `dir` (un côté de l'escalier) porte-t-elle le même escalier que le nôtre ?
    let blocked = |dir: Face| {
        let cell = if dir == left_of { &left } else { &right };
        matches!(cell, Some((f, h)) if *f == facing && h == half)
    };
    if let Some(dir) = turning(&front) {
        if !blocked(dir.opposite()) {
            return if dir == left_of { "outer_left" } else { "outer_right" };
        }
    }
    if let Some(dir) = turning(&back) {
        if !blocked(dir) {
            return if dir == left_of { "inner_left" } else { "inner_right" };
        }
    }
    "straight"
}

// ---------------------------------------------------------------------------------------------
// Les connexions des barrières, vitres et murets (§7.0, §7.2)
// ---------------------------------------------------------------------------------------------

/// Les quatre faces horizontales d'une case, dans l'ordre des propriétés `north`, `east`, `south`, `west`.
pub const CONNECTION_FACES: [Face; 4] = [Face::North, Face::East, Face::South, Face::West];

/// La sorte d'un bloc à connexions : `wooden_fence` (barrière en bois), `fence` (barrière du Nether), `pane` (vitre,
/// barreaux) ou `wall` (muret), d'après ses tags (`minecraft:fences`, `minecraft:wooden_fences`, `minecraft:walls`,
/// `minecraft:bars`) et son id. Les vitres n'ont aucun tag dans ce jeu : leur id finit par `glass_pane`. Seuls les
/// blocs de vanilla (`minecraft:`) en sont : un bloc d'un autre mod peut avoir d'autres règles de connexion, que le mod
/// ne connaît pas. `None` pour tout autre bloc.
pub fn connected_kind(
    id: &str,
    in_fences: bool,
    in_wooden_fences: bool,
    in_walls: bool,
    in_bars: bool,
) -> Option<&'static str> {
    if !id.starts_with("minecraft:") {
        return None;
    }
    if in_fences {
        Some(if in_wooden_fences { "wooden_fence" } else { "fence" })
    } else if in_walls {
        Some("wall")
    } else if in_bars || id.ends_with("glass_pane") {
        Some("pane")
    } else {
        None
    }
}

/// Ce que le jeu dit d'un voisin horizontal de la case posée : de quoi juger s'il s'y joint, comme
/// `FenceBlock.connectsTo`, `IronBarsBlock.attachsTo` et `WallBlock.connectsTo` de vanilla.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NeighbourInfo {
    /// `isFaceSturdy` : sa face tournée vers la case est pleine.
    pub sturdy: bool,
    /// `Block.isExceptionForConnection` : feuilles, barrière invisible, citrouilles, pastèque, shulkers. Ils sont
    /// pleins, mais ne se joignent à personne.
    pub exception: bool,
    /// Une barrière (tag `minecraft:fences`) : `Some(en bois)`.
    pub fence: Option<bool>,
    /// Un portillon : `Some(son facing)`.
    pub gate: Option<Face>,
    /// Une vitre ou des barreaux (`IronBarsBlock`).
    pub pane: bool,
    /// Un muret (tag `minecraft:walls`).
    pub wall: bool,
}

/// Ce que le jeu dit du bloc au-dessus de la case, pour un muret : la hauteur de ses côtés et son poteau en dépendent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AboveInfo {
    /// C'est un muret dont `up` est vrai.
    pub wall_up: bool,
    /// Il est du tag `minecraft:wall_post_override` (torche, panneau, plaque, bannière…).
    pub post_override: bool,
    /// Le dessous de sa forme de collision (`getFaceShape(DOWN)`) : les rectangles `[x0, z0, x1, z1]`, en coordonnées
    /// du bloc, de ses boîtes qui touchent le bas du bloc. Vide pour de l'air ou une forme qui ne touche pas le bas.
    pub bottom: Vec<[f64; 4]>,
}

/// Les bandes que `WallBlock` teste sous le bloc du dessus, `[x0, z0, x1, z1]` : celle de chaque côté (nord, est, sud,
/// ouest), puis celle du poteau.
const WALL_SIDE_STRIPS: [[f64; 4]; 4] = [
    [0.4375, 0.0, 0.5625, 0.5625],
    [0.4375, 0.4375, 1.0, 0.5625],
    [0.4375, 0.4375, 0.5625, 1.0],
    [0.0, 0.4375, 0.5625, 0.5625],
];
const WALL_POST_STRIP: [f64; 4] = [0.4375, 0.4375, 0.5625, 0.5625];

/// L'union des rectangles `rects` couvre-t-elle toute la bande `strip` ? Comme `isCovered` de `WallBlock`, qui teste
/// qu'aucun morceau de la bande ne reste hors de la forme.
pub fn covers(rects: &[[f64; 4]], strip: [f64; 4]) -> bool {
    const EPS: f64 = 1e-7;
    let [x0, z0, x1, z1] = strip;
    // Les coordonnées où la couverture peut changer, dans la bande.
    let cuts = |lo: f64, hi: f64, pick: &dyn Fn(&[f64; 4]) -> [f64; 2]| {
        let mut cuts = vec![lo, hi];
        cuts.extend(rects.iter().flat_map(|rect| pick(rect)).filter(|v| *v > lo + EPS && *v < hi - EPS));
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < EPS);
        cuts
    };
    let xs = cuts(x0, x1, &|r| [r[0], r[2]]);
    let zs = cuts(z0, z1, &|r| [r[1], r[3]]);
    // Chaque morceau de la bande doit être dans un rectangle : son centre le dit.
    xs.windows(2).all(|x| {
        zs.windows(2).all(|z| {
            let (cx, cz) = ((x[0] + x[1]) / 2.0, (z[0] + z[1]) / 2.0);
            rects.iter().any(|r| r[0] <= cx && cx <= r[2] && r[1] <= cz && cz <= r[3])
        })
    })
}

/// `FenceGateBlock.connectsToDirection` : un portillon de sens `facing` se joint à ce qui est de son côté `toward`,
/// la direction qui va de lui vers la case, quand son battant est dans l'axe : c'est le cas si `facing` et la
/// direction tournée d'un quart sont sur le même axe.
fn gate_joins(facing: Face, toward: Face) -> bool {
    facing.axis() == toward.clockwise().axis()
}

/// La hauteur d'un côté de muret et son poteau (`WallBlock.updateShape`) : un côté joint est haut si le bloc du dessus
/// couvre sa bande, bas sinon ; le poteau est levé quand les côtés ne forment pas une ligne droite, ou que le dessus
/// l'impose.
fn wall_props(joined: [bool; 4], above: &AboveInfo) -> Vec<(String, String)> {
    #[derive(Clone, Copy, PartialEq)]
    enum Side {
        None,
        Low,
        Tall,
    }
    let sides: Vec<Side> = joined
        .iter()
        .zip(WALL_SIDE_STRIPS)
        .map(|(&joined, strip)| match (joined, covers(&above.bottom, strip)) {
            (false, _) => Side::None,
            (true, false) => Side::Low,
            (true, true) => Side::Tall,
        })
        .collect();
    let [north, east, south, west] = [sides[0], sides[1], sides[2], sides[3]];
    let none = |side: Side| side == Side::None;
    // Le poteau est levé sans côté du tout, ou quand un côté n'a pas son opposé : un coin, un bout, un T.
    let alone = none(north) && none(east) && none(south) && none(west);
    let straight = !(alone || none(north) != none(south) || none(east) != none(west));
    let up = if above.wall_up {
        true
    } else if !straight {
        true
    } else if (north == Side::Tall && south == Side::Tall) || (east == Side::Tall && west == Side::Tall) {
        false
    } else {
        above.post_override || covers(&above.bottom, WALL_POST_STRIP)
    };
    let name = |side: Side| match side {
        Side::None => "none",
        Side::Low => "low",
        Side::Tall => "tall",
    };
    CONNECTION_FACES
        .iter()
        .zip(&sides)
        .map(|(face, &side)| (face.name().to_string(), name(side).to_string()))
        .chain([("up".to_string(), up.to_string())])
        .collect()
}

/// Les propriétés de connexion d'un bloc de sorte `family_id` (voir `connected_kind`) posé dans une case dont les
/// voisins horizontaux (nord, est, sud, ouest : `CONNECTION_FACES`) et le bloc du dessus sont ceux-ci, comme
/// `getStateForPlacement` de vanilla :
/// - barrière : `true` ou `false` par côté. Elle se joint à une face pleine (hors exceptions), à une barrière de la même
///   sorte (bois avec bois) et à un portillon qui lui présente son bout ;
/// - vitre : `true` ou `false` par côté. Elle se joint à une face pleine (hors exceptions), aux vitres, aux barreaux et aux
///   murets ;
/// - muret : `none`, `low` ou `tall` par côté, puis `up`. Il se joint à tout ce que joint la vitre, et aussi aux
///   portillons de bout.
///
/// Rien pour une sorte inconnue. La forme d'une pose à la main est écrite telle quelle ; ce que le jeu met ensuite à jour
/// chez les voisins n'en fait pas partie.
pub fn connections(family_id: &str, neighbours: [NeighbourInfo; 4], above: &AboveInfo) -> Vec<(String, String)> {
    if !matches!(family_id, "wooden_fence" | "fence" | "pane" | "wall") {
        return Vec::new();
    }
    let joined: Vec<bool> = neighbours
        .iter()
        .zip(CONNECTION_FACES)
        .map(|(n, face)| {
            let full = !n.exception && n.sturdy;
            let gate = n.gate.is_some_and(|facing| gate_joins(facing, face.opposite()));
            match family_id {
                "wooden_fence" => full || n.fence == Some(true) || gate,
                "fence" => full || n.fence == Some(false) || gate,
                "pane" => full || n.pane || n.wall,
                _ => n.wall || full || n.pane || gate,
            }
        })
        .collect();
    if family_id == "wall" {
        return wall_props([joined[0], joined[1], joined[2], joined[3]], above);
    }
    CONNECTION_FACES.iter().zip(joined).map(|(face, on)| (face.name().to_string(), on.to_string())).collect()
}

/// Le bloc à poser, l'objet qui le paie et ce que coûte une case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub block: String,
    pub item: String,
    pub cost: u32,
}

/// Les blocs d'herbe et assimilés (§7.1) : sans leur objet, la baguette pose de la terre.
const GRASSY_BLOCKS: [&str; 3] = ["minecraft:grass_block", "minecraft:mycelium", "minecraft:podzol"];

/// Quel bloc poser (§7.1). Rien si la cible n'est pas un bloc de construction : la baguette ne fait rien
/// et le contour n'apparaît pas. Sinon :
/// 1. le bloc de construction de la main gauche ;
/// 2. de la terre, si la cible est de l'herbe, du mycélium ou du podzol et que le joueur n'a pas cet objet
///    (`has_item`) ;
/// 3. la cible elle-même, avec son objet (le même id : pour un bloc de construction, bloc et objet
///    portent le même).
///
/// Le coût est de 1 objet par case, et de 2 pour une dalle posée sur une dalle double (§7.5).
pub fn choose(target: &BlockInfo, offhand: Option<&BlockInfo>, has_item: &dyn Fn(&str) -> bool) -> Option<Choice> {
    if !is_building_block(target) {
        return None;
    }
    let (block, family) = match offhand {
        Some(held) if is_building_block(held) => (held.id.as_str(), held.family),
        _ if GRASSY_BLOCKS.contains(&target.id.as_str()) && !has_item(&target.id) => {
            ("minecraft:dirt", Family::Plain)
        }
        _ => (target.id.as_str(), target.family),
    };
    let double = family == Family::Slab && target.prop("type") == Some("double");
    Some(Choice { block: block.to_string(), item: block.to_string(), cost: if double { 2 } else { 1 } })
}

/// Combien de cases le joueur peut payer entièrement : `available` objets, `cost` par case, au plus
/// `cells`. Une case à moitié payée n'est pas posée : 1 dalle pour une dalle double, c'est 0 case. C'est ce
/// nombre qui limite le coup (`limit`), pour la pose comme pour l'aperçu.
pub fn affordable(cost: u32, available: u32, cells: usize) -> usize {
    if cost == 0 {
        return cells;
    }
    cells.min((available / cost) as usize)
}

// ---------------------------------------------------------------------------------------------
// Les règles de casse et les minerais (§8.1 à §8.3)
// ---------------------------------------------------------------------------------------------

/// Les tags de bloc des minerais vanilla (§8.3). Ils servent quand le tag commun `c:ores` n'existe pas ;
/// les deux minerais du Nether n'ont aucun de ces tags, ils sont dans `NETHER_ORES`.
pub const ORE_TAGS: &[&str] = &[
    "minecraft:coal_ores",
    "minecraft:iron_ores",
    "minecraft:copper_ores",
    "minecraft:gold_ores",
    "minecraft:redstone_ores",
    "minecraft:emerald_ores",
    "minecraft:lapis_ores",
    "minecraft:diamond_ores",
];

/// Les deux minerais du Nether, reconnus par leur id (§8.3).
pub const NETHER_ORES: [&str; 2] = ["minecraft:nether_quartz_ore", "minecraft:nether_gold_ore"];

/// Le bloc `id`, de tags `tags` (leurs ids, par exemple `c:ores`), est-il un minerai (§8.3) ? Oui si l'un
/// de ses tags est `c:ores` ou l'un des `ORE_TAGS`, ou si son id est l'un des deux minerais du Nether.
pub fn is_ore(id: &str, tags: &[String]) -> bool {
    NETHER_ORES.contains(&id) || tags.iter().any(|tag| tag == "c:ores" || ORE_TAGS.contains(&tag.as_str()))
}

/// Les quatre outils vanilla du matériau de la baguette (§8.2), dans l'ordre : pioche, hache, pelle, houe.
/// L'incassable compte comme de la netherite.
pub fn vanilla_tools(tier: Tier) -> [&'static str; 4] {
    match tier {
        Tier::Stone => [
            "minecraft:stone_pickaxe",
            "minecraft:stone_axe",
            "minecraft:stone_shovel",
            "minecraft:stone_hoe",
        ],
        Tier::Iron => [
            "minecraft:iron_pickaxe",
            "minecraft:iron_axe",
            "minecraft:iron_shovel",
            "minecraft:iron_hoe",
        ],
        Tier::Diamond => [
            "minecraft:diamond_pickaxe",
            "minecraft:diamond_axe",
            "minecraft:diamond_shovel",
            "minecraft:diamond_hoe",
        ],
        Tier::Netherite | Tier::Unbreakable => [
            "minecraft:netherite_pickaxe",
            "minecraft:netherite_axe",
            "minecraft:netherite_shovel",
            "minecraft:netherite_hoe",
        ],
    }
}

/// Les blocs dont le butin de Toucher de soie n'est pas le bloc lui-même (§8.3) : le gisement
/// d'améthyste et l'ardoise des abîmes renforcée ne rendent rien, un bloc infesté rend le bloc sain.
/// La baguette ne les casse pas : elle créerait un objet que la survie ne peut pas obtenir. Le joueur les
/// mine à la main, comme d'habitude. `INFESTED_PREFIX` couvre toute la famille `minecraft:infested_*`.
const NO_SELF_DROP: [&str; 2] = ["minecraft:budding_amethyst", "minecraft:reinforced_deepslate"];
const INFESTED_PREFIX: &str = "minecraft:infested_";

/// Le Toucher de soie rendrait-il autre chose que ce bloc (voir `NO_SELF_DROP`) ?
fn silk_touch_drop_differs(id: &str) -> bool {
    NO_SELF_DROP.contains(&id) || id.starts_with(INFESTED_PREFIX)
}

/// La baguette casse-t-elle ce bloc (§8.1) ? Il faut un bloc de construction ou un minerai (`ore`),
/// récoltable par la baguette (`harvestable`, fourni par la vue d'après la règle du bon outil), de dureté
/// non négative, et sans entité de bloc : un coffre ne se casse jamais, même passé pour un minerai. Les
/// blocs dont le Toucher de soie ne rend pas le bloc lui-même (`silk_touch_drop_differs`) sont refusés.
pub fn breakable(b: &BlockInfo, ore: bool, hardness: f32, harvestable: bool) -> bool {
    (is_building_block(b) || ore)
        && harvestable
        && hardness >= 0.0
        && !b.has_block_entity
        && !silk_touch_drop_differs(&b.id)
}

/// Le nombre d'objets du bloc lui-même que rend un bloc de construction cassé (§8.3) : 2 pour une dalle
/// double (`type=double`), 1 sinon.
pub fn self_drop_count(props: &[(String, String)]) -> u32 {
    if props.iter().any(|(key, value)| key == "type" && value == "double") { 2 } else { 1 }
}

// ---------------------------------------------------------------------------------------------
// L'historique et le plan d'annulation (§9)
// ---------------------------------------------------------------------------------------------

/// Une case posée par un coup de baguette : de quoi savoir si elle contient encore le bloc, et ce qu'elle
/// a coûté.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub pos: Pos,
    /// Le bloc posé.
    pub block: String,
    /// L'orientation posée (§7.2) : `facing`, `half`, `type`, `axis`…
    pub orient: Vec<(String, String)>,
    /// L'objet payé pour cette case.
    pub item: String,
    /// Combien d'objets elle a coûté : 1, ou 2 pour une dalle posée sur une dalle double (§7.5).
    pub cost: u32,
    /// La source d'eau ou de lave que la case contenait avant la pose, à remettre (#49).
    pub fluid: Option<String>,
}

/// Une case cassée par un coup de baguette : de quoi la remettre, et ce que la casse a rendu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub pos: Pos,
    /// Le bloc cassé.
    pub block: String,
    /// L'orientation notée (§7.2), pour le remettre.
    pub orient: Vec<(String, String)>,
    /// L'objet que la casse a rendu.
    pub item: String,
    /// Combien : 1 objet du bloc, 2 pour une dalle double (`self_drop_count`).
    pub given: u32,
    /// Un minerai n'est jamais remis, et rien n'est repris pour lui (§9).
    pub ore: bool,
}

/// Un coup de baguette, noté avec sa dimension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Place { dim: String, cells: Vec<Placed> },
    Break { dim: String, cells: Vec<Broken> },
}

impl Action {
    /// La dimension du coup.
    pub fn dim(&self) -> &str {
        match self {
            Action::Place { dim, .. } | Action::Break { dim, .. } => dim,
        }
    }
}

/// Combien de coups un joueur peut annuler (§9).
const HISTORY_SIZE: usize = 10;

/// Les derniers coups d'un joueur, du plus ancien au plus récent. Il vit en mémoire sur le serveur : un
/// nouveau joueur, une reconnexion ou un redémarrage le repart de zéro.
#[derive(Debug, Default)]
pub struct History {
    actions: VecDeque<Action>,
}

impl History {
    /// Note un coup. Au-delà de 10, le plus ancien est oublié.
    pub fn push(&mut self, action: Action) {
        if self.actions.len() == HISTORY_SIZE {
            self.actions.pop_front();
        }
        self.actions.push_back(action);
    }

    /// Reprend le coup le plus récent, s'il est dans la dimension `dim`. S'il est dans une autre, rien n'est
    /// rendu et il reste noté : U ne saute pas vers un coup plus ancien, et ne jette pas celui-là.
    pub fn pop(&mut self, dim: &str) -> Option<Action> {
        if self.actions.back()?.dim() != dim {
            return None;
        }
        self.actions.pop_back()
    }

    /// Oublie tout.
    pub fn clear(&mut self) {
        self.actions.clear();
    }
}

/// Ce que l'annulation lit du monde.
pub trait UndoView {
    /// La case de `p` contient-elle encore le bloc posé, avec le même type et la même orientation ? La
    /// forme d'un escalier ou les connexions ont pu changer : ça ne compte pas (§9).
    fn still_there(&self, p: &Placed) -> bool;
    /// La case est-elle libre (§7.3) pour y remettre un bloc ?
    fn free(&self, pos: Pos) -> bool;
}

/// Ce que l'annulation d'un coup change. Le serveur l'applique ; il peut retirer de `restore` les cases
/// que l'inventaire ne paie pas (§9), et baisse alors `done` d'autant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoPlan {
    /// Les cases à vider, avec la source de liquide à y remettre.
    pub remove: Vec<(Pos, Option<String>)>,
    /// Les objets à rendre, par objet. Vide en créatif.
    pub refund: Vec<(String, u32)>,
    /// Les cases à remettre : position, bloc et orientation.
    pub restore: Vec<(Pos, String, Vec<(String, String)>)>,
    /// Les objets à reprendre, par objet. Vide en créatif.
    pub take: Vec<(String, u32)>,
    /// Les cases annulées.
    pub done: usize,
    /// Les cases du coup, ignorées comprises.
    pub total: usize,
}

/// Ajoute `count` à l'objet `item` de `list`, qui garde l'ordre de première apparition.
fn add_count(list: &mut Vec<(String, u32)>, item: &str, count: u32) {
    match list.iter_mut().find(|(known, _)| known == item) {
        Some((_, sum)) => *sum += count,
        None => list.push((item.to_string(), count)),
    }
}

/// Le plan pour annuler `action` (§9), d'après ce que `view` voit du monde.
/// - Une pose : chaque case qui contient encore le bloc posé est vidée, et son coût rendu. Une case
///   modifiée depuis est ignorée, sans rien rendre.
/// - Une casse : chaque case libre qui n'est pas un minerai reçoit son bloc, et ce que la casse avait
///   rendu est repris. Un minerai n'est jamais remis ni repris : il compte dans `total`, pas dans `done`.
/// - En créatif, rien n'est rendu ni repris.
pub fn undo_plan(action: &Action, view: &dyn UndoView, creative: bool) -> UndoPlan {
    let mut plan = UndoPlan {
        remove: Vec::new(),
        refund: Vec::new(),
        restore: Vec::new(),
        take: Vec::new(),
        done: 0,
        total: 0,
    };
    match action {
        Action::Place { cells, .. } => {
            plan.total = cells.len();
            for cell in cells.iter().filter(|cell| view.still_there(cell)) {
                plan.remove.push((cell.pos, cell.fluid.clone()));
                if !creative {
                    add_count(&mut plan.refund, &cell.item, cell.cost);
                }
            }
            plan.done = plan.remove.len();
        }
        Action::Break { cells, .. } => {
            plan.total = cells.len();
            for cell in cells.iter().filter(|cell| !cell.ore && view.free(cell.pos)) {
                plan.restore.push((cell.pos, cell.block.clone(), cell.orient.clone()));
                if !creative {
                    add_count(&mut plan.take, &cell.item, cell.given);
                }
            }
            plan.done = plan.restore.len();
        }
    }
    plan
}

// ---------------------------------------------------------------------------------------------
// Les textes du joueur : une clé de langue et ses arguments, que le jeu traduit dans la langue de celui qui lit
// ---------------------------------------------------------------------------------------------

/// Le texte sous le viseur : le nom du mode, puis ce que la baguette ferait.
pub const KEY_HUD_COUNTS: &str = "wands_for_horizon.hud.counts";
pub const KEY_HUD_PLACE: &str = "wands_for_horizon.hud.place";
pub const KEY_HUD_BREAK: &str = "wands_for_horizon.hud.break";
pub const KEY_HUD_MISSING: &str = "wands_for_horizon.hud.missing";
pub const KEY_HUD_NOTHING: &str = "wands_for_horizon.hud.nothing";
/// « Baguette usée », sous le viseur et dans la barre d'action.
pub const KEY_WORN: &str = "wands_for_horizon.worn";
/// Les messages de l'annulation, dans la barre d'action.
pub const KEY_UNDO_DONE: &str = "wands_for_horizon.undo.done";
pub const KEY_UNDO_PARTIAL: &str = "wands_for_horizon.undo.partial";
pub const KEY_UNDO_NOTHING: &str = "wands_for_horizon.undo.nothing";
/// L'infobulle d'une baguette : la ligne du mode, celle des commandes, et le nom des touches de modification.
pub const KEY_TOOLTIP_MODE: &str = "wands_for_horizon.tooltip.mode";
pub const KEY_TOOLTIP_CONTROLS: &str = "wands_for_horizon.tooltip.controls";
pub const KEY_TOOLTIP_CTRL: &str = "wands_for_horizon.tooltip.ctrl";
pub const KEY_TOOLTIP_SHIFT: &str = "wands_for_horizon.tooltip.shift";
pub const KEY_TOOLTIP_ALT: &str = "wands_for_horizon.tooltip.alt";
pub const KEY_TOOLTIP_SUPER: &str = "wands_for_horizon.tooltip.super";

/// Les clés de langue que le moteur nomme, sans celles des noms de modes (`Mode::name_key`). Les tests vérifient
/// que les deux langues les ont.
pub const KEYS: [&str; 15] = [
    KEY_HUD_COUNTS,
    KEY_HUD_PLACE,
    KEY_HUD_BREAK,
    KEY_HUD_MISSING,
    KEY_HUD_NOTHING,
    KEY_WORN,
    KEY_UNDO_DONE,
    KEY_UNDO_PARTIAL,
    KEY_UNDO_NOTHING,
    KEY_TOOLTIP_MODE,
    KEY_TOOLTIP_CONTROLS,
    KEY_TOOLTIP_CTRL,
    KEY_TOOLTIP_SHIFT,
    KEY_TOOLTIP_ALT,
    KEY_TOOLTIP_SUPER,
];

/// Un texte pour le joueur, avant sa traduction : la clé de langue et les arguments de ses `%s`, dans l'ordre. Le moteur
/// n'écrit aucun mot : le jeu (`Text::translate` côté serveur, `text_string` côté client) en fait le texte de la langue
/// de celui qui le lit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Msg {
    pub key: &'static str,
    pub args: Vec<MsgArg>,
}

/// Un argument d'un `Msg`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MsgArg {
    /// Un texte déjà écrit tel qu'il s'affiche : le nom d'une touche, celui d'un objet dans la langue du jeu.
    Text(String),
    /// Une clé de langue, traduite à son tour : le nom d'un mode. Une clé connue seulement à l'exécution (celle d'un
    /// bloc, par exemple), d'où une `String`.
    Key(String),
    /// Un nombre, écrit en chiffres.
    Count(usize),
}

impl Msg {
    fn new(key: &'static str, args: Vec<MsgArg>) -> Msg {
        Msg { key, args }
    }

    fn plain(key: &'static str) -> Msg {
        Msg::new(key, Vec::new())
    }
}

/// Le message de la barre d'action (§9) : « Rien à annuler » sans plan ou sans case, « Annulé : N blocs »
/// quand tout est annulé, « Annulé : D blocs sur T » quand des cases ont été ignorées.
pub fn undo_message(plan: Option<&UndoPlan>) -> Msg {
    match plan {
        Some(plan) if plan.total > 0 && plan.done == plan.total => Msg::new(KEY_UNDO_DONE, vec![MsgArg::Count(plan.done)]),
        Some(plan) if plan.total > 0 => {
            Msg::new(KEY_UNDO_PARTIAL, vec![MsgArg::Count(plan.done), MsgArg::Count(plan.total)])
        }
        _ => Msg::plain(KEY_UNDO_NOTHING),
    }
}

/// « Baguette usée » (§6.4), dans la barre d'action et sous le viseur.
pub fn worn_message() -> Msg {
    Msg::plain(KEY_WORN)
}

// ---------------------------------------------------------------------------------------------
// L'aperçu : le texte sous le viseur, l'infobulle, la molette et les contours (§5, §10)
// ---------------------------------------------------------------------------------------------

/// Le texte sous le viseur, baguette en main principale (§10). `place` et `brk` comptent les cases que le clic
/// droit poserait et que le clic gauche casserait ; `missing` est le nom du bloc à poser quand le joueur n'en a
/// aucun, déjà dans la langue du jeu.
/// - « Baguette usée » à 1 de durabilité (`worn`), quoi que vise le joueur ;
/// - `<Mode> · rien sur cette face` quand le mode n'a aucun axe dans le plan visé : `place` et `brk` à `None` ;
/// - `<Mode> · pose 0 (pas de <bloc>)` quand il manque les objets ;
/// - `<Mode> · pose N · casse M`, sans la partie qui vaut 0 ;
/// - le nom du mode seul quand rien de valide n'est visé : aucune case d'un côté ni de l'autre.
pub fn hud_label(mode: Mode, place: Option<usize>, brk: Option<usize>, missing: Option<&str>, worn: bool) -> Msg {
    if worn {
        return worn_message();
    }
    let name = MsgArg::Key(mode.name_key().to_string());
    if place.is_none() && brk.is_none() {
        return Msg::new(KEY_HUD_NOTHING, vec![name]);
    }
    if let Some(block) = missing {
        return Msg::new(KEY_HUD_MISSING, vec![name, MsgArg::Text(block.to_string())]);
    }
    match (place.filter(|&n| n > 0), brk.filter(|&n| n > 0)) {
        (Some(p), Some(b)) => Msg::new(KEY_HUD_COUNTS, vec![name, MsgArg::Count(p), MsgArg::Count(b)]),
        (Some(p), None) => Msg::new(KEY_HUD_PLACE, vec![name, MsgArg::Count(p)]),
        (None, Some(b)) => Msg::new(KEY_HUD_BREAK, vec![name, MsgArg::Count(b)]),
        (None, None) => Msg::plain(mode.name_key()),
    }
}

/// La ligne du mode dans l'infobulle d'une baguette (§10).
pub fn mode_line(mode: Mode) -> Msg {
    Msg::new(KEY_TOOLTIP_MODE, vec![MsgArg::Key(mode.name_key().to_string())])
}

/// La ligne des commandes dans l'infobulle d'une baguette (§10), avec le nom des touches assignées au mode et à
/// l'annulation.
pub fn commands_line(mode_key: &str, undo_key: &str) -> Msg {
    Msg::new(KEY_TOOLTIP_CONTROLS, vec![MsgArg::Text(mode_key.to_string()), MsgArg::Text(undo_key.to_string())])
}

/// Le nom d'une touche d'après son id, quand la langue du jeu n'en a pas : ce qui suit `key.keyboard.` ou
/// `key.mouse.`, en majuscules (`key.keyboard.m` : « M »).
pub fn key_short_name(key: &str) -> String {
    key.strip_prefix("key.keyboard.").or_else(|| key.strip_prefix("key.mouse.")).unwrap_or(key).to_uppercase()
}

/// Les crans de molette, additionnés comme dans Mine for Horizon : un pavé tactile en envoie des fractions, et chaque
/// événement ne doit pas changer de mode.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    sum: f64,
}

impl Wheel {
    pub const fn new() -> Wheel {
        Wheel { sum: 0.0 }
    }

    /// Les crans entiers atteints, dans le sens de `steps` (positif vers le haut). Changer de sens oublie le reste.
    pub fn push(&mut self, steps: f64) -> i32 {
        if self.sum * steps < 0.0 {
            self.sum = 0.0;
        }
        self.sum += steps;
        let whole = self.sum.trunc();
        self.sum -= whole;
        whole as i32
    }
}

/// Un segment entre deux coins de cases, sur un axe, le plus petit en premier. Ceux de `silhouette` font une case
/// de long ; `merge_edges` les met bout à bout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Edge(pub Pos, pub Pos);

/// Les arêtes du contour d'un ensemble de cases, triées. Une arête reste si 1 ou 3 cases la touchent, ou 2 cases
/// en diagonale ; sinon elle est à l'intérieur d'une surface ou du volume.
pub fn silhouette(cells: &[Pos]) -> Vec<Edge> {
    let unique: HashSet<Pos> = cells.iter().copied().collect();
    // Par arête : combien de cases la touchent, et les deux premières. Sans allocation par arête : 4096 cases en
    // donnent près de 50 000.
    let mut touching: HashMap<Edge, (u8, Pos, Pos)> = HashMap::with_capacity(unique.len() * 4);
    for &cell in &unique {
        for edge in cell_edges(cell) {
            let (count, _, second) = touching.entry(edge).or_insert((0, cell, cell));
            if *count == 1 {
                *second = cell;
            }
            *count += 1;
        }
    }
    let mut edges: Vec<Edge> = touching
        .into_iter()
        .filter(|(edge, (count, a, b))| match count {
            1 | 3 => true,
            // Deux cases : en diagonale si elles diffèrent sur les deux axes que l'arête ne suit pas.
            2 => (0..3).all(|axis| edge.0[axis] != edge.1[axis] || a[axis] != b[axis]),
            _ => false,
        })
        .map(|(edge, _)| edge)
        .collect();
    edges.sort_unstable();
    edges
}

/// Les arêtes `edges`, triées comme `silhouette` les rend, avec celles qui se suivent sur une même droite mises bout à
/// bout : le même dessin, en beaucoup moins de lignes à passer au jeu à chaque image (le tour d'un sol 16×16 tient
/// en 4 segments au lieu de 64).
pub fn merge_edges(edges: &[Edge]) -> Vec<Edge> {
    // L'axe d'une arête, et ses deux autres coordonnées : les arêtes d'une même droite ont la même clé.
    let line = |Edge(a, b): &Edge| {
        let axis = (0..3).find(|&axis| a[axis] != b[axis]).unwrap_or(0);
        let mut fixed = *a;
        fixed[axis] = 0;
        (axis, fixed)
    };
    let mut sorted = edges.to_vec();
    sorted.sort_by_key(|edge| (line(edge), edge.0));
    let mut merged: Vec<Edge> = Vec::new();
    for edge in sorted {
        if let Some(last) = merged.last_mut()
            && line(last) == line(&edge)
            && last.1 == edge.0
        {
            last.1 = edge.1;
            continue;
        }
        merged.push(edge);
    }
    merged.sort();
    merged
}

/// Les 12 arêtes d'une case.
fn cell_edges(cell: Pos) -> [Edge; 12] {
    let mut edges = [Edge(cell, cell); 12];
    let mut i = 0;
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for du in 0..=1 {
            for dv in 0..=1 {
                let mut start = cell;
                start[u] += du;
                start[v] += dv;
                let mut end = start;
                end[axis] += 1;
                edges[i] = Edge(start, end);
                i += 1;
            }
        }
    }
    edges
}
