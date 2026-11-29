// Le monde tel que le moteur le voit (§6.2, §7.0, §7.3, §8.2), lu par l'API du même côté que l'appel : le monde du
// client pour l'aperçu, celui du serveur pour la pose et la casse, avec ce que le serveur dit au client de la forme
// des blocs qu'il ne lit pas. Et les piles qui paient une pose (§7.4).

use crate::engine::{self, AboveInfo, BlockInfo, Face, Family, LayerView, NeighbourInfo, Placed, Pos, Tier, UndoView};
use mod_api::{BlockFace, BlockKey, BlockShapeKind, BlockState, GameMode, Hand, Host, HostBlockStates, Identifier, ItemStack};
use mod_api::SupportType;
use mod_api::{LevelRef, PlayerRef, ServerHost, Tag};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

const AIRS: [&str; 3] = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"];
/// Les seules entités qui n'empêchent pas une pose : les objets au sol et les orbes d'XP (§7.3).
const LOOSE: [&str; 2] = ["minecraft:item", "minecraft:experience_orb"];
/// Les entités accrochées, que `LevelRef::entities_in` ne voit pas : le serveur les lit dans `all_entities`.
const HANGING: [&str; 3] = ["minecraft:item_frame", "minecraft:glow_item_frame", "minecraft:painting"];
/// Les blocs que `Block.isExceptionForConnection` exclut de toute connexion, en plus des tags `minecraft:leaves` et
/// `minecraft:shulker_boxes` : pleins, mais barrières, vitres et murets ne s'y joignent pas.
const NO_CONNECTION: [&str; 5] = [
    "minecraft:barrier",
    "minecraft:carved_pumpkin",
    "minecraft:jack_o_lantern",
    "minecraft:melon",
    "minecraft:pumpkin",
];
/// Un cube plein, en coordonnées du bloc.
const FULL: [f64; 6] = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

/// La case `pos`, en coordonnées du monde.
fn cell(pos: Pos) -> [f64; 6] {
    let [x, y, z] = pos.map(f64::from);
    [x, y, z, x + 1.0, y + 1.0, z + 1.0]
}

/// Deux boîtes `[min_x, min_y, min_z, max_x, max_y, max_z]` ont-elles un volume commun ? Le contact par une face ne
/// compte pas, comme pour `AABB.intersects`.
fn intersects(a: &[f64; 6], b: &[f64; 6]) -> bool {
    (0..3).all(|axis| a[axis] < b[axis + 3] && a[axis + 3] > b[axis])
}

/// Les propriétés d'un état, nom puis valeur.
pub fn props_of(host: &dyn Host, state: BlockState) -> Vec<(String, String)> {
    let states = host.block_states();
    let definition = states.definition(state.block()).unwrap_or_default();
    definition
        .into_iter()
        .filter_map(|property| {
            let value = state.property(&states, &property.name).ok()??.to_owned();
            Some((property.name, value))
        })
        .collect()
}

/// Ce que le serveur a dit au client de la forme des blocs (`wands_for_horizon:shape`), par id : un cube plein ou non. Le
/// client ne lit pas la forme d'un bloc qui n'est pas posé (`read_full_cube`), le serveur si.
static TOLD: Mutex<BTreeMap<String, bool>> = Mutex::new(BTreeMap::new());

fn told_map() -> std::sync::MutexGuard<'static, BTreeMap<String, bool>> {
    TOLD.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Le client retient ce que le serveur dit de la forme du bloc `block`.
pub fn tell(block: String, full: bool) {
    told_map().insert(block, full);
}

/// Ce que le serveur a dit de la forme du bloc `block` (`minecraft:stone`), `None` s'il ne l'a pas dit.
pub fn told(block: &str) -> Option<bool> {
    told_map().get(block).copied()
}

/// Le client oublie ce que le serveur a dit : un autre monde, peut-être un autre serveur.
pub fn forget_told() {
    told_map().clear();
}

