// Les messages de Wands for Horizon (§11). Du client vers le serveur : le mode du joueur (`wands_for_horizon:mode`) et l'appui
// sur U (`wands_for_horizon:undo`). Et une question avec sa réponse : le client ne lit pas la forme d'un bloc qui n'est pas
// posé, il demande au serveur si le bloc de sa main gauche est un cube plein (`wands_for_horizon:shape_query`), et le serveur
// répond (`wands_for_horizon:shape`). Tous sont optionnels, comme ceux de Mine for Horizon : la connexion à un serveur sans le mod
// marche, et ils ne partent pas.

use crate::engine::Mode;
use crate::{client, server};
use mod_api::{ClientHost, IPayloadContext, PayloadCodec, PayloadId, Registrar, ToClient, ToServer};
use std::sync::Mutex;

/// La version du protocole des messages.
pub const PROTOCOL: &str = "1";
const CHANNEL_MODE: &str = "wands_for_horizon:mode";
const CHANNEL_UNDO: &str = "wands_for_horizon:undo";
const CHANNEL_SHAPE_QUERY: &str = "wands_for_horizon:shape_query";
const CHANNEL_SHAPE: &str = "wands_for_horizon:shape";

/// Le mode choisi par le joueur, par son code (`Mode::code`, de 0 à 6).
#[derive(PayloadCodec)]
pub struct ModeMsg {
    pub mode: u8,
}

/// Un appui sur U. Il ne porte rien : le serveur sait qui l'envoie.
#[derive(PayloadCodec)]
pub struct UndoMsg {
    pub _unused: u8,
}

/// La question du client : la forme de collision de l'état par défaut du bloc `block` (`minecraft:stone`) est-elle un
/// cube plein ?
#[derive(PayloadCodec)]
pub struct ShapeQuery {
    pub block: String,
}

/// La réponse du serveur, pour le bloc `block`.
#[derive(PayloadCodec)]
pub struct ShapeMsg {
    pub block: String,
    pub full: bool,
}

// Les jetons de la dernière inscription : un rechargement du mod en donne de nouveaux.
static MODE: Mutex<Option<ToServer<ModeMsg>>> = Mutex::new(None);
static UNDO: Mutex<Option<ToServer<UndoMsg>>> = Mutex::new(None);
static SHAPE_QUERY: Mutex<Option<ToServer<ShapeQuery>>> = Mutex::new(None);
static SHAPE: Mutex<Option<ToClient<ShapeMsg>>> = Mutex::new(None);

pub fn register(r: &mut dyn Registrar) {
    let mut payloads = r.payload_handlers();
    let mut view = payloads.registrar(PROTOCOL).optional();
    let mode = view.play_to_server_typed::<ModeMsg>(PayloadId(CHANNEL_MODE.into()), server::on_mode);
    let undo = view.play_to_server_typed::<UndoMsg>(PayloadId(CHANNEL_UNDO.into()), server::on_undo);
    let query = view.play_to_server_typed::<ShapeQuery>(PayloadId(CHANNEL_SHAPE_QUERY.into()), server::on_shape_query);
    let shape = view.play_to_client_typed::<ShapeMsg>(PayloadId(CHANNEL_SHAPE.into()), client::on_shape);
    *lock(&MODE) = Some(mode);
    *lock(&UNDO) = Some(undo);
    *lock(&SHAPE_QUERY) = Some(query);
    *lock(&SHAPE) = Some(shape);
}

/// Envoie le mode du joueur au serveur. `false` s'il n'est pas parti (pas encore connecté, serveur sans le mod).
pub fn send_mode(host: &mut dyn ClientHost, mode: Mode) -> bool {
    let token = lock(&MODE);
    token.as_ref().is_some_and(|t| t.send(host, &ModeMsg { mode: mode.code() }).is_ok())
}

/// Envoie un appui sur U au serveur. `false` s'il n'est pas parti.
pub fn send_undo(host: &mut dyn ClientHost) -> bool {
    let token = lock(&UNDO);
    token.as_ref().is_some_and(|t| t.send(host, &UndoMsg { _unused: 0 }).is_ok())
}

/// Demande au serveur la forme du bloc `block`. `false` si la question n'est pas partie.
pub fn ask_shape(host: &mut dyn ClientHost, block: &str) -> bool {
    let token = lock(&SHAPE_QUERY);
    token.as_ref().is_some_and(|t| t.send(host, &ShapeQuery { block: block.to_string() }).is_ok())
}

/// Répond au client qui a posé la question `cx`.
pub fn answer_shape(cx: &mut dyn IPayloadContext, answer: &ShapeMsg) {
    let token = lock(&SHAPE);
    match token.as_ref().map(|t| t.reply(cx, answer)) {
        Some(Ok(_)) => {}
        other => diag!("forme de {} non envoyée : {other:?}", answer.block),
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
