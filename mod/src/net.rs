// Les deux messages de Builder's Wand, du client vers le serveur (§11) : le mode du joueur (`builderswand:mode`) et
// l'appui sur U (`builderswand:undo`). Les deux sont optionnels, comme ceux d'Ultimine : la connexion à un serveur
// sans le mod marche, et ils ne partent pas.

use crate::engine::Mode;
use crate::server;
use mod_api::{ClientHost, PayloadCodec, PayloadId, Registrar, ToServer};
use std::sync::Mutex;

/// La version du protocole des deux messages.
pub const PROTOCOL: &str = "1";
const CHANNEL_MODE: &str = "builderswand:mode";
const CHANNEL_UNDO: &str = "builderswand:undo";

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

// Les jetons de la dernière inscription : un rechargement du mod en donne de nouveaux.
static MODE: Mutex<Option<ToServer<ModeMsg>>> = Mutex::new(None);
static UNDO: Mutex<Option<ToServer<UndoMsg>>> = Mutex::new(None);

pub fn register(r: &mut dyn Registrar) {
    let mut payloads = r.payload_handlers();
    let mut view = payloads.registrar(PROTOCOL).optional();
    let mode = view.play_to_server_typed::<ModeMsg>(PayloadId(CHANNEL_MODE.into()), server::on_mode);
    let undo = view.play_to_server_typed::<UndoMsg>(PayloadId(CHANNEL_UNDO.into()), server::on_undo);
    *lock(&MODE) = Some(mode);
    *lock(&UNDO) = Some(undo);
}

/// Envoie le mode du joueur au serveur. `false` s'il n'est pas parti (pas encore connecté, serveur sans le mod).
#[expect(dead_code, reason = "la touche M et la molette l'appellent à la tâche 10")]
pub fn send_mode(host: &mut dyn ClientHost, mode: Mode) -> bool {
    let token = lock(&MODE);
    token.as_ref().is_some_and(|t| t.send(host, &ModeMsg { mode: mode.code() }).is_ok())
}

/// Envoie un appui sur U au serveur. `false` s'il n'est pas parti.
pub fn send_undo(host: &mut dyn ClientHost) -> bool {
    let token = lock(&UNDO);
    token.as_ref().is_some_and(|t| t.send(host, &UndoMsg { _unused: 0 }).is_ok())
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