/// Ce que le jeu dit de la forme de collision de `state` en `pos` : un cube plein ou non. Sur le serveur, celle de
/// l'état lui-même (`LevelRef::block_shape`). Le client ne lit pas les formes : un état qui est vraiment en `pos` y est
/// jugé par ses boîtes de collision dans le monde, et tout autre état (l'objet de la main gauche) n'a pas de réponse.
pub fn read_full_cube(host: &dyn Host, level: LevelRef, state: BlockState, pos: Pos) -> Option<bool> {
    match level.block_shape(host, state, pos, BlockShapeKind::Collision) {
        Some(boxes) => Some(boxes == [FULL]),
        None if level.block_state(host, pos) == Some(state) => {
            Some(level.collision_boxes(host, cell(pos)).is_some_and(|boxes| boxes.contains(&cell(pos))))
        }
        None => None,
    }
}

/// La forme de `state` en `pos` est-elle un cube plein : `read_full_cube`, ou à défaut ce que le serveur en a dit
/// (`told`). `None` sur le client, pour un état qui n'est pas posé en `pos`, tant que le serveur ne l'a pas dit.
pub fn full_cube(host: &dyn Host, level: LevelRef, state: BlockState, pos: Pos) -> Option<bool> {
    read_full_cube(host, level, state, pos).or_else(|| told(&state.block().id(host)))
}

/// Ce que le moteur sait d'un état de bloc (§7.0). `pos` sert à lire sa forme (`full_cube`). Une forme que le client
/// ne sait pas encore compte comme un bloc qui n'est pas un cube plein. C'est un aperçu : le serveur décide.
pub fn block_info(host: &dyn Host, level: LevelRef, state: BlockState, pos: Pos) -> BlockInfo {
    describe(host, state, full_cube(host, level, state, pos).unwrap_or(false))
}

/// Ce que le moteur sait de l'état `state`, dont la forme est `full_cube`.
pub fn describe(host: &dyn Host, state: BlockState, full_cube: bool) -> BlockInfo {
    let block = state.block();
    let id = block.id(host);
    let props = props_of(host, state);
    let in_tag = |tag: &str| host.block_in_tag(block, tag).unwrap_or(false);
    let family = if in_tag("minecraft:stairs") {
        Family::Stairs
    } else if in_tag("minecraft:slabs") {
        Family::Slab
    } else if in_tag("minecraft:leaves") {
        Family::Leaves
    } else if connected_kind(host, block).is_some() {
        Family::Connected
    } else if props.iter().any(|(key, _)| key == "snowy") {
        Family::Grassy
    } else {
        Family::Plain
    };
    let has_block_entity = host.block_states().has_block_entity(state).unwrap_or(true);
    BlockInfo { id, props, full_cube, family, has_block_entity }
}

/// La sorte de connexions du bloc `block` (`engine::connected_kind`), d'après ses tags et son id : `None` s'il n'est ni
/// une barrière, ni une vitre, ni un muret de vanilla.
pub fn connected_kind(host: &dyn Host, block: BlockKey) -> Option<&'static str> {
    let in_tag = |tag: &str| host.block_in_tag(block, tag).unwrap_or(false);
    engine::connected_kind(
        &block.id(host),
        in_tag("minecraft:fences"),
        in_tag("minecraft:wooden_fences"),
        in_tag("minecraft:walls"),
        in_tag("minecraft:bars"),
    )
}

/// Ce que le jeu dit d'un type de bloc pour juger les connexions d'un voisin : ses tags et son id, lus une fois par
/// type.
#[derive(Clone, Copy)]
struct Class {
    air: bool,
    exception: bool,
    fence: Option<bool>,
    gate: bool,
    pane: bool,
    wall: bool,
    wall_post: bool,
}

/// Les types de blocs déjà lus (`Class`), pour une pose : une barrière de 243 cases ne relit pas les tags à chaque voisin.
#[derive(Default)]
pub struct Classes(RefCell<HashMap<BlockKey, Class>>);

impl Classes {
    fn of(&self, host: &dyn Host, block: BlockKey) -> Class {
        *self.0.borrow_mut().entry(block).or_insert_with(|| {
            let id = block.id(host);
            let in_tag = |tag: &str| host.block_in_tag(block, tag).unwrap_or(false);
            Class {
                air: AIRS.contains(&id.as_str()),
                exception: NO_CONNECTION.contains(&id.as_str())
                    || in_tag("minecraft:leaves")
                    || in_tag("minecraft:shulker_boxes"),
                fence: in_tag("minecraft:fences").then(|| in_tag("minecraft:wooden_fences")),
                gate: in_tag("minecraft:fence_gates"),
                pane: connected_kind(host, block) == Some("pane"),
                wall: in_tag("minecraft:walls"),
                wall_post: in_tag("minecraft:wall_post_override"),
            }
        })
    }
}

