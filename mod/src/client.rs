// La moitié client de Wands for Horizon : les touches (§5), le mode du joueur et son envoi au serveur, l'appui sur U
// (§9), l'aperçu du bloc visé avec ses contours et son texte (§10), et l'infobulle des baguettes. Et ce que la
// baguette fera du bloc visé, pour qu'un appui maintenu ne recommence pas un coup (§8.1). La forme du bloc de la main
// gauche, que le client ne lit pas, est demandée au serveur.

use crate::engine::{self, Edge, Face, Mode, Msg, Pos, Tier, Wheel};
use crate::net::ShapeMsg;
use crate::server::{self, Refusal};
use crate::{net, view};
use mod_api::{BlockState, ClientHost, CrosshairTarget, DrawContext, Flow, GameMode, Hand, IPayloadContext, ItemKey};
use mod_api::{ItemStack, KeyRegistration, PlayerRef, Registrar, Text, WorldDepth, WorldDrawContext, WorldLine};
use std::collections::BTreeSet;
use std::sync::Mutex;

const MOD_ID: &str = "wands_for_horizon";
/// Les trois touches, sous « Wands for Horizon » dans Options > Commandes : leur id et leur touche par défaut.
const KEY_MODE: &str = "mode";
const KEY_UNDO: &str = "undo";
const KEY_WHEEL: &str = "wheel";
const KEYS: [(&str, &str); 3] = [
    (KEY_MODE, "key.keyboard.m"),
    (KEY_UNDO, "key.keyboard.u"),
    (KEY_WHEEL, "key.keyboard.grave.accent"),
];

/// Les contours de l'aperçu (§10) : blancs sur les cases que le clic droit pose, rouges sur celles que le clic gauche
/// casse.
const WHITE: u32 = 0xFFFF_FFFF;
const RED: u32 = 0xFFFF_4040;
const OUTLINE_WIDTH: f32 = 2.0;
const LABEL_COLOR: u32 = 0xFFFF_FFFF;
/// Le gris des lignes secondaires d'une infobulle de vanilla.
const TOOLTIP_COLOR: u32 = 0xFFAA_AAAA;

/// Ce dont dépend l'aperçu : il ne se refait que quand l'un d'eux change, jamais à chaque image (§10).
#[derive(Clone, PartialEq)]
struct Inputs {
    /// Le bloc visé, sa face et son état ; `None` quand le viseur n'est pas sur un bloc.
    target: Option<(Pos, Face, BlockState)>,
    mode: Mode,
    /// La baguette en main principale, avec son usure.
    held: ItemStack,
    /// L'inventaire principal et la main gauche, qui paient la pose (§7.4).
    inventory: Vec<ItemStack>,
    offhand: Option<ItemStack>,
    game_mode: Option<GameMode>,
    /// La langue du jeu : le texte sous le viseur se refait quand le joueur en change.
    language: Option<String>,
}

struct Client {
    /// Le mode du joueur, gardé jusqu'à la fermeture du jeu (§5).
    mode: Mode,
    /// Le mode que le serveur a reçu : `None` en arrivant dans un monde, jusqu'au premier envoi réussi.
    sent: Option<Mode>,
    /// M et U étaient-elles enfoncées, en jeu, au tick précédent ?
    mode_down: bool,
    undo_down: bool,
    wheel: Wheel,
    /// Ce qui a servi au dernier aperçu, `None` sans baguette en main principale.
    inputs: Option<Inputs>,
    /// Les arêtes des cases blanches et des cases rouges.
    white: Vec<Edge>,
    red: Vec<Edge>,
    /// Le texte sous le viseur, `None` sans baguette en main principale.
    label: Option<String>,
    /// Les blocs dont la forme a été demandée au serveur, par id.
    asked: BTreeSet<String>,
}

static CLIENT: Mutex<Client> = Mutex::new(Client {
    mode: Mode::DEFAULT,
    sent: None,
    mode_down: false,
    undo_down: false,
    wheel: Wheel::new(),
    inputs: None,
    white: Vec::new(),
    red: Vec::new(),
    label: None,
    asked: BTreeSet::new(),
});

