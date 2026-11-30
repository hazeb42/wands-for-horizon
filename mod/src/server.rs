// La moitié serveur de Wands for Horizon : le mode et l'historique de chaque joueur, la pose au clic droit (§7), la
// casse au clic gauche (§8) et l'annulation (§9). Le calcul des coups (`plan`, `plan_break`, `preview`) ne fait que
// lire : le client s'en sert aussi, pour savoir si la baguette agit et pour l'aperçu.

use crate::engine::{self, Action, BlockInfo, Broken, Face, History, Mode, Placed, Pos, Tier, UndoPlan};
use crate::net::{self, ModeMsg, ShapeMsg, ShapeQuery, UndoMsg};
use crate::view::{self, OFFHAND_SLOT, ORIENTATION, Sources, WorldView};
use mod_api::{BlockHit, BlockKey, BlockState, BlockUpdateFlags, EquipmentSlot, Hand, Host, HostBlockStates};
use mod_api::{IPayloadContext, Identifier, InteractionResult, ItemKey, ItemStack, LevelRef, PlayerRef, ServerHost};
use mod_api::{SoundSource, Tag};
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

/// `wands_for_horizon:mode` : le mode que le joueur a choisi (§5), pour ses coups suivants. Un code inconnu est ignoré,
/// comme les messages invalides de Mine for Horizon : le joueur garde son mode, et sa connexion.
pub fn on_mode(msg: ModeMsg, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|e| format!("{e:?}"))?;
    let Some(mode) = Mode::from_u8(msg.mode) else {
        diag!("mode inconnu reçu : {}", msg.mode);
        return Ok(());
    };
    server(|s| s.modes.insert(player.uuid(), mode));
    Ok(())
}

/// `wands_for_horizon:shape_query` : le client demande si le bloc `block` est un cube plein. Il ne lit pas la forme d'un bloc
/// qui n'est pas posé, et elle décide si le bloc de sa main gauche est un bloc de construction (§7.0, §7.1). La réponse,
/// `wands_for_horizon:shape`, vient de la même lecture que celle de la pose (`view::read_full_cube`), dans le monde du joueur.
/// Un bloc inconnu, ou une forme que le jeu ne dit pas, n'a pas de réponse.
pub fn on_shape_query(msg: ShapeQuery, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|e| format!("{e:?}"))?;
    let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
    match shape_of(&*host, player, &msg.block) {
        Some(full) => net::answer_shape(cx, &ShapeMsg { block: msg.block, full }),
        None => diag!("forme de {} illisible : pas de réponse au client", msg.block),
    }
    Ok(())
}

/// La forme de collision de l'état par défaut du bloc `id` est-elle un cube plein, lue là où est `player` ?
fn shape_of(host: &dyn Host, player: PlayerRef, id: &str) -> Option<bool> {
    let state = host.block_key(id).and_then(|block| host.block_state_default(block))?;
    let level = player.level(host)?;
    let at = player.entity().position(host)?.map(|v| v.floor() as i32);
    view::read_full_cube(host, level, state, at)
}

/// `wands_for_horizon:undo` : un appui sur U (§9).
pub fn on_undo(_msg: UndoMsg, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|e| format!("{e:?}"))?;
    let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
    undo(host, player);
    Ok(())
}

/// Le joueur `uuid` a quitté le jeu : son historique est oublié (§9). Son mode aussi : son client le renvoie à la
/// connexion.
pub fn on_logout(uuid: u128) {
    server(|s| {
        s.history.remove(&uuid);
        s.modes.remove(&uuid);
    });
}

/// La dimension de `player` (`minecraft:overworld`), celle où ses coups sont notés.
fn dimension(host: &dyn Host, player: PlayerRef) -> String {
    player.dimension(host).map(|d| format!("{}:{}", d.namespace(), d.path())).unwrap_or_default()
}

/// Pourquoi la baguette ne fait rien.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// À 1 de durabilité, elle ne fait plus rien jusqu'à réparation (§6.4).
    Worn,
    /// Pas une baguette, cible refusée, aucun objet qui pose le bloc, rien à payer, ou aucune case.
    Nothing,
    /// Sur le client : la forme du bloc de la main gauche, qui décide du bloc posé, n'est pas encore venue du serveur
    /// (`view::told`). On ne sait pas ce que la baguette fera.
    Pending,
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

/// La baguette `stack` de `player` : son matériau, le créatif, et sa durabilité restante, `None` en créatif ou pour
/// l'incassable. `Worn` à 1 de durabilité (§6.4), `Nothing` pour un objet qui n'est pas une baguette.
pub fn wand(host: &dyn Host, player: PlayerRef, stack: &ItemStack) -> Result<(Tier, bool, Option<u32>), Refusal> {
    let tier = Tier::from_item(&stack.item().id(host)).ok_or(Refusal::Nothing)?;
    let creative = player.is_creative(host).unwrap_or(false);
    let durability = match host.max_damage(stack.item()) {
        Some(max) if tier.damageable() && !creative => Some(max.saturating_sub(stack.damage())),
        _ => None,
    };
    if durability.is_some_and(|left| left <= 1) {
        return Err(Refusal::Worn);
    }
    Ok((tier, creative, durability))
}