/// La face de bloc de l'API pour une face du moteur.
fn block_face(face: Face) -> BlockFace {
    match face {
        Face::Down => BlockFace::Down,
        Face::Up => BlockFace::Up,
        Face::North => BlockFace::North,
        Face::South => BlockFace::South,
        Face::West => BlockFace::West,
        Face::East => BlockFace::East,
    }
}

/// Ce que `at`, la case où un bloc à connexions va être posé, a autour d'elle : ses quatre voisins horizontaux
/// (`engine::CONNECTION_FACES`) et le bloc du dessus, comme `getStateForPlacement` les lit. Seulement sur le serveur
/// (`LevelRef::block_face_sturdy` et `block_shape` n'existent pas côté client).
///
/// `None` quand le jeu ne dit pas l'un d'eux : un chunk pas chargé, ou une face dont il ne dit pas si elle est pleine.
/// Le serveur ne devine pas, il ne pose pas la case. Vanilla, lui, chargerait le chunk. Au-dessus de la hauteur du
/// monde, il n'y a rien : de l'air.
pub fn surroundings(
    host: &dyn Host,
    level: LevelRef,
    classes: &Classes,
    at: Pos,
) -> Option<([NeighbourInfo; 4], AboveInfo)> {
    let neighbour = |face: Face| -> Option<NeighbourInfo> {
        let pos = [at[0] + face.normal()[0], at[1], at[2] + face.normal()[2]];
        let state = level.block_state(host, pos)?;
        let class = classes.of(host, state.block());
        if class.air {
            return Some(NeighbourInfo::default());
        }
        // Sa face tournée vers la case : celle de l'autre côté.
        let sturdy = level.block_face_sturdy(host, pos, block_face(face.opposite()), SupportType::Full)?;
        let gate = if class.gate {
            let facing = level.block_property(host, pos, "facing")?;
            engine::CONNECTION_FACES.into_iter().find(|f| f.name() == facing)
        } else {
            None
        };
        let Class { exception, fence, pane, wall, .. } = class;
        Some(NeighbourInfo { sturdy, exception, fence, gate, pane, wall })
    };
    let [north, east, south, west] = engine::CONNECTION_FACES;
    let around = [neighbour(north)?, neighbour(east)?, neighbour(south)?, neighbour(west)?];
    let above_pos = [at[0], at[1] + 1, at[2]];
    let (min_y, height) = level.height(host)?;
    let above = if above_pos[1] >= min_y + height {
        AboveInfo::default()
    } else {
        let state = level.block_state(host, above_pos)?;
        let class = classes.of(host, state.block());
        if class.air {
            AboveInfo::default()
        } else {
            let up = class.wall && level.block_property(host, above_pos, "up").as_deref() == Some("true");
            // Le dessous de sa forme de collision : les boîtes qui touchent le bas du bloc.
            let bottom = level
                .block_shape(host, state, above_pos, BlockShapeKind::Collision)?
                .into_iter()
                .filter(|b| b[1].abs() < 1e-7 && b[4] > b[1])
                .map(|b| [b[0], b[2], b[3], b[5]])
                .collect();
            AboveInfo { wall_up: up, post_override: class.wall_post, bottom }
        }
    };
    Some((around, above))
}

