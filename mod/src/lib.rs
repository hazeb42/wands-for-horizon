//! Builder's Wand pour Horizon : cinq baguettes qui prolongent ou retirent d'un coup une couche de
//! blocs, avec un aperçu, sept modes de verrouillage et une annulation. Réécrit à partir du
//! comportement de Better Builder's Wands, sans son code, sur l'API publique d'Horizon.
//!
//! - `engine.rs` : les couches, les modes, le paiement et l'annulation, sans rien du jeu
//!   (tests/engine).

/// Un diagnostic sur la sortie d'erreur du jeu. Le SDK ne passe pas de journal aux mods, et le
/// `log` de crates.io serait une autre copie du crate, sans logger branché. Pas encore utilisée.
#[allow(unused_macros)]
macro_rules! diag {
    ($($arg:tt)*) => { eprintln!("builderswand: {}", format_args!($($arg)*)) };
}

mod engine;

use mod_api::{self, Hooks, Registrar, RegistrationContext};

#[derive(Default)]
struct BuilderWand;

#[mod_api::horizon_mod]
impl Hooks for BuilderWand {
    /// Rien pour l'instant : les objets, les touches et les messages viennent avec les tâches suivantes.
    fn register(&self, _r: &mut dyn Registrar, _cx: &RegistrationContext) {}
}