fn client<T>(run: impl FnOnce(&mut Client) -> T) -> T {
    let mut guard = CLIENT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    run(&mut guard)
}

/// Le mode que le client affiche : celui que le serveur applique, une fois reçu (§5).
pub fn mode() -> Mode {
    client(|c| c.mode)
}

/// Les touches, réglables dans Options > Commandes (§5).
pub fn register_keys(r: &mut dyn Registrar) {
    for (id, key) in KEYS {
        r.register_key_mapping(
            KeyRegistration::new(id, key)
                .label(&format!("key.wands_for_horizon.{id}"))
                .category("key.categories.wands_for_horizon"),
        );
    }
}

/// Un tick du client. M et U comptent au moment où elles s'enfoncent, en jeu et sans écran ouvert, quel que soit
/// l'objet en main : M passe au mode suivant (§5), U part au serveur (§9). Puis le mode part au serveur s'il ne l'a
/// pas, la forme du bloc de la main gauche est demandée si elle ne l'a pas été, et l'aperçu se refait s'il a changé.
pub fn tick(host: &mut dyn ClientHost) {
    let playing = host.playing();
    let mode_down = playing && host.is_down(MOD_ID, KEY_MODE);
    let undo_down = playing && host.is_down(MOD_ID, KEY_UNDO);
    let (mode_pressed, undo_pressed) = client(|c| {
        let pressed = (mode_down && !c.mode_down, undo_down && !c.undo_down);
        c.mode_down = mode_down;
        c.undo_down = undo_down;
        pressed
    });
    if mode_pressed {
        client(|c| c.mode = c.mode.next());
    }
    send_mode(host);
    if undo_pressed && !net::send_undo(host) {
        diag!("annulation non envoyée : pas de serveur avec le mod");
    }
    ask_shape(host);
    preview(&*host);
}

/// Demande au serveur, une fois par bloc, si le bloc de la main gauche est un cube plein : le client ne lit pas la
/// forme d'un bloc qui n'est pas posé (`view::read_full_cube`), et elle décide si la baguette pose ce bloc ou copie la
/// cible (§7.1). Jusqu'à la réponse, l'aperçu n'annonce rien et le clic droit est laissé au serveur
/// (`Refusal::Pending`). Une question qui n'est pas partie (pas encore connecté) repart au tick suivant.
fn ask_shape(host: &mut dyn ClientHost) {
    let Some(player) = host.local_player() else {
        return;
    };
    let Some(block) = host
        .living(player.entity())
        .and_then(|living| living.hand_item(&*host, Hand::Off))
        .and_then(|held| host.item_block(held.item()))
    else {
        return;
    };
    let id = block.id(&*host);
    if view::told(&id).is_some() || client(|c| c.asked.contains(&id)) {
        return;
    }
    if net::ask_shape(host, &id) {
        client(|c| c.asked.insert(id));
    }
}

/// `wands_for_horizon:shape` : la réponse du serveur. Le client la retient, et l'aperçu se refait au tick suivant.
pub fn on_shape(msg: ShapeMsg, _cx: &mut dyn IPayloadContext) -> Result<(), String> {
    view::tell(msg.block, msg.full);
    client(|c| c.inputs = None);
    Ok(())
}

/// Envoie le mode au serveur s'il ne l'a pas : après un changement, et en arrivant dans un monde, dont le serveur ne
/// le connaît pas (il l'oublie à la déconnexion). Le message part avant le clic qui suit (point de vigilance 2). Un
/// envoi raté (pas encore connecté, serveur sans le mod) repart au tick suivant.
fn send_mode(host: &mut dyn ClientHost) {
    let (mode, sent) = client(|c| (c.mode, c.sent));
    if sent != Some(mode) && net::send_mode(host, mode) {
        client(|c| c.sent = Some(mode));
    }
}

