// La moitié client de Builder's Wand : ce que la baguette fera du bloc visé, vu du client, pour que le clic gauche
// garde la main quand elle casse (§8.1).

use crate::engine::{Face, Mode};
use crate::server;
use mod_api::{ClientHost, CrosshairTarget, Hand};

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