/// Le monde d'un joueur pour un coup de baguette sur le bloc `target`.
pub struct WorldView<'h> {
    host: &'h dyn Host,
    pub level: LevelRef,
    /// Le type du bloc visé.
    target: Option<BlockKey>,
    /// Le joueur pose-t-il des blocs : en survie ou en créatif, pas en aventure ni en spectateur (§7.3) ?
    builder: bool,
    /// `[min_y, min_y + hauteur)`.
    heights: (i32, i32),
    /// `[min_x, min_z, max_x, max_z]`. Le client ne la lit pas : seul le serveur l'applique.
    border: Option<[f64; 4]>,
    /// Les boîtes des cadres et des tableaux du niveau. Le client ne les lit pas (`all_entities` est du serveur).
    hanging: Vec<[f64; 6]>,
    /// Ce que ce calcul a déjà lu du jeu, pour ne pas le redemander à chaque case : les chunks chargés, ce que chaque
    /// bloc permet à une pose, et les entités qui gênent une pose, par section de 16 × 16 × 16 (`entities_in`
    /// parcourt toutes les entités du niveau à chaque appel). Une vue sert à un seul calcul, avant que le coup ne
    /// change le monde.
    chunks: RefCell<HashMap<(i32, i32), bool>>,
    blocks: RefCell<HashMap<BlockKey, Replace>>,
    sections: RefCell<HashMap<Pos, Option<Vec<[f64; 6]>>>>,
}

/// Ce qu'un bloc permet à une pose dans sa case (§7.3).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Replace {
    /// De l'air, ou un bloc du tag `minecraft:replaceable`.
    Yes,
    /// La neige : remplaçable à une seule épaisseur.
    Snow,
    No,
}

impl<'h> WorldView<'h> {
    pub fn of_player(host: &'h dyn Host, player: PlayerRef, target: Pos) -> Option<WorldView<'h>> {
        let level = player.level(host)?;
        let (min_y, height) = level.height(host)?;
        let builder = matches!(player.game_mode(host), Some(GameMode::Survival | GameMode::Creative));
        let hanging = level
            .all_entities(host)
            .unwrap_or_default()
            .into_iter()
            .filter(|entity| entity.kind(host).is_some_and(|kind| HANGING.contains(&kind.id(host).as_str())))
            .filter_map(|entity| entity.bounding_box(host))
            .map(|[min, max]| [min[0], min[1], min[2], max[0], max[1], max[2]])
            .collect();
        Some(WorldView {
            host,
            level,
            target: level.block(host, target),
            builder,
            heights: (min_y, min_y + height),
            border: level.world_border(host),
            hanging,
            chunks: RefCell::default(),
            blocks: RefCell::default(),
            sections: RefCell::default(),
        })
    }

    /// Le bloc de `pos`, `None` s'il n'est pas chargé.
    pub fn info(&self, pos: Pos) -> Option<BlockInfo> {
        if !self.loaded(pos) {
            return None;
        }
        let state = self.level.block_state(self.host, pos)?;
        Some(block_info(self.host, self.level, state, pos))
    }

    fn loaded(&self, pos: Pos) -> bool {
        (self.heights.0..self.heights.1).contains(&pos[1]) && self.chunk_loaded(pos)
    }

    /// Le chunk de `pos`, qui est dans la hauteur du monde, est-il chargé ?
    fn chunk_loaded(&self, pos: Pos) -> bool {
        let chunk = (pos[0].div_euclid(16), pos[2].div_euclid(16));
        *self.chunks.borrow_mut().entry(chunk).or_insert_with(|| self.level.is_loaded(self.host, pos))
    }

    /// Ce que le bloc `block` permet à une pose dans sa case.
    fn replace(&self, block: BlockKey) -> Replace {
        let host = self.host;
        *self.blocks.borrow_mut().entry(block).or_insert_with(|| {
            let id = block.id(host);
            let replaceable =
                AIRS.contains(&id.as_str()) || host.block_in_tag(block, "minecraft:replaceable") == Some(true);
            match (replaceable, id == "minecraft:snow") {
                (false, _) => Replace::No,
                (true, true) => Replace::Snow,
                (true, false) => Replace::Yes,
            }
        })
    }

    /// Une entité autre qu'un objet au sol ou une orbe occupe-t-elle la case `cell` (§7.3) ? `None` quand le jeu ne dit
    /// pas les entités de sa section. Une entité sans boîte compte comme occupant toute sa section.
    fn occupied(&self, pos: Pos, cell: &[f64; 6]) -> Option<bool> {
        let host = self.host;
        let section = pos.map(|v| v.div_euclid(16));
        let mut sections = self.sections.borrow_mut();
        let boxes = sections.entry(section).or_insert_with(|| {
            let min = section.map(|v| f64::from(v * 16));
            let max = min.map(|v| v + 16.0);
            let whole = [min[0], min[1], min[2], max[0], max[1], max[2]];
            let entities = self.level.entities_in(host, min, max)?;
            Some(
                entities
                    .into_iter()
                    .filter(|entity| !entity.kind(host).is_some_and(|kind| LOOSE.contains(&kind.id(host).as_str())))
                    .map(|entity| {
                        entity.bounding_box(host).map_or(whole, |[a, b]| [a[0], a[1], a[2], b[0], b[1], b[2]])
                    })
                    .collect(),
            )
        });
        boxes.as_ref().map(|boxes| boxes.iter().any(|entity| intersects(entity, cell)))
    }

    /// Le coin nord-ouest de la case est-il dans la bordure, comme `WorldBorder.isWithinBounds(BlockPos)` ?
    fn inside_border(&self, pos: Pos) -> bool {
        self.border.is_none_or(|[min_x, min_z, max_x, max_z]| {
            let (x, z) = (f64::from(pos[0]), f64::from(pos[2]));
            (min_x..max_x).contains(&x) && (min_z..max_z).contains(&z)
        })
    }
}

impl LayerView for WorldView<'_> {
    fn same_type(&self, pos: Pos) -> Option<bool> {
        if !self.loaded(pos) {
            return None;
        }
        let block = self.level.block(self.host, pos)?;
        Some(self.target == Some(block))
    }

