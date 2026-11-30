// Tâche 10 : le texte sous le viseur, l'infobulle, la molette et les contours de l'aperçu (§5, §10).
use engine::*;

// --- Le texte sous le viseur (§10) -----------------------------------------------------------

/// Un message : sa clé de langue et ses arguments.
fn msg(key: &'static str, args: Vec<MsgArg>) -> Msg {
    Msg { key, args }
}

/// Le nom d'un mode, en argument : sa clé de langue, traduite à son tour par le jeu.
fn mode_arg(mode: Mode) -> MsgArg {
    MsgArg::Key(mode.name_key().to_string())
}

#[test]
fn hud_label_counts() {
    assert_eq!(
        hud_label(Mode::NorthSouth, Some(27), Some(27), None, false),
        msg("wands_for_horizon.hud.counts", vec![mode_arg(Mode::NorthSouth), MsgArg::Count(27), MsgArg::Count(27)])
    );
    assert_eq!(
        hud_label(Mode::NoLock, Some(10), Some(25), None, false),
        msg("wands_for_horizon.hud.counts", vec![mode_arg(Mode::NoLock), MsgArg::Count(10), MsgArg::Count(25)])
    );
}

#[test]
fn hud_label_missing_items() {
    let expected =
        msg("wands_for_horizon.hud.missing", vec![mode_arg(Mode::NoLock), MsgArg::Text("pierre".to_string())]);
    assert_eq!(hud_label(Mode::NoLock, Some(0), Some(25), Some("pierre"), false), expected);
    assert_eq!(hud_label(Mode::NoLock, Some(0), Some(0), Some("pierre"), false), expected);
}

#[test]
fn hud_label_nothing_on_this_face() {
    // `None` des deux côtés : le mode n'a aucun axe dans le plan visé (Est-Ouest sur un mur face est).
    assert!(axes(Mode::EastWest, Face::East).is_empty());
    assert_eq!(
        hud_label(Mode::EastWest, None, None, None, false),
        msg("wands_for_horizon.hud.nothing", vec![mode_arg(Mode::EastWest)])
    );
    assert_eq!(
        hud_label(Mode::Horizontal, None, None, None, false),
        msg("wands_for_horizon.hud.nothing", vec![mode_arg(Mode::Horizontal)])
    );
}

#[test]
fn hud_label_mode_alone() {
    // Rien de valide n'est visé : aucune case d'un côté ni de l'autre. Le texte est le nom du mode, sans argument.
    assert_eq!(hud_label(Mode::Vertical, Some(0), Some(0), None, false), msg("wands_for_horizon.mode.vertical", vec![]));
    assert_eq!(hud_label(Mode::NoLock, Some(0), Some(0), None, false), msg("wands_for_horizon.mode.no_lock", vec![]));
}

#[test]
fn hud_label_worn() {
    let worn = msg("wands_for_horizon.worn", vec![]);
    assert_eq!(hud_label(Mode::NoLock, Some(25), Some(25), None, true), worn);
    assert_eq!(hud_label(Mode::EastWest, None, None, Some("pierre"), true), worn);
    assert_eq!(worn_message(), worn);
}

#[test]
fn hud_label_one_side_only() {
    // La partie qui vaut 0 ne s'écrit pas : une obsidienne que la baguette en pierre ne casse pas, un minerai
    // qu'elle ne pose pas.
    assert_eq!(
        hud_label(Mode::NorthSouth, Some(9), Some(0), None, false),
        msg("wands_for_horizon.hud.place", vec![mode_arg(Mode::NorthSouth), MsgArg::Count(9)])
    );
    assert_eq!(
        hud_label(Mode::NorthSouth, Some(0), Some(9), None, false),
        msg("wands_for_horizon.hud.break", vec![mode_arg(Mode::NorthSouth), MsgArg::Count(9)])
    );
}

#[test]
fn hud_label_every_mode_name() {
    let keys: Vec<&str> = (0..7)
        .map(|code| hud_label(Mode::from_u8(code).unwrap(), Some(0), Some(0), None, false).key)
        .collect();
    assert_eq!(
        keys,
        [
            "wands_for_horizon.mode.north_south",
            "wands_for_horizon.mode.north_south_vertical",
            "wands_for_horizon.mode.east_west",
            "wands_for_horizon.mode.east_west_vertical",
            "wands_for_horizon.mode.horizontal",
            "wands_for_horizon.mode.vertical",
            "wands_for_horizon.mode.no_lock",
        ]
    );
}

// --- L'infobulle (§10) -----------------------------------------------------------------------

#[test]
fn tooltip_lines() {
    let text = |s: &str| MsgArg::Text(s.to_string());
    assert_eq!(commands_line("M", "U"), msg("wands_for_horizon.tooltip.controls", vec![text("M"), text("U")]));
    // Les touches assignées, quelles qu'elles soient.
    assert_eq!(commands_line("N", "Ctrl + Z"), msg("wands_for_horizon.tooltip.controls", vec![text("N"), text("Ctrl + Z")]));
    // Les touches par défaut (contrainte globale), nommées d'après leur id quand la langue du jeu n'a pas de nom pour
    // elles : M et U.
    assert_eq!(
        commands_line(&key_short_name("key.keyboard.m"), &key_short_name("key.keyboard.u")),
        msg("wands_for_horizon.tooltip.controls", vec![text("M"), text("U")])
    );
    assert_eq!(key_short_name("key.mouse.4"), "4");
    assert_eq!(mode_line(Mode::NoLock), msg("wands_for_horizon.tooltip.mode", vec![mode_arg(Mode::NoLock)]));
    assert_eq!(
        mode_line(Mode::EastWestVertical),
        msg("wands_for_horizon.tooltip.mode", vec![mode_arg(Mode::EastWestVertical)])
    );
}

