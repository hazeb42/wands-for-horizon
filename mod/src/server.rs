// La moitié serveur de Builder's Wand : le mode et l'historique de chaque joueur, et la pose au clic droit (§7).
// Le calcul du coup (`plan`) ne fait que lire : le client s'en sert aussi, pour savoir si la baguette agit.

use crate::engine::{self, Action, BlockInfo, Face, History, Mode, Placed, Pos, Tier};
use crate::view::{self, ORIENTATION, Sources, WorldView};
use mod_api::{BlockHit, BlockKey, BlockState, EquipmentSlot, Hand, Host, HostBlockStates, InteractionResult};
use mod_api::{ItemStack, LevelRef, PlayerRef, ServerHost, SoundSource, Text};
use std::collections::HashMap;
use std::sync::Mutex;

/// Ce que le serveur garde de chaque joueur, par uuid. Rien n'est sauvé : un redémarrage repart de zéro.
#[derive(Default)]
pub struct Server {
    /// Le mode de chaque joueur ; `Mode::DEFAULT` pour un joueur qui n'en a pas choisi.
    pub modes: HashMap<u128, Mode>,
    /// Les derniers coups de chaque joueur, pour l'annulation (§9).
    pub history: HashMap<u128, History>,
}

static SERVER: Mutex<Option<Server>> = Mutex::new(None);

pub fn server<T>(run: impl FnOnce(&mut Server) -> T) -> T {
    let mut guard = SERVER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    run(guard.get_or_insert_with(Server::default))
}

/// Le mode du joueur `uuid`.
pub fn mode(uuid: u128) -> Mode {
    server(|s| s.modes.get(&uuid).copied().unwrap_or(Mode::DEFAULT))
}

/// Pourquoi la baguette ne fait rien.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// À 1 de durabilité, elle ne fait plus rien jusqu'à réparation (§6.4).
    Worn,
    /// Pas une baguette, cible refusée, aucun objet qui pose le bloc, rien à payer, ou aucune case.
    Nothing,
}

/// Ce qu'un coup de baguette posera, calculé sans rien changer.
pub struct Plan {
    pub level: LevelRef,
    pub tier: Tier,
    pub creative: bool,
    /// Le bloc visé.
    pub target: BlockInfo,
    /// Le bloc à poser, dans son état par défaut, et sa clé.
    pub placed: BlockInfo,
    pub block: BlockKey,
    /// L'objet du jeu qui pose ce bloc, et ce que coûte une case (§7.5).
    pub item: String,
    pub cost: u32,
    /// Les cases de la couche `S`, dans l'ordre du parcours ; les blocs vont devant, en `S + n`.
    pub cells: Vec<Pos>,
}

