// Le moteur de Builder's Wand : les couches, les modes, le paiement et l'annulation. Il n'importe
// rien du jeu, pour se tester seul (tests/engine).

// Le code du jeu n'utilise pas encore ces éléments : les tâches suivantes les branchent. À retirer
// quand tout est utilisé.
#![allow(dead_code)]

use std::collections::{HashSet, VecDeque};

/// Une case du monde : x, y, z.
pub type Pos = [i32; 3];

/// Un axe du monde : X d'ouest en est, Y vers le haut, Z du nord au sud.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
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

    /// Le nom français de §6.3.
    pub fn name_fr(self) -> &'static str {
        match self {
            Mode::NorthSouth => "Nord-Sud",
            Mode::NorthSouthVertical => "Nord-Sud + vertical",
            Mode::EastWest => "Est-Ouest",
            Mode::EastWestVertical => "Est-Ouest + vertical",
            Mode::Horizontal => "Horizontal",
            Mode::Vertical => "Vertical",
            Mode::NoLock => "Sans verrou",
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
    /// La baguette d'un id d'objet `builderswand:*_wand`, `None` pour tout autre objet.
    pub fn from_item(id: &str) -> Option<Tier> {
        match id {
            "builderswand:stone_wand" => Some(Tier::Stone),
            "builderswand:iron_wand" => Some(Tier::Iron),
            "builderswand:diamond_wand" => Some(Tier::Diamond),
            "builderswand:netherite_wand" => Some(Tier::Netherite),
            "builderswand:unbreakable_wand" => Some(Tier::Unbreakable),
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
