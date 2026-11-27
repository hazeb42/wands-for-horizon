// La moitié client de Builder's Wand : les touches (§5), l'appui sur U envoyé au serveur (§9), et ce que la baguette
// fera du bloc visé, vu du client, pour que le clic gauche garde la main quand elle casse (§8.1).

use crate::engine::{Face, Mode};
use crate::{net, server};
use mod_api::{ClientHost, CrosshairTarget, Hand, KeyRegistration, Registrar};
use std::sync::atomic::{AtomicBool, Ordering};

const MOD_ID: &str = "builderswand";
/// Les trois touches, sous « Builder's Wand » dans Options > Commandes : leur id et leur touche par défaut.
const KEY_MODE: &str = "mode";
const KEY_UNDO: &str = "undo";
const KEY_WHEEL: &str = "wheel";
const KEYS: [(&str, &str); 3] = [
    (KEY_MODE, "key.keyboard.m"),
    (KEY_UNDO, "key.keyboard.u"),
    (KEY_WHEEL, "key.keyboard.grave.accent"),
];

/// U était-elle enfoncée, en jeu, au tick précédent ?
static UNDO_DOWN: AtomicBool = AtomicBool::new(false);

/// Les touches, réglables dans Options > Commandes (§5).
pub fn register_keys(r: &mut dyn Registrar) {
    for (id, key) in KEYS {
        r.register_key_mapping(
            KeyRegistration::new(id, key)
                .label(&format!("key.builderswand.{id}"))
                .category("key.categories.builderswand"),
        );
    }
}

/// Un tick du client : un appui sur U, en jeu et sans écran ouvert, part au serveur une fois, au moment où la touche
/// s'enfonce (§9). Quel que soit l'objet en main.
pub fn tick(host: &mut dyn ClientHost) {
    let down = host.playing() && host.is_down(MOD_ID, KEY_UNDO);
    let was_down = UNDO_DOWN.swap(down, Ordering::Relaxed);
    if down && !was_down && !net::send_undo(host) {
        diag!("annulation non envoyée : pas de serveur avec le mod");
    }
}

/// La baguette en main principale casse-t-elle le bloc visé (§8.1) ? La même règle que le serveur (`plan_break`),
/// avec le monde du client. Le serveur refait tout le calcul au clic, sans rien recevoir du client.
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
    // Une seule case suffit à savoir que la couche n'est pas vide : pas de parcours entier à chaque tick. Le mode
    // est celui de départ, comme pour `predict` : le client ne connaît pas encore celui du joueur (tâche 10).
    server::plan_break(host, player, &stack, [pos.x, pos.y, pos.z], face, Mode::DEFAULT, 1).is_ok()
}
