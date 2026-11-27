//! Builder's Wand pour Horizon : cinq baguettes qui prolongent ou retirent d'un coup une couche de
//! blocs, avec un aperçu, sept modes de verrouillage et une annulation. Réécrit à partir du
//! comportement de Better Builder's Wands, sans son code, sur l'API publique d'Horizon.
//!
//! - `engine.rs` : les couches, les modes, le paiement et l'annulation, sans rien du jeu
//!   (tests/engine).
//! - `view.rs` : le monde tel que le moteur le voit, côté client et côté serveur, et les piles qui paient.
//! - `server.rs` : le mode et l'historique de chaque joueur, la pose au clic droit, la casse au clic gauche et
//!   l'annulation.
//! - `client.rs` : les touches, l'appui sur U, et ce que la baguette fera du bloc visé, vu du client.
//! - `net.rs` : les deux messages du client au serveur, le mode et l'annulation.

/// Un diagnostic sur la sortie d'erreur du jeu. Le SDK ne passe pas de journal aux mods, et le
/// `log` de crates.io serait une autre copie du crate, sans logger branché.
macro_rules! diag {
    ($($arg:tt)*) => { eprintln!("builderswand: {}", format_args!($($arg)*)) };
}

mod client;
mod engine;
mod net;
mod server;
mod view;

use engine::Face;
use mod_api::{self, ClientHost, ClientTickPostEvent, Flow, Hand, Hooks, HostSide, InteractionAttempt, InteractionKey};
use mod_api::{InteractionKeyMappingTriggeredEvent, InteractionResult, ItemPart, LeftClickBlockEvent};
use mod_api::{PlayerLoggedOutEvent, Registrar, RegistrationContext, ServerHost, UseOnEvent};

/// Les cinq baguettes (§4).
const WANDS: [&str; 5] = [
    "builderswand:stone_wand",
    "builderswand:iron_wand",
    "builderswand:diamond_wand",
    "builderswand:netherite_wand",
    "builderswand:unbreakable_wand",
];

#[derive(Default)]
struct BuilderWand;

#[mod_api::horizon_mod]
impl Hooks for BuilderWand {
    /// Le comportement des baguettes, dont les objets viennent de data/builderswand/horizon/item/, les touches
    /// (Options > Commandes) et les deux messages.
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        for id in WANDS {
            let item = r.item_key(id);
            r.item_part(item, Wand);
        }
        client::register_keys(r);
        net::register(r);
    }

    /// Les touches, à chaque tick du client.
    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        client::tick(host);
    }

    /// Un joueur quitte le jeu : son historique d'annulation est oublié (§9).
    fn player_logged_out(&self, _host: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        server::on_logout(event.player);
    }

    /// Clic gauche sur un bloc : la baguette en main principale casse la couche d'un coup, et le clic s'arrête là,
    /// sans minage ni casse créative. Sinon il continue : le minage à la main (§8.1).
    fn left_click_block(&self, host: &mut dyn ServerHost, event: &mut LeftClickBlockEvent) -> Flow {
        let Some(player) = host.players().acting_player() else {
            return Flow::Continue;
        };
        let Some(face) = Face::from_normal(event.face) else {
            return Flow::Continue;
        };
        if server::on_left_click(host, player, event.pos, face) { Flow::Cancel } else { Flow::Continue }
    }

    /// Le bouton d'attaque, côté client. Quand la baguette casse le bloc visé, la pression passe une fois (le serveur
    /// casse la couche) et l'appui maintenu est annulé, sans balancer le bras : ni barre de progression, ni
    /// répétition. Sinon rien n'est annulé : c'est le minage à la main (§8.1).
    fn interaction_key_mapping_triggered(
        &self,
        host: &mut dyn ClientHost,
        event: &mut InteractionKeyMappingTriggeredEvent,
    ) -> Flow {
        if event.key == InteractionKey::Attack
            && event.attempt == InteractionAttempt::Held
            && client::wand_breaks_here(&*host)
        {
            event.swing_hand = false;
            return Flow::Cancel;
        }
        Flow::Continue
    }
}

/// Une baguette.
#[derive(Clone)]
struct Wand;

#[mod_api::horizon_part]
impl ItemPart for Wand {
    /// Clic droit sur un bloc, une fois que le bloc a laissé passer le clic (un coffre s'ouvre toujours) : la pose,
    /// en main principale seulement. Une baguette en main gauche ne fait rien.
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        if event.hand != Hand::Main {
            return None;
        }
        let face = Face::from_normal(event.face)?;
        Some(match host {
            HostSide::Server(host) => {
                let player = host.player(event.player)?;
                server::on_use_on(host, player, event.stack, event.pos, face, event.hit)
            }
            HostSide::Client(host) => {
                let player = host.player(event.player)?;
                server::predict(&*host, player, event.stack, event.pos, face)
            }
        })
    }
}