/// La molette, `²` enfoncée et une baguette en main principale (§5) : un cran vers le bas donne le mode suivant, un
/// cran vers le haut le précédent, avec le cumul de la molette de Mine for Horizon. La barre d'objets ne défile pas.
pub fn wheel(host: &mut dyn ClientHost, steps: f64) -> Flow {
    if steps == 0.0 || !host.playing() || !host.is_down(MOD_ID, KEY_WHEEL) || held_wand(&*host).is_none() {
        return Flow::Continue;
    }
    let notches = client(|c| c.wheel.push(steps));
    if notches != 0 {
        client(|c| c.mode = c.mode.scroll(notches));
        send_mode(host);
        // Les contours et le texte suivent tout de suite (§10).
        preview(&*host);
    }
    Flow::Cancel
}

/// Le joueur local et la baguette qu'il tient en main principale.
fn held_wand(host: &dyn ClientHost) -> Option<(PlayerRef, ItemStack)> {
    let player = host.local_player()?;
    let held = host.living(player.entity())?.hand_item(host, Hand::Main)?;
    Tier::from_item(&held.item().id(host))?;
    Some((player, held))
}

/// Ce dont dépend l'aperçu maintenant, `None` sans baguette en main principale.
fn inputs(host: &dyn ClientHost, mode: Mode) -> Option<Inputs> {
    let (player, held) = held_wand(host)?;
    let target = match host.crosshair_target() {
        Some(CrosshairTarget::Block { pos, state, hit, .. }) => {
            Face::from_normal(hit.face).map(|face| ([pos.x, pos.y, pos.z], face, state))
        }
        _ => None,
    };
    Some(Inputs {
        target,
        mode,
        held,
        inventory: player.inventory(host).unwrap_or_default(),
        offhand: host.living(player.entity()).and_then(|living| living.hand_item(host, Hand::Off)),
        game_mode: player.game_mode(host),
        language: host.client_session().client_language(),
    })
}

/// Refait l'aperçu si ce dont il dépend a changé. Le texte est écrit par `diag!` quand il change : visible dans un
/// build natif, perdu dans le `.hmod` (voir `diag!`).
fn preview(host: &dyn ClientHost) {
    let inputs = inputs(host, client(|c| c.mode));
    if client(|c| c.inputs == inputs) {
        return;
    }
    let (white, red, label) = match &inputs {
        Some(inputs) => compute(host, inputs),
        None => (Vec::new(), Vec::new(), None),
    };
    client(|c| {
        if let Some(label) = label.as_ref().filter(|&label| c.label.as_ref() != Some(label)) {
            diag!("texte : {label}");
        }
        c.inputs = inputs;
        c.white = white;
        c.red = red;
        c.label = label;
    });
}

/// L'aperçu de `inputs` (§10) : les arêtes des cases blanches `S + n` et des cases rouges `S`, et le texte. Le même
/// calcul que le serveur (`server::preview`), avec le monde du client.
fn compute(host: &dyn ClientHost, inputs: &Inputs) -> (Vec<Edge>, Vec<Edge>, Option<String>) {
    let mode = inputs.mode;
    let text_only = |label: Msg| (Vec::new(), Vec::new(), say(host, &label));
    let Some(player) = host.local_player() else {
        return (Vec::new(), Vec::new(), None);
    };
    if matches!(server::wand(host, player, &inputs.held), Err(Refusal::Worn)) {
        return text_only(engine::hud_label(mode, None, None, None, true));
    }
    // Rien de valide n'est visé : le nom du mode seul.
    let alone = engine::hud_label(mode, Some(0), Some(0), None, false);
    let Some((pos, face, _)) = inputs.target else {
        return text_only(alone);
    };
    // Rien à faire ici, ou la forme du bloc de la main gauche n'est pas encore venue du serveur : aucun nombre.
    let Ok(preview) = server::preview(host, player, &inputs.held, pos, face, mode) else {
        return text_only(alone);
    };
    if engine::axes(mode, face).is_empty() {
        return text_only(engine::hud_label(mode, None, None, None, false));
    }
    let n = face.normal();
    let forward = |c: &Pos| [c[0] + n[0], c[1] + n[1], c[2] + n[2]];
    let placed: Vec<Pos> = preview.cells[..preview.place.unwrap_or(0)].iter().map(forward).collect();
    let broken: &[Pos] = if preview.breaks { &preview.cells } else { &[] };
    // « pas de <bloc> » seulement s'il y a une couche à payer.
    let missing = preview.missing.filter(|_| !preview.cells.is_empty()).map(|key| item_name(host, key));
    let label = say(host, &engine::hud_label(mode, Some(placed.len()), Some(broken.len()), missing.as_deref(), false));
    let outline = |cells: &[Pos]| engine::merge_edges(&engine::silhouette(cells));
    let red = outline(broken);
    // Toute la couche posée et cassée : les cases blanches sont les rouges, une case plus loin. Le même contour,
    // déplacé, sans le recalculer (la moitié du calcul pour 4096 cases).
    let white = if !placed.is_empty() && placed.len() == broken.len() {
        red.iter().map(|Edge(a, b)| Edge(forward(a), forward(b))).collect()
    } else {
        outline(&placed)
    };
    (white, red, label)
}