/// Ce qu'un clic droit poserait contre le bloc visé, avant le parcours de la couche (§7.0 à §7.4).
struct Pick {
    target: BlockInfo,
    placed: BlockInfo,
    block: BlockKey,
    /// L'objet qui pose le bloc, son id et sa clé.
    item: String,
    key: ItemKey,
    cost: u32,
    /// Combien de cases le joueur peut payer (§7.4), `None` en créatif.
    affordable: Option<usize>,
}

/// Le bloc à poser contre la face `face` du bloc `pos`, l'objet qui le paie et combien de cases le joueur peut payer.
/// `Nothing` quand la baguette ne pose rien ici : cible refusée, aucun objet qui pose le bloc. `Pending` sur le client,
/// tant que la forme du bloc de la main gauche n'est pas venue du serveur, quand elle décide du bloc posé.
fn pick(host: &dyn Host, player: PlayerRef, view: &WorldView, pos: Pos, face: Face, tier: Tier, creative: bool) -> Result<Pick, Refusal> {
    let level = view.level;
    let front = add(pos, face.normal());
    let target = view.info(pos).ok_or(Refusal::Nothing)?;
    let offhand_state = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Off))
        .and_then(|held| host.item_block(held.item()))
        .and_then(|block| host.block_state_default(block));
    let mut offhand = None;
    if let Some(state) = offhand_state {
        // Le client ne lit pas la forme d'un bloc qui n'est pas posé : le serveur la lui dit (`view::full_cube`). Tant
        // qu'elle n'est pas venue, et si elle décide entre ce bloc et la cible (§7.1) : un bloc qui serait un bloc de
        // construction en cube plein, mais pas autrement (pierre, planches, mais pas un escalier), la baguette n'annonce
        // rien.
        let shape = view::full_cube(host, level, state, front);
        let held = view::describe(host, state, shape.unwrap_or(false));
        let if_full = BlockInfo { full_cube: true, ..held.clone() };
        if shape.is_none()
            && engine::is_building_block(&target)
            && !engine::is_building_block(&held)
            && engine::is_building_block(&if_full)
        {
            return Err(Refusal::Pending);
        }
        offhand = Some(held);
    }
    let sources = Sources::of(host, player);
    let choice =
        engine::choose(&target, offhand.as_ref(), &|item| creative || sources.count(item) > 0).ok_or(Refusal::Nothing)?;
    // L'objet qui pose vraiment le bloc (§7.1) : sans lui, la cible est refusée.
    let block = host.block_key(&choice.block).ok_or(Refusal::Nothing)?;
    let key = host.block_item(block).filter(|&item| host.item_block(item) == Some(block)).ok_or(Refusal::Nothing)?;
    let item = key.id(host);
    let default = host.block_state_default(block).ok_or(Refusal::Nothing)?;
    let placed = view::block_info(host, level, default, front);
    let affordable = (!creative).then(|| engine::affordable(choice.cost, sources.count(&item), tier.per_use()));
    Ok(Pick { target, placed, block, item, key, cost: choice.cost, affordable })
}

/// Le coup de baguette de `player`, `stack` en main principale, sur la face `face` du bloc `pos` : quel bloc,
/// quel objet, et quelles cases (§6, §7.0 à §7.4), au plus `cap` en plus de la limite de la baguette. Ne change rien ;
/// lu des deux côtés. Le client, qui veut seulement savoir si la baguette pose, passe 1 : la couche n'est jamais vide
/// quand le bloc visé y entre.
pub fn plan(
    host: &dyn Host,
    player: PlayerRef,
    stack: &ItemStack,
    pos: Pos,
    face: Face,
    mode: Mode,
    cap: usize,
) -> Result<Plan, Refusal> {
    let (tier, creative, durability) = wand(host, player, stack)?;
    let view = WorldView::of_player(host, player, pos).ok_or(Refusal::Nothing)?;
    let pick = pick(host, player, &view, pos, face, tier, creative)?;
    let cells = engine::layer(&view, pos, face, mode, engine::limit(tier, durability, pick.affordable).min(cap));
    if cells.is_empty() {
        return Err(Refusal::Nothing);
    }
    let Pick { target, placed, block, item, cost, .. } = pick;
    Ok(Plan { level: view.level, tier, creative, target, placed, block, item, cost, cells })
}