    /// §7.3 : de l'air ou un bloc du tag `minecraft:replaceable` (la neige à une seule épaisseur), dans la hauteur
    /// du monde et la bordure, sans autre entité que des objets au sol et des orbes (cadres et tableaux compris),
    /// pour un joueur qui pose.
    fn front_free(&self, pos: Pos) -> Option<bool> {
        let host = self.host;
        if !self.builder || !(self.heights.0..self.heights.1).contains(&pos[1]) || !self.inside_border(pos) {
            return Some(false);
        }
        if !self.chunk_loaded(pos) {
            return None;
        }
        let state = self.level.block_state(host, pos)?;
        let free = match self.replace(state.block()) {
            Replace::Yes => true,
            Replace::Snow => state.property(&host.block_states(), "layers").ok().flatten() == Some("1"),
            Replace::No => false,
        };
        if !free {
            return Some(false);
        }
        let cell = cell(pos);
        if self.hanging.iter().any(|hanging| intersects(hanging, &cell)) {
            return Some(false);
        }
        self.occupied(pos, &cell).map(|occupied| !occupied)
    }
}

/// Les propriétés qui disent l'orientation d'un bloc posé : celles que l'annulation compare (§9).
pub const ORIENTATION: [&str; 4] = ["facing", "half", "type", "axis"];

impl UndoView for WorldView<'_> {
    fn still_there(&self, p: &Placed) -> bool {
        let Some(state) = self.loaded(p.pos).then(|| self.level.block_state(self.host, p.pos)).flatten() else {
            return false;
        };
        let states = self.host.block_states();
        state.block().id(self.host) == p.block
            && p.orient.iter().all(|(key, value)| state.property(&states, key).ok().flatten() == Some(value.as_str()))
    }

    fn free(&self, pos: Pos) -> bool {
        self.front_free(pos) == Some(true)
    }
}

// ---------------------------------------------------------------------------------------------
// Les minerais et les blocs récoltables (§8.2, §8.3)
// ---------------------------------------------------------------------------------------------

/// Le bloc `block` est-il un minerai (§8.3) ? D'après ceux de ses tags qui comptent (`c:ores` et les `ORE_TAGS`)
/// et son id.
pub fn is_ore(host: &dyn Host, block: BlockKey) -> bool {
    let tags: Vec<String> = std::iter::once("c:ores")
        .chain(engine::ORE_TAGS.iter().copied())
        .filter(|tag| host.block_in_tag(block, tag) == Some(true))
        .map(str::to_string)
        .collect();
    engine::is_ore(&block.id(host), &tags)
}

/// L'API ne lit pas `requiresCorrectToolForDrops`. Comme dans Mine for Horizon : dans vanilla, presque tous les blocs à
/// miner à la pioche le demandent (pierres, minerais, obsidienne), et presque aucun autre.
const NEEDS_TOOL_TAG: &str = "minecraft:mineable/pickaxe";

