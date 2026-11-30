// Tâche 4 : les deux langues. Tout texte vu par le joueur passe par une clé de langue (spec §5.3) : les deux fichiers de
// langue ont les mêmes clés, le code n'en émet aucune qui leur manque, et les mots français sont ceux d'avant.
use engine::*;
use std::collections::BTreeMap;

const LANG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mod/assets/wands_for_horizon/lang");
const SRC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mod/src");

/// Un fichier de langue : un objet JSON plat, de chaînes à chaînes. Le lecteur refuse tout ce qu'il ne connaît pas (une
/// clé en double, une échappation autre que `\"` et `\\`) : le jeu, lui, garderait la dernière clé sans rien dire.
fn load(file: &str) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(format!("{LANG}/{file}")).unwrap_or_else(|e| panic!("{file} : {e}"));
    let mut chars = text.chars().peekable();
    let skip_space = |chars: &mut std::iter::Peekable<std::str::Chars>| {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
    };
    let string = |chars: &mut std::iter::Peekable<std::str::Chars>| -> String {
        assert_eq!(chars.next(), Some('"'), "{file} : une chaîne était attendue");
        let mut out = String::new();
        loop {
            match chars.next().unwrap_or_else(|| panic!("{file} : chaîne non fermée")) {
                '"' => return out,
                '\\' => match chars.next() {
                    Some(c @ ('"' | '\\')) => out.push(c),
                    other => panic!("{file} : échappation non gérée : {other:?}"),
                },
                c => out.push(c),
            }
        }
    };
    let mut map = BTreeMap::new();
    skip_space(&mut chars);
    assert_eq!(chars.next(), Some('{'), "{file} : un objet JSON était attendu");
    loop {
        skip_space(&mut chars);
        let key = string(&mut chars);
        skip_space(&mut chars);
        assert_eq!(chars.next(), Some(':'), "{file} : « : » attendu après {key}");
        skip_space(&mut chars);
        let value = string(&mut chars);
        assert!(map.insert(key.clone(), value).is_none(), "{file} : la clé {key} est en double");
        skip_space(&mut chars);
        match chars.next() {
            Some(',') => {}
            Some('}') => break,
            other => panic!("{file} : « , » ou « }} » attendu après {key}, trouvé {other:?}"),
        }
    }
    skip_space(&mut chars);
    assert_eq!(chars.next(), None, "{file} : du texte après l'objet");
    map
}

/// Les clés de langue que le mod nomme lui-même : celles des messages du moteur (`KEYS` et les sept modes), les touches
/// et leur catégorie (client.rs les enregistre), et les noms des cinq objets.
fn code_keys() -> Vec<String> {
    let mut keys: Vec<String> = KEYS.iter().map(|k| k.to_string()).collect();
    keys.extend((0..7).map(|code| Mode::from_u8(code).unwrap().name_key().to_string()));
    keys.extend(["mode", "undo", "wheel"].map(|id| format!("key.wands_for_horizon.{id}")));
    keys.push("key.categories.wands_for_horizon".to_string());
    keys.extend(["stone", "iron", "diamond", "netherite", "unbreakable"].map(|tier| format!("item.wands_for_horizon.{tier}_wand")));
    keys
}

#[test]
fn lang_keys_match() {
    let en = load("en_us.json");
    let fr = load("fr_fr.json");
    let only_en: Vec<_> = en.keys().filter(|k| !fr.contains_key(*k)).collect();
    let only_fr: Vec<_> = fr.keys().filter(|k| !en.contains_key(*k)).collect();
    assert!(only_en.is_empty(), "clés seulement en anglais : {only_en:?}");
    assert!(only_fr.is_empty(), "clés seulement en français : {only_fr:?}");
    for key in code_keys() {
        assert!(en.contains_key(&key), "le code émet {key}, absente des deux langues");
    }
    // Aucune valeur vide, et les mêmes `%s` des deux côtés : un argument de plus ou de moins s'afficherait de travers.
    for (key, value) in &en {
        assert!(!value.trim().is_empty(), "{key} est vide en anglais");
        assert!(!fr[key].trim().is_empty(), "{key} est vide en français");
        assert_eq!(value.matches("%s").count(), fr[key].matches("%s").count(), "{key} : pas les mêmes %s en anglais et en français");
    }
}