/// Le client : la baguette agit-elle, dans le mode `mode` que le client affiche ? Un succès balance le bras et garde
/// le clic pour elle, sinon le clic continue (la main gauche, par exemple). Le serveur refait tout le calcul avec le
/// mode que le client lui a envoyé (§5). Tant que la forme du bloc de la main gauche n'est pas venue du serveur, le clic
/// est gardé sans balancer le bras : il part au serveur, qui décide, et la main gauche ne tente pas aussi sa pose.
pub fn predict(host: &dyn Host, player: PlayerRef, stack: &ItemStack, pos: Pos, face: Face, mode: Mode) -> InteractionResult {
    match plan(host, player, stack, pos, face, mode, 1) {
        Ok(_) => InteractionResult::Success,
        Err(Refusal::Pending) => InteractionResult::Consume,
        Err(Refusal::Worn | Refusal::Nothing) => InteractionResult::Pass,
    }
}

/// Ce que la baguette ferait du bloc visé, pour l'aperçu du client (§10) : le même calcul que `plan` et
/// `plan_break`, avec un seul parcours. La couche de la pose est le début de celle de la casse : le même parcours,
/// arrêté plus tôt par ce que le joueur peut payer.
pub struct Preview {
    /// Les cases de la couche `S`, dans l'ordre du parcours.
    pub cells: Vec<Pos>,
    /// Combien des premières cases de `cells` le clic droit poserait, `None` s'il ne pose rien ici.
    pub place: Option<usize>,
    /// Le clic gauche casserait-il toutes les cases de `cells` ?
    pub breaks: bool,
    /// L'objet qui pose le bloc, quand le joueur ne peut en payer aucune case (§10).
    pub missing: Option<ItemKey>,
}