fn add(a: Pos, b: Pos) -> Pos {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

const HORIZONTAL: [Face; 4] = [Face::North, Face::South, Face::West, Face::East];

/// La face horizontale d'un nom d'état (`north`).
fn face_named(name: &str) -> Option<Face> {
    HORIZONTAL.into_iter().find(|face| face.name() == name)
}

/// La direction horizontale du regard pour un lacet `yaw`, découpée comme `Direction.fromYRot` (§6.1).
fn look(yaw: f32) -> Face {
    match ((yaw / 90.0 + 0.5).floor() as i32).rem_euclid(4) {
        0 => Face::South,
        1 => Face::West,
        2 => Face::North,
        _ => Face::East,
    }
}

/// Le coup de baguette de `player`, `stack` en main principale, sur la face `face` du bloc `pos` : quel bloc,
/// quel objet, et quelles cases (§6, §7.0 à §7.4). Ne change rien ; lu des deux côtés.
pub fn plan(host: &dyn Host, player: PlayerRef, stack: &ItemStack, pos: Pos, face: Face, mode: Mode) -> Result<Plan, Refusal> {
    let tier = Tier::from_item(&stack.item().id(host)).ok_or(Refusal::Nothing)?;
    let creative = player.is_creative(host).unwrap_or(false);
    // La durabilité restante, `None` en créatif ou pour l'incassable.
    let durability = match host.max_damage(stack.item()) {
        Some(max) if tier.damageable() && !creative => Some(max.saturating_sub(stack.damage())),
        _ => None,
    };
    if durability.is_some_and(|left| left <= 1) {
        return Err(Refusal::Worn);
    }
    let view = WorldView::of_player(host, player, pos).ok_or(Refusal::Nothing)?;
    let level = view.level;
    let front = add(pos, face.normal());
    let target = view.info(pos).ok_or(Refusal::Nothing)?;
    let offhand = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Off))
        .and_then(|held| host.item_block(held.item()))
        .and_then(|block| host.block_state_default(block))
        .map(|state| view::block_info(host, level, state, front));
    let sources = Sources::of(host, player);
    let choice = engine::choose(&target, offhand.as_ref(), &|item| creative || sources.count(item) > 0)
        .ok_or(Refusal::Nothing)?;
    // L'objet qui pose vraiment le bloc (§7.1) : sans lui, la cible est refusée.
    let block = host.block_key(&choice.block).ok_or(Refusal::Nothing)?;
    let item = host
        .block_item(block)
        .filter(|&item| host.item_block(item) == Some(block))
        .ok_or(Refusal::Nothing)?
        .id(host);
    let default = host.block_state_default(block).ok_or(Refusal::Nothing)?;
    let placed = view::block_info(host, level, default, front);
    let affordable = (!creative).then(|| engine::affordable(choice.cost, sources.count(&item), tier.per_use()));
    let limit = engine::limit(tier, durability, affordable);
    let cells = engine::layer(&view, pos, face, mode, limit);
    if cells.is_empty() {
        return Err(Refusal::Nothing);
    }
    Ok(Plan { level, tier, creative, target, placed, block, item, cost: choice.cost, cells })
}

/// Le client : la baguette agit-elle ? Un succès balance le bras et garde le clic pour elle, sinon le clic continue
/// (la main gauche, par exemple). Le serveur refait tout le calcul, sans rien recevoir du client.
pub fn predict(host: &dyn Host, player: PlayerRef, stack: &ItemStack, pos: Pos, face: Face) -> InteractionResult {
    match plan(host, player, stack, pos, face, Mode::DEFAULT) {
        Ok(_) => InteractionResult::Success,
        Err(_) => InteractionResult::Pass,
    }
}

/// Le point d'accroche `use_on` du serveur, pour une baguette en main principale : calcule le coup et le pose, tout
/// dans ce tick. `Pass` quand la baguette ne fait rien.
pub fn on_use_on(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    stack: &ItemStack,
    pos: Pos,
    face: Face,
    hit: BlockHit,
) -> InteractionResult {
    let plan = match plan(&*host, player, stack, pos, face, mode(player.uuid())) {
        Ok(plan) => plan,
        Err(Refusal::Worn) => {
            if let Err(e) = player.action_bar(host, Text::literal("Baguette usée")) {
                diag!("barre d'action : {e:?}");
            }
            return InteractionResult::Pass;
        }
        Err(Refusal::Nothing) => return InteractionResult::Pass,
    };
    let sources = Sources::of(&*host, player);
    let look = player.entity().rotation(&*host).map_or(Face::South, |[yaw, _]| look(yaw));
    // Le point visé est-il dans la moitié haute du bloc ? Il oriente les escaliers et les dalles posés de côté.
    let upper_hit = hit.point[1] - f64::from(pos[1]) > 0.5;
    let level = plan.level;
    let mut placed: Vec<Placed> = Vec::new();
    let mut halves: Vec<(Pos, BlockKey)> = Vec::new();
    let mut sound: Option<BlockState> = None;
    for &c in &plan.cells {
        let at = add(c, face.normal());
        let Some((state, orient, fluid)) = placed_state(&*host, &plan, at, face, look, upper_hit) else {
            diag!("état à poser introuvable en {at:?}");
            continue;
        };
        if let Some(half) = other_half(&*host, level, at) {
            halves.push(half);
        }
        match player.place_block(host, level, at, state, true) {
            Ok(()) => {
                sound.get_or_insert(state);
                let cost = if plan.creative { 0 } else { plan.cost };
                placed.push(Placed { pos: at, block: plan.placed.id.clone(), orient, item: plan.item.clone(), cost, fluid });
            }
            Err(e) => diag!("pose refusée en {at:?} : {e:?}"),
        }
    }
    let Some(state) = sound else {
        return InteractionResult::Pass;
    };
    // Une herbe sur deux blocs part en entier (§7.3) : l'autre moitié, si la pose ne l'a pas déjà emportée.
    if let Some(air) = host.block_state_id("minecraft:air") {
        for (half, block) in halves {
            if level.block(&*host, half) == Some(block) {
                let _ = player.place_block(host, level, half, air, true);
            }
        }
    }
    let n = placed.len() as u32;
    let living = host.living(player.entity());
    if !plan.creative {
        let taken = sources.take(host, player, &plan.item, n * plan.cost);
        if taken < n * plan.cost {
            diag!("{taken} {} pris sur {}", plan.item, n * plan.cost);
        }
        if plan.tier.damageable() {
            if let Some(living) = living {
                living.hurt_and_break(host, EquipmentSlot::MainHand, n as i32);
            }
        }
    }
    // Un seul son, celui de la pose du bloc, au bloc visé (§7.5).
    if let Some(sounds) = host.block_states().sound(state) {
        let center = pos.map(|v| f64::from(v) + 0.5);
        level.play_sound(host, &sounds.place, center, SoundSource::Blocks, (sounds.volume + 1.0) / 2.0, sounds.pitch * 0.8);
    }
    if let Some(living) = living {
        living.swing(host, Hand::Main, true);
    }
    let dim = player.dimension(&*host).map(|d| format!("{}:{}", d.namespace(), d.path())).unwrap_or_default();
    server(|s| s.history.entry(player.uuid()).or_default().push(Action::Place { dim, cells: placed }));
    InteractionResult::Success
}