/// Une règle du composant `minecraft:tool` : les blocs qu'elle vise (des ids ou des `#tags`), et ce qu'elle dit du
/// butin.
struct ToolRule {
    blocks: Vec<String>,
    correct_for_drops: Option<bool>,
}

/// Les règles de l'outil `item` (`minecraft:iron_pickaxe`), d'après son composant `minecraft:tool` par défaut.
fn tool_rules(host: &dyn Host, item: &str) -> Vec<ToolRule> {
    let Some(tool) = Identifier::parse(item)
        .ok()
        .and_then(|id| host.item_key(&id))
        .and_then(|key| host.item_default_component(key, "minecraft:tool"))
    else {
        return Vec::new();
    };
    let Some(Tag::List(rules)) = tool.get("rules") else {
        return Vec::new();
    };
    rules
        .iter()
        .map(|rule| {
            let blocks = match rule.get("blocks") {
                Some(Tag::String(one)) => vec![one.to_string_lossy()],
                Some(Tag::List(many)) => many
                    .iter()
                    .filter_map(|block| match block {
                        Tag::String(id) => Some(id.to_string_lossy()),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let correct_for_drops = match rule.get("correct_for_drops") {
                Some(Tag::Byte(b)) => Some(*b != 0),
                _ => None,
            };
            ToolRule { blocks, correct_for_drops }
        })
        .collect()
}

/// `Tool.isCorrectForDrops` de vanilla : la première règle qui vise le bloc et qui dit quelque chose du butin
/// décide ; sans elle, l'outil n'est pas le bon.
fn correct_for_drops(rules: &[ToolRule], targets: &dyn Fn(&str) -> bool) -> bool {
    rules
        .iter()
        .find_map(|rule| {
            let decides = rule.correct_for_drops?;
            rule.blocks.iter().any(|b| targets(b)).then_some(decides)
        })
        .unwrap_or(false)
}

/// Le bloc `block` est-il récoltable par une baguette du matériau `tier` (§8.2) ? Oui s'il ne demande pas d'outil,
/// ou si l'un des quatre outils vanilla de ce matériau (`vanilla_tools`) est le bon pour lui : la règle du bon
/// outil de Mine for Horizon.
pub fn harvestable(host: &dyn Host, block: BlockKey, tier: Tier) -> bool {
    let in_tag = |tag: &str| host.block_in_tag(block, tag) == Some(true);
    if !in_tag(NEEDS_TOOL_TAG) {
        return true;
    }
    let id = block.id(host);
    let targets = |b: &str| match b.strip_prefix('#') {
        Some(tag) => in_tag(tag),
        None => b == id,
    };
    engine::vanilla_tools(tier).into_iter().any(|tool| correct_for_drops(&tool_rules(host, tool), &targets))
}

// ---------------------------------------------------------------------------------------------
// Les piles qui paient une pose (§7.4)
// ---------------------------------------------------------------------------------------------

/// Le composant d'un bundle, et celui d'une shulker.
const BUNDLE_CONTENTS: &str = "minecraft:bundle_contents";
const CONTAINER: &str = "minecraft:container";
/// La case de la main gauche dans `PlayerRef::inventory_slots`.
pub const OFFHAND_SLOT: u32 = 40;

/// Où se trouve une pile dans une case de l'inventaire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Inner {
    /// La pile de la case elle-même.
    Top,
    /// L'entrée `i` du contenu du bundle de la case.
    Bundle(usize),
    /// L'entrée `i` du contenu de la shulker de la case.
    Shulker(usize),
}

#[derive(Clone, Debug)]
struct Pile {
    /// La case de l'inventaire (`inventory_slots`) ; `None` sur le client, qui ne prend rien.
    slot: Option<u32>,
    inner: Inner,
    item: String,
    count: u32,
}

/// Les piles payables d'un joueur, dans l'ordre où elles paient (§7.4) : l'inventaire principal (9 à 35), la barre
/// d'objets (0 à 8), le contenu des bundles, puis celui des shulkers, dans le même ordre de cases, et la main gauche
/// en dernier.
pub struct Sources {
    piles: Vec<Pile>,
    /// Les piles des cases, telles qu'elles étaient à la lecture : celles que `take` réécrit.
    stacks: Vec<(u32, ItemStack)>,
}

/// La valeur d'un composant de la pile, sans ceux de l'objet par défaut.
fn component<'s>(stack: &'s ItemStack, id: &str) -> Option<&'s Tag> {
    stack.components()?.as_nbt().iter().find(|(key, _)| key.to_string_lossy() == id).map(|(_, value)| value)
}