// --- La molette (§5) -------------------------------------------------------------------------

#[test]
fn wheel_adds_fractions() {
    let mut wheel = Wheel::new();
    for _ in 0..3 {
        assert_eq!(wheel.push(-0.25), 0);
    }
    assert_eq!(wheel.push(-0.25), -1);
    assert_eq!(wheel.push(2.0), 2);
}

#[test]
fn wheel_forgets_on_direction_change() {
    let mut wheel = Wheel::new();
    assert_eq!(wheel.push(0.9), 0);
    assert_eq!(wheel.push(-0.5), 0);
    assert_eq!(wheel.push(-0.5), -1);
}

#[test]
fn scroll_down_is_next_up_is_prev() {
    // Vers le bas (crans négatifs) : le mode suivant ; vers le haut : le précédent ; en boucle.
    assert_eq!(Mode::NoLock.scroll(-1), Mode::NorthSouth);
    assert_eq!(Mode::NoLock.scroll(1), Mode::Vertical);
    assert_eq!(Mode::NorthSouth.scroll(-2), Mode::EastWest);
    assert_eq!(Mode::EastWest.scroll(7), Mode::EastWest);
    assert_eq!(Mode::EastWest.scroll(0), Mode::EastWest);
}

#[test]
fn scroll_huge_step_is_reduced_first() {
    // Une valeur absurde (un périphérique détraqué) : le tour se réduit modulo 7 avant de compter, il ne boucle pas une
    // fois par cran. i32::MAX = 7 × 306 783 378 + 1 : un cran vers le haut ; |i32::MIN| = 2^31 ≡ 2 : deux vers le bas.
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send((Mode::NoLock.scroll(i32::MAX), Mode::NoLock.scroll(i32::MIN), Mode::NorthSouth.scroll(-7 * 1000 - 3)));
    });
    let modes = receiver.recv_timeout(std::time::Duration::from_secs(1)).expect("scroll ne doit pas boucler une fois par cran");
    assert_eq!(modes, (Mode::Vertical, Mode::NorthSouthVertical, Mode::EastWestVertical));
}

// --- Les contours (§10) ----------------------------------------------------------------------

const O: Pos = [0, 0, 0];

#[test]
fn silhouette_one_block() {
    assert_eq!(silhouette(&[O]).len(), 12);
}

#[test]
fn silhouette_two_adjacent() {
    let edges = silhouette(&[O, [1, 0, 0]]);
    assert_eq!(edges.len(), 16);
    // Les quatre arêtes de la face commune disparaissent.
    assert!(!edges.contains(&Edge([1, 0, 0], [1, 1, 0])));
    assert!(!edges.contains(&Edge([1, 0, 0], [1, 0, 1])));
}

#[test]
fn silhouette_two_diagonal() {
    // Deux blocs qui ne se touchent que par une arête : elle reste.
    let edges = silhouette(&[O, [1, 1, 0]]);
    assert_eq!(edges.len(), 23);
    assert!(edges.contains(&Edge([1, 1, 0], [1, 1, 1])));
}

#[test]
fn silhouette_flat_layer() {
    // Une couche 5×5 d'un bloc d'épaisseur : le tour du dessus et du dessous, et les quatre arêtes des coins.
    let cells: Vec<Pos> = (0..5).flat_map(|x| (0..5).map(move |z| [x, 0, z])).collect();
    let edges = silhouette(&cells);
    assert_eq!(edges.len(), 2 * 20 + 4);
    assert!(edges.contains(&Edge([0, 0, 0], [0, 1, 0])));
    assert!(!edges.contains(&Edge([1, 1, 1], [2, 1, 1])));
}

#[test]
fn silhouette_ignores_duplicates_and_sorts() {
    let edges = silhouette(&[O, [1, 1, 0], [5, 0, 0], O]);
    let mut sorted = edges.clone();
    sorted.sort();
    assert_eq!(edges, sorted);
    assert_eq!(edges.len(), 23 + 12);
    assert!(silhouette(&[]).is_empty());
}

#[test]
fn merge_edges_joins_straight_runs() {
    // La couche 5×5 : le tour du dessus et celui du dessous en 4 segments chacun, et les 4 arêtes des coins.
    let cells: Vec<Pos> = (0..5).flat_map(|x| (0..5).map(move |z| [x, 0, z])).collect();
    let merged = merge_edges(&silhouette(&cells));
    assert_eq!(merged.len(), 12);
    assert!(merged.contains(&Edge([0, 1, 0], [5, 1, 0])));
    assert!(merged.contains(&Edge([0, 0, 0], [0, 0, 5])));
    assert!(merged.contains(&Edge([5, 0, 5], [5, 1, 5])));
}

#[test]
fn merge_edges_keeps_gaps_and_corners() {
    // Deux blocs séparés par une case vide sur la même droite : rien ne les relie.
    let merged = merge_edges(&silhouette(&[O, [2, 0, 0]]));
    assert_eq!(merged.len(), 24);
    assert!(!merged.iter().any(|Edge(a, b)| a[0] == 0 && b[0] == 3));
    // Un seul bloc : rien à joindre.
    assert_eq!(merge_edges(&silhouette(&[O])), silhouette(&[O]));
    // En L : chaque côté reste un segment droit, aucun ne passe le coin.
    let merged = merge_edges(&silhouette(&[O, [1, 0, 0], [0, 0, 1]]));
    assert!(merged.contains(&Edge([0, 0, 0], [2, 0, 0])));
    assert!(merged.contains(&Edge([0, 0, 0], [0, 0, 2])));
    assert!(merged.iter().all(|Edge(a, b)| (0..3).filter(|&i| a[i] != b[i]).count() == 1));
}