/// L'état à poser dans la case `at` (§7.2), avec l'orientation à noter et la source de liquide qu'elle contenait.
fn placed_state(
    host: &dyn Host,
    plan: &Plan,
    at: Pos,
    face: Face,
    look: Face,
    upper_hit: bool,
) -> Option<(BlockState, Vec<(String, String)>, Option<String>)> {
    let level = plan.level;
    let fluid = level.fluid_state(host, at).filter(|fluid| fluid.source).and_then(|fluid| {
        ["minecraft:water", "minecraft:lava"].into_iter().find(|id| host.fluid_key(id) == Some(fluid.fluid))
    });
    let water_source = fluid == Some("minecraft:water");
    let snow_above = level
        .block(host, add(at, [0, 1, 0]))
        .is_some_and(|block| host.block_in_tag(block, "minecraft:snow") == Some(true));
    let mut props = engine::placed_props(&plan.target, &plan.placed, face, look, upper_hit, water_source, snow_above);
    if plan.placed.family == engine::Family::Stairs {
        let get = |key: &str| props.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let facing = face_named(&get("facing")?)?;
        let half = get("half")?;
        let stair = |dir: Face| -> Option<(Face, String)> {
            let near = add(at, dir.normal());
            let block = level.block(host, near)?;
            if host.block_in_tag(block, "minecraft:stairs") != Some(true) {
                return None;
            }
            let facing = face_named(&level.block_property(host, near, "facing")?)?;
            Some((facing, level.block_property(host, near, "half")?))
        };
        let shape = engine::stairs_shape(
            facing,
            &half,
            stair(facing),
            stair(facing.opposite()),
            stair(facing.counter_clockwise()),
            stair(facing.clockwise()),
        );
        props.push(("shape".to_string(), shape.to_string()));
    }
    let states = host.block_states();
    let mut state = host.block_state_default(plan.block)?;
    for (key, value) in &props {
        state = state.with(&states, key, value).ok()?;
    }
    let orient = props.into_iter().filter(|(key, _)| ORIENTATION.contains(&key.as_str())).collect();
    Some((state, orient, fluid.map(str::to_string)))
}

/// L'autre moitié d'une plante sur deux blocs qui occupe `at` (§7.3), avec son bloc.
fn other_half(host: &dyn Host, level: LevelRef, at: Pos) -> Option<(Pos, BlockKey)> {
    let block = level.block(host, at)?;
    let other = match level.block_property(host, at, "half")?.as_str() {
        "lower" => add(at, [0, 1, 0]),
        "upper" => add(at, [0, -1, 0]),
        _ => return None,
    };
    Some((other, block))
}
