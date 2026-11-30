//! Wands for Horizon : cinq baguettes qui prolongent ou retirent d'un coup une couche de
//! blocs, avec un aperçu, sept modes de verrouillage et une annulation. Réécrit à partir du
//! comportement d'un mod de baguettes de construction de Minecraft, sans son code, sur l'API publique d'Horizon.
//!
//! - `engine.rs` : les couches, les modes, le paiement et l'annulation, sans rien du jeu
//!   (tests/engine).
//! - `view.rs` : le monde tel que le moteur le voit, côté client et côté serveur, et les piles qui paient.
//! - `server.rs` : le mode et l'historique de chaque joueur, la pose au clic droit, la casse au clic gauche et
//!   l'annulation.
//! - `client.rs` : les touches, le mode, l'appui sur U, l'aperçu (contours et texte sous le viseur), l'infobulle,
//!   et ce que la baguette fera du bloc visé, vu du client.
//! - `net.rs` : les messages : le mode et l'annulation, du client au serveur, et la forme d'un bloc, que le client
//!   demande au serveur.

/// Un diagnostic sur la sortie d'erreur du jeu. Le SDK ne passe pas de journal aux mods, et le
/// `log` de crates.io serait une autre copie du crate, sans logger branché. Dans le `.hmod`
/// (wasm32-unknown-unknown), la sortie d'erreur ne va nulle part : le message n'apparaît que dans un
/// build natif. Le SDK n'envoie au jeu que le texte d'une panique, par une fonction qui n'est pas publique.
macro_rules! diag {
    ($($arg:tt)*) => { eprintln!("wands_for_horizon: {}", format_args!($($arg)*)) };
}

mod client;
mod engine;
mod net;
mod server;
mod view;

use engine::{Face, Msg, MsgArg};
use mod_api::{self, ClientHost, ClientLevelUnloadEvent, ClientTickPostEvent, Flow, Hand, Hooks, HostSide};
use mod_api::{InteractionAttempt, InteractionKey, InteractionKeyMappingTriggeredEvent, InteractionResult, ItemPart};
use mod_api::{LeftClickBlockEvent, MouseScrollingEvent, PlayerLoggedOutEvent, Registrar, RegistrationContext};
use mod_api::{RenderGuiPostEvent, RenderLevelStage, RenderLevelStageEvent, ServerHost, Text, TooltipEvent, UseOnEvent};

/// Les cinq baguettes (§4).
const WANDS: [&str; 5] = [
    "wands_for_horizon:stone_wand",
    "wands_for_horizon:iron_wand",
    "wands_for_horizon:diamond_wand",
    "wands_for_horizon:netherite_wand",
    "wands_for_horizon:unbreakable_wand",
];

/// Le texte du jeu d'un message du moteur : une clé de langue et ses arguments, que le jeu traduit dans la langue de
/// celui qui lit (le joueur qui voit la barre d'action ou l'infobulle, pas celui qui a lancé le coup).
fn text_of(msg: &Msg) -> Text {
    let args = msg
        .args
        .iter()
        .map(|arg| match arg {
            MsgArg::Text(text) => Text::literal(text.as_str()),
            MsgArg::Key(key) => Text::translate(key.as_str(), Vec::new()),
            MsgArg::Count(count) => Text::literal(count.to_string()),
        })
        .collect();
    Text::translate(msg.key, args)
}

#[derive(Default)]
struct WandsForHorizon;

#[mod_api::horizon_mod]
impl Hooks for WandsForHorizon {
    /// Le comportement des baguettes, dont les objets viennent de data/wands_for_horizon/horizon/item/, les touches
    /// (Options > Commandes) et les deux messages.
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        for id in WANDS {
            let item = r.item_key(id);
            r.item_part(item, Wand);
        }
        client::register_keys(r);
        net::register(r);
    }

    /// Les touches, l'envoi du mode et l'aperçu, à chaque tick du client.
    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        client::tick(host);
    }

    /// La molette change de mode, `²` enfoncée et une baguette en main, à la place de la barre d'objets (§5).
    fn mouse_scrolling(&self, host: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        client::wheel(host, event.scroll[1])
    }

    /// Le texte sous le viseur (§10).
    fn render_gui_post(&self, _host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        client::hud(&mut *event.draw);
    }

    /// Les contours de l'aperçu, après l'eau et le verre pour rester visibles à travers (§10).
    fn render_level_stage(&self, _host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        if event.stage == RenderLevelStage::AfterTranslucentBlocks {
            client::outline(&mut *event.draw, event.view.camera);
        }
    }

    /// Le monde du client se ferme, ou change de dimension : le mode repartira au serveur.
    fn client_level_unload(&self, _host: &mut dyn ClientHost, _event: &mut ClientLevelUnloadEvent<'_>) {
        client::reset();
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

    /// Les boutons d'attaque et d'utilisation, côté client : un coup par pression. Quand la baguette casse le bloc visé
    /// (attaque) ou pose contre lui (utilisation, en main principale), la pression passe une fois (le serveur fait le
    /// coup) et l'appui maintenu est annulé, sans balancer le bras : ni barre de progression, ni couche répétée tous les
    /// 4 ticks. Sinon rien n'est annulé : le minage à la main (§8.1), ou l'utilisation maintenue de vanilla (la main
    /// gauche, par exemple).
    fn interaction_key_mapping_triggered(
        &self,
        host: &mut dyn ClientHost,
        event: &mut InteractionKeyMappingTriggeredEvent,
    ) -> Flow {
        if event.attempt != InteractionAttempt::Held {
            return Flow::Continue;
        }
        let wand_acts = match event.key {
            InteractionKey::Attack => client::wand_breaks_here(&*host),
            InteractionKey::Use => event.hand == Hand::Main && client::wand_places_here(&*host),
            _ => false,
        };
        if wand_acts {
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
                server::predict(&*host, player, event.stack, event.pos, face, client::mode())
            }
        })
    }

    /// L'infobulle d'une baguette : le mode du joueur et les commandes (§10).
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        client::tooltip(host, event.lines);
    }
}