/// L'id et le nombre d'une pile écrite en NBT (`{id: "minecraft:stone", count: 9}`).
fn nbt_stack(tag: &Tag) -> Option<(String, u32)> {
    let Some(Tag::String(id)) = tag.get("id") else {
        return None;
    };
    let count = match tag.get("count") {
        Some(Tag::Int(n)) => u32::try_from(*n).ok()?,
        None => 1,
        _ => return None,
    };
    Some((id.to_string_lossy(), count))
}

/// Les piles d'un bundle (`Bundle`) ou d'une shulker (`Shulker`), avec leur rang dans la liste du composant.
fn contents(stack: &ItemStack, id: &str) -> Vec<(Inner, String, u32)> {
    let shulker = id.ends_with("shulker_box");
    let (key, wrap): (&str, fn(usize) -> Inner) = if shulker {
        (CONTAINER, Inner::Shulker)
    } else if id.ends_with("bundle") {
        (BUNDLE_CONTENTS, Inner::Bundle)
    } else {
        return Vec::new();
    };
    let Some(Tag::List(entries)) = component(stack, key) else {
        return Vec::new();
    };
    entries
        .iter()
        .enumerate()
        .filter_map(|(i, entry)| {
            let entry = if shulker { entry.get("item")? } else { entry };
            let (item, count) = nbt_stack(entry)?;
            Some((wrap(i), item, count))
        })
        .collect()
}

impl Sources {
    /// Les piles de `player`. Sur le serveur, avec leurs cases. Le client n'a que l'inventaire principal et la main
    /// gauche, sans les numéros de cases : assez pour compter.
    pub fn of(host: &dyn Host, player: PlayerRef) -> Sources {
        let stacks: Vec<(Option<u32>, ItemStack)> = match player.inventory_slots(host) {
            Some(slots) => slots.into_iter().map(|(slot, stack)| (Some(slot), stack)).collect(),
            None => {
                let main = player.inventory(host).unwrap_or_default();
                let off = host.living(player.entity()).and_then(|living| living.hand_item(host, Hand::Off));
                main.into_iter().map(|stack| (None, stack)).chain(off.map(|stack| (Some(OFFHAND_SLOT), stack))).collect()
            }
        };
        // 9 à 35, puis 0 à 8, puis la main gauche ; les armures (36 à 39) et le reste ne paient pas.
        let rank = |slot: Option<u32>| match slot {
            None => Some(0),
            Some(9..=35) => Some(0),
            Some(0..=8) => Some(1),
            Some(OFFHAND_SLOT) => Some(2),
            Some(_) => None,
        };
        let mut ordered: Vec<(u8, Option<u32>, &ItemStack)> = stacks
            .iter()
            .filter_map(|(slot, stack)| Some((rank(*slot)?, *slot, stack)))
            .collect();
        ordered.sort_by_key(|(rank, slot, _)| (*rank, *slot));
        let pile = |slot, inner, item, count| Pile { slot, inner, item, count };
        // Les piles en vrac de l'inventaire et de la barre, puis les bundles, puis les shulkers, puis la main gauche.
        let mut tops = Vec::new();
        let mut bundles = Vec::new();
        let mut shulkers = Vec::new();
        let mut off = Vec::new();
        for (rank, slot, stack) in ordered {
            let id = stack.item().id(host);
            if rank == 2 {
                off.push(pile(slot, Inner::Top, id, stack.count()));
                continue;
            }
            for (inner, item, count) in contents(stack, &id) {
                let found = pile(slot, inner, item, count);
                match inner {
                    Inner::Shulker(_) => shulkers.push(found),
                    _ => bundles.push(found),
                }
            }
            tops.push(pile(slot, Inner::Top, id, stack.count()));
        }
        let piles = tops.into_iter().chain(bundles).chain(shulkers).chain(off).collect();
        let stacks = stacks.into_iter().filter_map(|(slot, stack)| Some((slot?, stack))).collect();
        Sources { piles, stacks }
    }