/// Toute clé `wands_for_horizon.…` écrite entre guillemets dans le code du mod existe dans les deux langues : une faute
/// de frappe ou une clé oubliée dans `KEYS` s'y voit.
#[test]
fn keys_written_in_the_mod_exist() {
    let en = load("en_us.json");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(SRC).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for part in source.split("\"wands_for_horizon.").skip(1) {
            let key: String = part.chars().take_while(|c| c.is_ascii_lowercase() || *c == '_' || *c == '.').collect();
            found.push((path.file_name().unwrap().to_string_lossy().to_string(), format!("wands_for_horizon.{key}")));
        }
    }
    assert!(found.len() >= 10, "le code ne nomme presque aucune clé : {found:?}");
    for (file, key) in found {
        assert!(en.contains_key(&key), "{file} écrit {key}, absente de la langue");
    }
}

/// Les valeurs françaises, octet pour octet : les mots d'avant (spec §5.3). Le tableau de la tâche 4, puis les textes que
/// le tableau ne nomme pas (les variantes du texte sous le viseur, la ligne du mode de l'infobulle, les noms des
/// modificateurs de touche).
const FRENCH: [(&str, &str); 25] = [
    ("wands_for_horizon.mode.north_south", "Nord-Sud"),
    ("wands_for_horizon.mode.north_south_vertical", "Nord-Sud + vertical"),
    ("wands_for_horizon.mode.east_west", "Est-Ouest"),
    ("wands_for_horizon.mode.east_west_vertical", "Est-Ouest + vertical"),
    ("wands_for_horizon.mode.horizontal", "Horizontal"),
    ("wands_for_horizon.mode.vertical", "Vertical"),
    ("wands_for_horizon.mode.no_lock", "Sans verrou"),
    ("wands_for_horizon.hud.counts", "%s · pose %s · casse %s"),
    ("wands_for_horizon.hud.place", "%s · pose %s"),
    ("wands_for_horizon.hud.break", "%s · casse %s"),
    ("wands_for_horizon.hud.missing", "%s · pose 0 (pas de %s)"),
    ("wands_for_horizon.hud.nothing", "%s · rien sur cette face"),
    ("wands_for_horizon.worn", "Baguette usée"),
    ("wands_for_horizon.undo.done", "Annulé : %s blocs"),
    ("wands_for_horizon.undo.partial", "Annulé : %s blocs sur %s"),
    ("wands_for_horizon.undo.nothing", "Rien à annuler"),
    ("wands_for_horizon.tooltip.mode", "Mode : %s"),
    ("wands_for_horizon.tooltip.controls", "Clic droit : poser · Clic gauche : casser · %s : mode · %s : annuler"),
    ("wands_for_horizon.tooltip.ctrl", "Ctrl"),
    ("wands_for_horizon.tooltip.shift", "Maj"),
    ("wands_for_horizon.tooltip.alt", "Alt"),
    ("wands_for_horizon.tooltip.super", "Super"),
    ("item.wands_for_horizon.stone_wand", "Baguette en pierre"),
    ("key.wands_for_horizon.mode", "Mode suivant"),
    ("key.wands_for_horizon.wheel", "Mode à la molette (maintenir)"),
];

#[test]
fn fr_values_exact() {
    let fr = load("fr_fr.json");
    for (key, expected) in FRENCH {
        let value = fr.get(key).unwrap_or_else(|| panic!("{key} manque en français"));
        assert_eq!(value.as_bytes(), expected.as_bytes(), "{key}");
    }
}

/// Les valeurs anglaises du tableau de la tâche 4 : la traduction que la spec donne.
#[test]
fn en_values_exact() {
    let en = load("en_us.json");
    let expected = [
        ("wands_for_horizon.mode.north_south", "North-South"),
        ("wands_for_horizon.mode.north_south_vertical", "North-South + vertical"),
        ("wands_for_horizon.mode.east_west", "East-West"),
        ("wands_for_horizon.mode.east_west_vertical", "East-West + vertical"),
        ("wands_for_horizon.mode.horizontal", "Horizontal"),
        ("wands_for_horizon.mode.vertical", "Vertical"),
        ("wands_for_horizon.mode.no_lock", "No lock"),
        ("wands_for_horizon.hud.counts", "%s · place %s · break %s"),
        ("wands_for_horizon.hud.missing", "%s · place 0 (no %s)"),
        ("wands_for_horizon.hud.nothing", "%s · nothing on this face"),
        ("wands_for_horizon.worn", "Wand worn out"),
        ("wands_for_horizon.undo.done", "Undone: %s blocks"),
        ("wands_for_horizon.undo.partial", "Undone: %s of %s blocks"),
        ("wands_for_horizon.undo.nothing", "Nothing to undo"),
        ("wands_for_horizon.tooltip.controls", "Right click: place · Left click: break · %s: mode · %s: undo"),
    ];
    for (key, value) in expected {
        assert_eq!(en.get(key).map(String::as_str), Some(value), "{key}");
    }
}