/// L'aperçu du coup de `player`, `stack` en main principale, sur la face `face` du bloc `pos`, dans le mode `mode`.
/// `Nothing` quand la baguette ne fait rien de ce bloc, ni pose ni casse. `Pending` tant que la forme du bloc de la
/// main gauche n'est pas venue du serveur : l'aperçu n'annonce pas un nombre qui pourrait être faux.
pub fn preview(host: &dyn Host, player: PlayerRef, stack: &ItemStack, pos: Pos, face: Face, mode: Mode) -> Result<Preview, Refusal> {
    let (tier, creative, durability) = wand(host, player, stack)?;
    let view = WorldView::of_player(host, player, pos).ok_or(Refusal::Nothing)?;
    let pick = match pick(host, player, &view, pos, face, tier, creative) {
        Err(Refusal::Pending) => return Err(Refusal::Pending),
        pick => pick.ok(),
    };
    let breaks = breaking(host, &view, pos, tier).is_ok();
    // Les limites de §6.4 : la casse ne se paie pas, la pose oui.
    let place_limit = pick.as_ref().map(|pick| engine::limit(tier, durability, pick.affordable));
    let walk = match (place_limit, breaks) {
        (_, true) => engine::limit(tier, durability, None),
        // Au moins une case, pour savoir s'il y a une couche à payer quand il manque les objets.
        (Some(limit), false) => limit.max(1),
        (None, false) => return Err(Refusal::Nothing),
    };
    let cells = engine::layer(&view, pos, face, mode, walk);
    let place = place_limit.map(|limit| limit.min(cells.len()));
    let missing = pick.filter(|pick| pick.affordable == Some(0)).map(|pick| pick.key);
    Ok(Preview { cells, place, breaks, missing })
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
    let plan = match plan(&*host, player, stack, pos, face, mode(player.uuid()), usize::MAX) {
        Ok(plan) => plan,
        Err(Refusal::Worn) => {
            worn(host, player);
            return InteractionResult::Pass;
        }
        Err(Refusal::Nothing) => return InteractionResult::Pass,
        // Le serveur lit les formes : seulement si le jeu ne dit pas celle du bloc de la main gauche.
        Err(Refusal::Pending) => {
            diag!("forme du bloc de la main gauche illisible : rien n'est posé");
            return InteractionResult::Pass;
        }
    };
    let look = player.entity().rotation(&*host).map_or(Face::South, |[yaw, _]| look(yaw));
    // Le point visé est-il dans la moitié haute du bloc ? Il oriente les escaliers et les dalles posés de côté.
    let upper_hit = hit.point[1] - f64::from(pos[1]) > 0.5;
    let level = plan.level;
    let living = host.living(player.entity());
    let pays = !plan.creative;
    let wears = pays && plan.tier.damageable();
    // L'usure doit pouvoir s'appliquer, sinon rien n'est posé : la baguette est toujours en main principale, la case
    // où `hurt_and_break` l'use. Son retour ne le confirme pas (il vaut `None` après une usure faite) : c'est vérifié ici.
    let wand_held = living
        .and_then(|living| living.hand_item(&*host, Hand::Main))
        .is_some_and(|held| held.item() == stack.item());
    if wears && !wand_held {
        diag!("la baguette n'est plus en main principale : rien n'est posé");
        return InteractionResult::Pass;
    }
    // Le paiement d'abord : seules les cases payées entièrement sont posées (§7.4).
    let mut paid = plan.cells.len();
    if pays {
        let wanted = plan.cells.len() as u32 * plan.cost;
        let taken = Sources::of(&*host, player).take(host, player, &plan.item, wanted);
        if taken < wanted {
            diag!("{taken} {} pris sur {wanted}", plan.item);
        }
        paid = (taken / plan.cost) as usize;
        refund(host, player, &plan.item, taken % plan.cost);
    }
    if paid == 0 {
        return InteractionResult::Pass;
    }
    let cost = if pays { plan.cost } else { 0 };
    let mut placed: Vec<Placed> = Vec::new();
    let mut halves: Vec<(Pos, BlockKey)> = Vec::new();
    let mut sound: Option<BlockState> = None;
    let classes = view::Classes::default();
    let pose = Pose { level, block: plan.block, placed: &plan.placed, target: &plan.target, classes };
    for &c in &plan.cells[..paid] {
        let at = add(c, face.normal());
        // L'état se calcule juste avant sa pose : la forme d'un escalier voit les escaliers déjà posés par ce coup.
        let Some((state, orient, fluid)) = placed_state(&*host, &pose, at, face, look, upper_hit) else {
            diag!("état à poser introuvable en {at:?}");
            continue;
        };
        let half = other_half(&*host, level, at);
        match player.place_block(host, level, at, state, true) {
            Ok(()) => {
                sound.get_or_insert(state);
                halves.extend(half);
                placed.push(Placed { pos: at, block: plan.placed.id.clone(), orient, item: plan.item.clone(), cost, fluid });
            }
            Err(e) => diag!("pose refusée en {at:?} : {e:?}"),
        }
    }
    // Une case qui n'a pas été posée ne coûte rien : son paiement est rendu, et elle n'est pas notée.
    refund(host, player, &plan.item, (paid - placed.len()) as u32 * cost);
    let Some(state) = sound else {
        return InteractionResult::Pass;
    };
    // 1 point d'usure par case posée ; Solidité s'applique point par point.
    if let (true, Some(living)) = (wears, living) {
        living.hurt_and_break(host, EquipmentSlot::MainHand, placed.len() as i32);
    }
    // Une herbe sur deux blocs part en entier (§7.3) : l'autre moitié, si la pose ne l'a pas déjà emportée.
    if let Some(air) = host.block_state_id("minecraft:air") {
        for (half, block) in halves {
            if level.block(&*host, half) == Some(block) {
                let _ = player.place_block(host, level, half, air, true);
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
    let dim = dimension(&*host, player);
    server(|s| s.history.entry(player.uuid()).or_default().push(Action::Place { dim, cells: placed }));
    InteractionResult::Success
}

/// Ce qu'un clic gauche de baguette cassera (§8.1), calculé sans rien changer.
pub struct BreakPlan {
    pub level: LevelRef,
    pub tier: Tier,
    pub creative: bool,
    /// Le type `T` du bloc visé.
    pub block: BlockKey,
    /// `T` est-il un minerai (§8.3) ? Son butin est alors celui d'une pioche vanilla.
    pub ore: bool,
    /// Pour un bloc de construction, l'objet qui le pose : ce que rend chaque case (§8.3).
    pub item: Option<ItemKey>,
    /// Les cases de la couche `S`, dans l'ordre du parcours : celles qui cassent.
    pub cells: Vec<Pos>,
}

/// Le clic gauche de `player`, `stack` en main principale, sur la face `face` du bloc `pos` : quelles cases cassent
/// (§6, §8.1, §8.2), au plus `cap` en plus de la limite de la baguette. Ne change rien ; lu des deux côtés. Le
/// client, qui veut seulement savoir si la baguette casse, passe 1 : la couche n'est jamais vide quand le bloc
/// visé y entre.
pub fn plan_break(
    host: &dyn Host,
    player: PlayerRef,
    stack: &ItemStack,
    pos: Pos,
    face: Face,
    mode: Mode,
    cap: usize,
) -> Result<BreakPlan, Refusal> {
    let (tier, creative, durability) = wand(host, player, stack)?;
    let view = WorldView::of_player(host, player, pos).ok_or(Refusal::Nothing)?;
    let Breaking { block, ore, item } = breaking(host, &view, pos, tier)?;
    let cells = engine::layer(&view, pos, face, mode, engine::limit(tier, durability, None).min(cap));
    if cells.is_empty() {
        return Err(Refusal::Nothing);
    }
    Ok(BreakPlan { level: view.level, tier, creative, block, ore, item, cells })
}

/// Ce que donne le bloc visé quand la baguette le casse (§8.3).
struct Breaking {
    /// Son type `T`.
    block: BlockKey,
    ore: bool,
    /// Pour un bloc de construction, l'objet qui le pose.
    item: Option<ItemKey>,
}

/// La baguette du matériau `tier` casse-t-elle le bloc `pos` (§8.1, §8.2) ? `Nothing` si elle ne le casse pas.
fn breaking(host: &dyn Host, view: &WorldView, pos: Pos, tier: Tier) -> Result<Breaking, Refusal> {
    let state = view.level.block_state(host, pos).ok_or(Refusal::Nothing)?;
    let target = view.info(pos).ok_or(Refusal::Nothing)?;
    let block = state.block();
    // Le minerai d'abord : un minerai qui est aussi un bloc de construction donne le butin d'un minerai (§8.3).
    let ore = view::is_ore(host, block);
    let hardness = host.block_states().destroy_speed(state).unwrap_or(-1.0);
    if !engine::breakable(&target, ore, hardness, view::harvestable(host, block, tier)) {
        return Err(Refusal::Nothing);
    }
    // Un bloc de construction rend l'objet qui le pose : sans lui, la cible est refusée, rien ne se perd.
    let item = if ore {
        None
    } else {
        Some(host.block_item(block).filter(|&item| host.item_block(item) == Some(block)).ok_or(Refusal::Nothing)?)
    };
    Ok(Breaking { block, ore, item })
}

/// Le point d'accroche `left_click_block` du serveur : la baguette en main principale de `player` casse d'un coup la
/// couche du bloc `pos`, visé par sa face `face`, et rend vrai : le clic s'arrête alors là, sans minage. Faux quand
/// elle ne casse rien : le clic continue, comme celui d'une main vide (§8.1).
pub fn on_left_click(host: &mut dyn ServerHost, player: PlayerRef, pos: Pos, face: Face) -> bool {
    let living = host.living(player.entity());
    let Some(stack) = living.and_then(|living| living.hand_item(&*host, Hand::Main)) else {
        return false;
    };
    let plan = match plan_break(&*host, player, &stack, pos, face, mode(player.uuid()), usize::MAX) {
        Ok(plan) => plan,
        Err(Refusal::Worn) => {
            worn(host, player);
            return false;
        }
        Err(Refusal::Nothing | Refusal::Pending) => return false,
    };
    let level = plan.level;
    // En créatif, comme en vanilla : ni butin ni usure (§8.1).
    let survival = !plan.creative;
    // Le butin d'un minerai, en survie, est celui d'une pioche vanilla non enchantée du matériau de la baguette (§8.3).
    let tool = if plan.ore && survival {
        let pickaxe = engine::vanilla_tools(plan.tier)[0];
        let Some(key) = Identifier::parse(pickaxe).ok().and_then(|id| host.item_key(&id)) else {
            diag!("{pickaxe} introuvable : le minerai n'est pas cassé");
            return false;
        };
        Some(ItemStack::of(key))
    } else {
        None
    };
    let mut broken: Vec<Broken> = Vec::new();
    let mut loot: Vec<ItemStack> = Vec::new();
    for &c in &plan.cells {
        // Une case changée depuis le calcul (par la casse d'une voisine) reste en place.
        let Some(state) = level.block_state(&*host, c).filter(|state| state.block() == plan.block) else {
            continue;
        };
        let props = view::props_of(&*host, state);
        let (item, given, drops) = if let Some(tool) = &tool {
            // Le butin et l'XP du minerai, comme au minage ; les objets reviennent ici au lieu de tomber. Chaque
            // minerai joue aussi son effet de casse : `destroy_block` le joue toujours, et seul lui donne l'XP.
            let drops = match level.destroy_block(host, c, true, Some(tool), true) {
                Ok(Some(drops)) => drops,
                other => {
                    diag!("minerai non cassé en {c:?} : {other:?}");
                    continue;
                }
            };
            // Un minerai n'est jamais remis ni repris (§9) : son premier objet est noté pour mémoire.
            let first = drops.first().map(ItemStack::item);
            let given = drops.iter().filter(|drop| Some(drop.item()) == first).map(ItemStack::count).sum();
            (first.map(|item| item.id(&*host)).unwrap_or_default(), given, drops)
        } else {
            // Le bloc visé casse comme dans vanilla, avec son son et ses particules (l'événement 2001, que joue
            // `destroy_block`). Les autres cases sont retirées sans effet, pour éviter les ralentissements (§8.1).
            // En créatif, le client a déjà cassé le bloc visé de son côté, avec ses effets, comme en vanilla : il
            // est retiré sans effet lui aussi, pour un seul son.
            let gone = if c == pos && survival {
                level.destroy_block(host, c, false, None, false).map(|broke| broke.is_some())
            } else {
                Ok(level.remove_block(host, c, false))
            };
            if !matches!(gone, Ok(true)) {
                diag!("bloc non cassé en {c:?} : {gone:?}");
                continue;
            }
            // Exactement le bloc lui-même : 1 objet, 2 pour une dalle double (§8.3). Rien en créatif.
            let given = if survival { engine::self_drop_count(&props) } else { 0 };
            let drops = plan.item.and_then(|item| ItemStack::new(item, given)).into_iter().collect();
            (plan.item.map(|item| item.id(&*host)).unwrap_or_default(), given, drops)
        };
        loot.extend(drops);
        let orient = props.into_iter().filter(|(key, _)| ORIENTATION.contains(&key.as_str())).collect();
        broken.push(Broken { pos: c, block: plan.block.id(&*host), orient, item, given, ore: plan.ore });
    }
    if broken.is_empty() {
        return false;
    }
    for stack in merge(loot) {
        give(host, player, stack);
    }
    // 1 point d'usure par case cassée ; Solidité s'applique point par point.
    if let (true, Some(living)) = (survival && plan.tier.damageable(), living) {
        living.hurt_and_break(host, EquipmentSlot::MainHand, broken.len() as i32);
    }
    let dim = dimension(&*host, player);
    server(|s| s.history.entry(player.uuid()).or_default().push(Action::Break { dim, cells: broken }));
    true
}

/// Les piles de `stacks`, regroupées : une seule pile, de toute taille, par objet et composants.
fn merge(stacks: Vec<ItemStack>) -> Vec<ItemStack> {
    let mut merged: Vec<ItemStack> = Vec::new();
    for stack in stacks {
        if let Some(known) = merged.iter_mut().find(|known| known.is_stackable_with(&stack))
            && known.grow(stack.count()).is_ok()
        {
            continue;
        }
        merged.push(stack);
    }
    merged
}

/// Annule le dernier coup de baguette de `player`, s'il a eu lieu dans sa dimension (§9), et le dit dans sa barre
/// d'action.
fn undo(host: &mut dyn ServerHost, player: PlayerRef) {
    let dim = dimension(&*host, player);
    let action = server(|s| s.history.get_mut(&player.uuid()).and_then(|history| history.pop(&dim)));
    let plan = action.and_then(|action| apply_undo(host, player, &action));
    tell(host, player, &engine::undo_message(plan.as_ref()));
}

/// Applique l'annulation de `action`, et rend son plan ramené à ce qui a vraiment été fait (`done`, `take`). En
/// créatif, rien n'est rendu ni repris (#31).
fn apply_undo(host: &mut dyn ServerHost, player: PlayerRef, action: &Action) -> Option<UndoPlan> {
    let creative = player.is_creative(&*host).unwrap_or(false);
    let first = match action {
        Action::Place { cells, .. } => cells.first()?.pos,
        Action::Break { cells, .. } => cells.first()?.pos,
    };
    let Some(view) = WorldView::of_player(&*host, player, first) else {
        diag!("le monde du joueur ne se lit pas : rien n'est annulé");
        return None;
    };
    let level = view.level;
    let mut plan = engine::undo_plan(action, &view, creative);
    match action {
        Action::Place { cells, .. } => unplace(host, player, level, cells, &mut plan),
        Action::Break { cells, .. } => unbreak(host, player, level, cells, creative, &mut plan),
    }
    Some(plan)
}

/// Vide les cases de `plan.remove`, en y remettant la source d'eau ou de lave d'avant la pose (#49), et rend leur
/// coût. Une case que le jeu refuse de vider n'est pas comptée, et rien n'est rendu pour elle.
fn unplace(host: &mut dyn ServerHost, player: PlayerRef, level: LevelRef, cells: &[Placed], plan: &mut UndoPlan) {
    let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
    for (pos, fluid) in &plan.remove {
        let id = fluid.as_deref().unwrap_or("minecraft:air");
        let written = host.block_state_id(id).map(|state| level.set_block(host, *pos, state, flags));
        if matches!(written, Some(Ok(true))) {
            continue;
        }
        diag!("case {pos:?} non vidée : {written:?}");
        plan.done -= 1;
        if let Some(cell) = cells.iter().find(|cell| cell.pos == *pos)
            && let Some((_, count)) = plan.refund.iter_mut().find(|(item, _)| *item == cell.item)
        {
            *count = count.saturating_sub(cell.cost);
        }
    }
    for (item, count) in &plan.refund {
        refund(host, player, item, *count);
    }
}

/// Remet les cases de `plan.restore` (§9). Chacune est payée par ce que sa casse avait rendu, pris d'abord dans
/// l'inventaire dans l'ordre de §7.4. Une case que l'inventaire ne paie pas, ou que le jeu refuse, reste vide, et ce
/// qui a été pris pour elle revient au joueur. `done`, `restore` et `take` ne comptent ensuite que les cases remises.
fn unbreak(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    level: LevelRef,
    cells: &[Broken],
    creative: bool,
    plan: &mut UndoPlan,
) {
    // Par objet : combien ont été pris, et combien ont payé une case remise.
    let mut paid: Vec<(String, u32, u32)> = Vec::new();
    for (item, wanted) in &plan.take {
        let taken = Sources::of(&*host, player).take(host, player, item, *wanted);
        paid.push((item.clone(), taken, 0));
    }
    let noted: HashMap<Pos, &Broken> = cells.iter().map(|cell| (cell.pos, cell)).collect();
    let mut restored = Vec::new();
    for (pos, block, orient) in std::mem::take(&mut plan.restore) {
        let Some(cell) = noted.get(&pos) else {
            continue;
        };
        let cost = if creative { 0 } else { cell.given };
        let mut payment = paid.iter_mut().find(|(item, _, _)| *item == cell.item);
        let left = payment.as_deref().map_or(0, |(_, taken, spent)| taken - spent);
        // Il manque l'objet : la case est ignorée.
        if cost > left || !restore(host, player, level, pos, &block, &orient) {
            continue;
        }
        if let Some((_, _, spent)) = payment.as_mut() {
            *spent += cost;
        }
        restored.push((pos, block, orient));
    }
    plan.take.clear();
    for (item, taken, spent) in paid {
        refund(host, player, &item, taken - spent);
        if spent > 0 {
            plan.take.push((item, spent));
        }
    }
    plan.done = restored.len();
    plan.restore = restored;
}

/// Remet le bloc `block` dans la case `pos`, dans l'état d'une pose à la baguette avec l'orientation notée à la casse
/// (§9, §7.2). Rien d'autre de l'ancien état n'est remis. Faux quand le jeu refuse.
fn restore(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    level: LevelRef,
    pos: Pos,
    block: &str,
    orient: &[(String, String)],
) -> bool {
    let Some(key) = host.block_key(block) else {
        diag!("{block} inconnu : la case {pos:?} n'est pas remise");
        return false;
    };
    let Some(default) = host.block_state_default(key) else {
        diag!("{block} sans état : la case {pos:?} n'est pas remise");
        return false;
    };
    let placed = view::block_info(&*host, level, default, pos);
    // La pose copie l'orientation de sa cible : ici le bloc lui-même, avec celle notée à la casse. Elle a toutes les
    // propriétés d'orientation du bloc : la face, le regard et le point visé passés à `placed_state` ne servent pas.
    let target = BlockInfo { props: orient.to_vec(), ..placed.clone() };
    let classes = view::Classes::default();
    let pose = Pose { level, block: key, placed: &placed, target: &target, classes };
    let Some((state, _, _)) = placed_state(&*host, &pose, pos, Face::Up, Face::South, false) else {
        diag!("état à remettre introuvable en {pos:?}");
        return false;
    };
    match player.place_block(host, level, pos, state, true) {
        Ok(()) => true,
        Err(e) => {
            diag!("case {pos:?} non remise : {e:?}");
            false
        }
    }
}

/// « Baguette usée » dans la barre d'action de `player` (§6.4).
fn worn(host: &mut dyn ServerHost, player: PlayerRef) {
    tell(host, player, &engine::worn_message());
}

/// `msg` dans la barre d'action de `player`, dans la langue de son jeu.
fn tell(host: &mut dyn ServerHost, player: PlayerRef, msg: &engine::Msg) {
    if let Err(e) = player.action_bar(host, crate::text_of(msg)) {
        diag!("barre d'action : {e:?}");
    }
}

/// Rend `count` objets `item` au joueur (§7.4) : dans son inventaire, et à ses pieds ce qui n'y rentre pas.
fn refund(host: &mut dyn ServerHost, player: PlayerRef, item: &str, count: u32) {
    if count == 0 {
        return;
    }
    let stack = Identifier::parse(item).ok().and_then(|id| host.item_key(&id)).and_then(|key| ItemStack::new(key, count));
    match stack {
        Some(stack) => give(host, player, stack),
        None => diag!("{count} {item} à rendre : objet inconnu"),
    }
}

/// Ce qu'une case de l'inventaire peut contenir de l'objet `item`, `max_stack_size` de son prototype.
fn max_stack_size(host: &dyn Host, item: ItemKey) -> u32 {
    match host.item_default_component(item, "minecraft:max_stack_size") {
        Some(Tag::Int(n)) => u32::try_from(n).unwrap_or(1).max(1),
        _ => 64,
    }
}

/// `stack`, de toute taille, en piles d'au plus `max`.
fn piles(stack: ItemStack, max: u32) -> Vec<ItemStack> {
    let mut piles = Vec::new();
    let mut rest = Some(stack);
    while let Some(stack) = rest {
        let split = stack.split(max);
        piles.extend(split.taken);
        rest = split.remainder;
    }
    piles
}

/// Combien d'objets comme `stack` l'inventaire de `slots` peut encore prendre, comme `Inventory.add` les range : les
/// piles semblables de l'inventaire principal (0 à 35) et de la main gauche, puis les cases vides de l'inventaire
/// principal. Le contenu des bundles et des shulkers n'en fait pas partie.
fn room(slots: &[(u32, ItemStack)], stack: &ItemStack, max: u32) -> u32 {
    (0..36)
        .chain([OFFHAND_SLOT])
        .map(|slot| match slots.iter().find(|(s, _)| *s == slot) {
            Some((_, held)) if held.is_stackable_with(stack) => max.saturating_sub(held.count()),
            Some(_) => 0,
            None if slot < 36 => max,
            None => 0,
        })
        .sum()
}

/// Donne `stack`, de toute taille, à `player` (§8.3) : dans son inventaire, en complétant ses piles puis dans les
/// cases vides, comme `/give`. Ce qui n'y rentre pas tombe à ses pieds, comme ce que `/give` n'a pas pu donner.
fn give(host: &mut dyn ServerHost, player: PlayerRef, stack: ItemStack) {
    let max = max_stack_size(&*host, stack.item());
    let slots = player.inventory_slots(&*host).unwrap_or_default();
    let fits = room(&slots, &stack, max);
    let split = stack.split(fits);
    for pile in split.taken.map(|taken| piles(taken, max)).unwrap_or_default() {
        if let Err(e) = player.give_stack(host, pile.clone()) {
            diag!("{} objets non donnés ({e:?}) : posés aux pieds du joueur", pile.count());
            drop_at_feet(host, player, pile);
        }
    }
    for pile in split.remainder.map(|rest| piles(rest, max)).unwrap_or_default() {
        drop_at_feet(host, player, pile);
    }
}

/// Le délai avant de ramasser un objet posé aux pieds du joueur : celui du butin d'un bloc dans vanilla.
const PICKUP_DELAY: u32 = 10;

/// Pose `stack` au sol, aux pieds de `player` (§8.3), sans élan : `spawn_item` lui donnerait la petite vitesse au hasard
/// de vanilla, qui l'emmène jusqu'à un bloc plus loin.
fn drop_at_feet(host: &mut dyn ServerHost, player: PlayerRef, stack: ItemStack) {
    let count = stack.count();
    let Some((level, [x, y, z])) = player.level(&*host).zip(player.entity().position(&*host)) else {
        diag!("{count} objets perdus : le joueur n'est plus là");
        return;
    };
    match level.spawn_item_with_motion(host, x, y, z, stack, [0.0; 3], PICKUP_DELAY) {
        Ok(Some(_)) => {}
        other => diag!("{count} objets perdus : {other:?}"),
    }
}

/// Le bloc qu'écrit une pose à la baguette (§7.2) : son type, son état par défaut tel que le moteur le voit, et la
/// cible dont il copie l'orientation.
struct Pose<'a> {
    level: LevelRef,
    block: BlockKey,
    placed: &'a BlockInfo,
    target: &'a BlockInfo,
    /// Les tags des voisins déjà lus, pour les connexions d'une barrière, d'une vitre ou d'un muret.
    classes: view::Classes,
}

/// L'état à poser dans la case `at` (§7.2), avec l'orientation à noter et la source de liquide qu'elle contenait.
fn placed_state(
    host: &dyn Host,
    pose: &Pose,
    at: Pos,
    face: Face,
    look: Face,
    upper_hit: bool,
) -> Option<(BlockState, Vec<(String, String)>, Option<String>)> {
    let level = pose.level;
    let fluid = level.fluid_state(host, at).filter(|fluid| fluid.source).and_then(|fluid| {
        ["minecraft:water", "minecraft:lava"].into_iter().find(|id| host.fluid_key(id) == Some(fluid.fluid))
    });
    let water_source = fluid == Some("minecraft:water");
    let snow_above = level
        .block(host, add(at, [0, 1, 0]))
        .is_some_and(|block| host.block_in_tag(block, "minecraft:snow") == Some(true));
    let mut props = engine::placed_props(pose.target, pose.placed, face, look, upper_hit, water_source, snow_above);
    if pose.placed.family == engine::Family::Stairs {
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
    // Barrière, vitre, muret : les connexions se calculent d'après les voisins et le bloc du dessus, comme à la main ; le
    // jeu met ensuite à jour les voisins. Un voisin que le jeu ne dit pas : la case n'est pas posée, rien n'est deviné.
    if pose.placed.family == engine::Family::Connected {
        let kind = view::connected_kind(host, pose.block)?;
        let Some((around, above)) = view::surroundings(host, level, &pose.classes, at) else {
            diag!("voisins de {at:?} illisibles : la case n'est pas posée");
            return None;
        };
        props.extend(engine::connections(kind, around, &above));
    }
    let states = host.block_states();
    let mut state = host.block_state_default(pose.block)?;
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