/// Le texte de `msg` dans la langue du jeu, pour le dessiner sous le viseur. `None` si le jeu refuse le composant : rien
/// ne s'affiche plutôt qu'une clé brute.
fn say(host: &dyn ClientHost, msg: &Msg) -> Option<String> {
    match host.text_string(&crate::text_of(msg)) {
        Ok(text) => Some(text),
        Err(e) => {
            diag!("texte {} non traduit : {e:?}", msg.key);
            None
        }
    }
}

/// Le nom d'un objet dans la langue du jeu, avec une minuscule au début, comme au milieu d'une phrase : « pierre ».
fn item_name(host: &dyn ClientHost, item: ItemKey) -> String {
    let name = host.hover_name(&ItemStack::of(item));
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => name,
    }
}

/// Le texte, centré sous le viseur, comme celui de Mine for Horizon (§10).
pub fn hud(draw: &mut dyn DrawContext) {
    let Some(label) = client(|c| c.label.clone()) else {
        return;
    };
    let [width, height] = draw.size();
    let x = (width - draw.text_width(&label)) / 2.0;
    draw.text(&label, [x, height / 2.0 + 12.0], LABEL_COLOR, true);
}

/// Les contours de l'aperçu, cachés par ce qui est devant, comme ceux de Mine for Horizon : les rouges, puis les blancs par
/// dessus, là où ils se touchent. Chaque bout est avancé de `TOWARD_CAMERA` vers la caméra : sur l'arête exacte, la
/// ligne se battrait avec les faces des blocs.
pub fn outline(draw: &mut dyn WorldDrawContext, camera: [f64; 3]) {
    const TOWARD_CAMERA: f64 = 0.02;
    let lift = |p: Pos| {
        let p = p.map(f64::from);
        let to = [camera[0] - p[0], camera[1] - p[1], camera[2] - p[2]];
        let length = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
        if length < 1e-6 {
            return p;
        }
        let k = TOWARD_CAMERA / length;
        [p[0] + to[0] * k, p[1] + to[1] * k, p[2] + to[2] * k]
    };
    let line = |&Edge(a, b): &Edge, color: u32| WorldLine::new(lift(a), lift(b), color, OUTLINE_WIDTH, WorldDepth::Tested);
    let lines: Vec<WorldLine> = client(|c| {
        c.red.iter().map(|edge| line(edge, RED)).chain(c.white.iter().map(|edge| line(edge, WHITE))).collect()
    });
    if !lines.is_empty()
        && let Err(e) = draw.lines(&lines)
    {
        diag!("contours non dessinés : {e:?}");
    }
}

/// L'infobulle d'une baguette (§10) : le mode du joueur, puis la ligne des commandes avec les touches assignées.
pub fn tooltip(host: &dyn ClientHost, lines: &mut Vec<(Text, u32)>) {
    lines.push((crate::text_of(&engine::mode_line(mode())), TOOLTIP_COLOR));
    let commands = engine::commands_line(&key_name(host, KEY_MODE), &key_name(host, KEY_UNDO));
    lines.push((crate::text_of(&commands), TOOLTIP_COLOR));
}

