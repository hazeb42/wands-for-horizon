//! Builder's Wand pour Horizon : cinq baguettes qui prolongent ou retirent d'un coup une couche de
//! blocs, avec un aperçu, sept modes de verrouillage et une annulation. Réécrit à partir du
//! comportement de Better Builder's Wands, sans son code, sur l'API publique d'Horizon.
//!
//! - `engine.rs` : les couches, les modes, le paiement et l'annulation, sans rien du jeu
//!   (tests/engine).
//! - `view.rs` : le monde tel que le moteur le voit, côté client et côté serveur, et les piles qui paient.
//! - `server.rs` : le mode et l'historique de chaque joueur, et la pose au clic droit.

/// Un diagnostic sur la sortie d'erreur du jeu. Le SDK ne passe pas de journal aux mods, et le
/// `log` de crates.io serait une autre copie du crate, sans logger branché.
macro_rules! diag {
    ($($arg:tt)*) => { eprintln!("builderswand: {}", format_args!($($arg)*)) };
}

mod engine;
mod server;
mod view;

use engine::Face;
use mod_api::{self, Hand, Hooks, HostSide, InteractionResult, ItemPart, Registrar, RegistrationContext, UseOnEvent};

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
    /// Le comportement des baguettes ; leurs objets viennent de data/builderswand/horizon/item/.
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        for id in WANDS {
            let item = r.item_key(id);
            r.item_part(item, Wand);
        }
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