    /// Combien d'objets `item` (`minecraft:stone`) le joueur peut payer.
    pub fn count(&self, item: &str) -> u32 {
        self.piles.iter().filter(|pile| pile.item == item).map(|pile| pile.count).sum()
    }

    /// Prend jusqu'à `n` objets `item`, dans l'ordre de §7.4, et rend combien ont été pris. Seulement sur le serveur,
    /// dans le même appel que la lecture : chaque case touchée est réécrite une fois.
    pub fn take(&self, host: &mut dyn ServerHost, player: PlayerRef, item: &str, n: u32) -> u32 {
        let mut left = n;
        // Par case : ce qu'il faut retirer de chaque pile.
        let mut cuts: Vec<(u32, Inner, u32)> = Vec::new();
        for pile in self.piles.iter().filter(|pile| pile.item == item) {
            if left == 0 {
                break;
            }
            let Some(slot) = pile.slot else {
                continue;
            };
            let cut = left.min(pile.count);
            cuts.push((slot, pile.inner, cut));
            left -= cut;
        }
        let mut taken = 0;
        let mut slots: Vec<u32> = cuts.iter().map(|(slot, _, _)| *slot).collect();
        slots.sort_unstable();
        slots.dedup();
        for slot in slots {
            let Some((_, stack)) = self.stacks.iter().find(|(s, _)| *s == slot) else {
                continue;
            };
            let here: Vec<(Inner, u32)> =
                cuts.iter().filter(|(s, _, _)| *s == slot).map(|(_, inner, cut)| (*inner, *cut)).collect();
            let Some(changed) = cut_stack(stack, &here) else {
                diag!("case {slot} : contenu illisible, rien n'est pris");
                continue;
            };
            match player.set_inventory_slot(host, slot, changed) {
                Ok(()) => taken += here.iter().map(|(_, cut)| cut).sum::<u32>(),
                Err(e) => diag!("case {slot} non réécrite : {e:?}"),
            }
        }
        taken
    }
}

/// La pile `stack` moins `cuts` : la pile elle-même, ou des entrées de son bundle ou de sa shulker. `Some(None)` pour
/// une pile vidée, `None` pour un contenu qui ne se relit pas.
fn cut_stack(stack: &ItemStack, cuts: &[(Inner, u32)]) -> Option<Option<ItemStack>> {
    let mut stack = stack.clone();
    let mut patch = Tag::Compound(stack.components().map(|c| c.as_nbt().clone()).unwrap_or_default());
    let mut top = 0;
    for &(inner, cut) in cuts {
        let (key, i, nested) = match inner {
            Inner::Top => {
                top += cut;
                continue;
            }
            Inner::Bundle(i) => (BUNDLE_CONTENTS, i, false),
            Inner::Shulker(i) => (CONTAINER, i, true),
        };
        let Some(Tag::List(entries)) = patch.get_mut(key) else {
            return None;
        };
        let entry = entries.get_mut(i)?;
        let entry = if nested { entry.get_mut("item")? } else { entry };
        let count = nbt_stack(entry)?.1.checked_sub(cut)?;
        let Tag::Compound(fields) = entry else {
            return None;
        };
        fields.insert("count".into(), Tag::Int(i32::try_from(count).ok()?));
    }
    // Les entrées vidées partent ; la liste reste, vide au besoin, comme dans un bundle ou une shulker vides.
    for (key, nested) in [(BUNDLE_CONTENTS, false), (CONTAINER, true)] {
        if let Some(Tag::List(entries)) = patch.get_mut(key) {
            entries.retain(|entry| {
                let entry = if nested { entry.get("item") } else { Some(entry) };
                entry.and_then(nbt_stack).is_none_or(|(_, count)| count > 0)
            });
        }
    }
    if let (Some(_), Tag::Compound(patch)) = (stack.components(), patch) {
        stack.set_components(patch).ok()?;
    }
    Some(stack.shrink(top))
}