/// Le nom de la touche assignée à `id` : celle d'Options > Commandes, ou celle par défaut, avec ses touches de
/// modification. Le nom vient de la langue du jeu quand elle en a un (`key.keyboard.grave.accent` : « ` »), sinon de
/// l'id (`key.keyboard.m` : « M ») : vanilla nomme les lettres d'après le clavier, sans texte de langue. Le composant
/// `keybind`, qui donnerait le nom d'Options > Commandes, ne connaît pas les touches des mods dans Horizon : il rend
/// leur libellé (« Next mode »).
fn key_name(host: &dyn ClientHost, id: &str) -> String {
    let Some((key, modifiers)) = host.mod_key(MOD_ID, id) else {
        return String::new();
    };
    let short = engine::key_short_name(&key);
    let json = mod_api::serde_json::json!({ "translate": key.as_str(), "fallback": short.as_str() }).to_string();
    let name = host.text_from_json(&json).ok().flatten().and_then(|text| host.text_string(&text).ok()).unwrap_or(short);
    let held = [
        (modifiers.control(), engine::KEY_TOOLTIP_CTRL),
        (modifiers.shift(), engine::KEY_TOOLTIP_SHIFT),
        (modifiers.alt(), engine::KEY_TOOLTIP_ALT),
        (modifiers.super_key(), engine::KEY_TOOLTIP_SUPER),
    ];
    held.iter().filter(|(on, _)| *on).map(|(_, key)| format!("{} + ", translated(host, key))).collect::<String>() + &name
}

/// Le texte de la clé de langue `key` dans la langue du jeu. Une clé que la langue ne définit pas s'écrit telle quelle, et
/// `diag!` le dit : les deux fichiers de langue ont les mêmes clés (test `lang_keys_match`), et le jeu complète une
/// langue par l'anglais.
fn translated(host: &dyn ClientHost, key: &str) -> String {
    host.translate(key).unwrap_or_else(|| {
        diag!("clé de langue absente : {key}");
        key.to_string()
    })
}

/// Le monde se ferme, ou la dimension change : le serveur d'après ne connaît pas le mode, ni les formes déjà demandées,
/// et l'aperçu repart.
pub fn reset() {
    client(|c| {
        c.sent = None;
        c.inputs = None;
        c.white.clear();
        c.red.clear();
        c.label = None;
        c.asked.clear();
    });
    view::forget_told();
}

/// La baguette en main principale pose-t-elle contre le bloc visé (§7) ? La prévision du clic droit (`server::predict`),
/// avec le monde du client et le mode qu'il affiche : vrai quand elle garde le clic, ce qu'un appui maintenu ne doit pas
/// refaire. Le serveur refait tout le calcul au clic.
pub fn wand_places_here(host: &dyn ClientHost) -> bool {
    let Some(CrosshairTarget::Block { pos, hit, .. }) = host.crosshair_target() else {
        return false;
    };
    let (Some(face), Some((player, stack))) = (Face::from_normal(hit.face), held_wand(host)) else {
        return false;
    };
    server::predict(host, player, &stack, [pos.x, pos.y, pos.z], face, mode()).consumes_action()
}

/// La baguette en main principale casse-t-elle le bloc visé (§8.1) ? La même règle que le serveur (`plan_break`),
/// avec le monde du client et le mode qu'il affiche. Le serveur refait tout le calcul au clic.
pub fn wand_breaks_here(host: &dyn ClientHost) -> bool {
    let Some(CrosshairTarget::Block { pos, hit, .. }) = host.crosshair_target() else {
        return false;
    };
    let Some(face) = Face::from_normal(hit.face) else {
        return false;
    };
    let Some(player) = host.local_player() else {
        return false;
    };
    let Some(stack) = host.living(player.entity()).and_then(|living| living.hand_item(host, Hand::Main)) else {
        return false;
    };
    // Une seule case suffit à savoir que la couche n'est pas vide : pas de parcours entier à chaque tick.
    server::plan_break(host, player, &stack, [pos.x, pos.y, pos.z], face, mode(), 1).is_ok()
}
