#!/usr/bin/env python3
"""Scénarios en jeu de Wands for Horizon : python3 tools/e2e.py [noms...]. Le jeu de test doit tourner
(E2E_HOME=$PWD/target/e2e tools/test_instance.sh play). Chaque scénario réussi écrit « nom ok ».

Le jeu de test est en `en_us` (`lang:en_us` dans son options.txt) : les textes que les scénarios lisent sont les anglais. Les
scénarios `language_*` changent la langue du jeu (`options-set lang`) et la remettent en `en_us` avant de finir."""
import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
E2E_HOME = pathlib.Path(os.environ["E2E_HOME"])
# La copie du jeu que lance tools/test_instance.sh play.
VERSION = E2E_HOME / "horizon"
SCENARIOS = {}


def ctl(*args) -> str:
    env = dict(os.environ, HORIZON_HOME=str(E2E_HOME))
    command = [str(VERSION / "horizon-ctl"), "--socket", str(E2E_HOME / "c.sock"), *map(str, args)]
    done = subprocess.run(command, env=env, capture_output=True, text=True, timeout=180)
    if done.returncode != 0:
        raise RuntimeError(f"{' '.join(map(str, args))}: {done.stderr.strip() or done.stdout.strip()}")
    return done.stdout


def ctl_json(*args) -> dict:
    return json.loads(ctl(*args))


def check(condition, message) -> None:
    if not condition:
        raise AssertionError(message)


class Skip(Exception):
    """Un scénario qui ne peut pas tourner dans ce jeu de test : `main` l'écrit « SKIP », sans le compter en échec."""


def count(x1, y1, z1, x2, y2, z2) -> dict:
    """Les blocs non-air d'une boîte, par id sans `minecraft:`."""
    reply = ctl_json("blocks", x1, y1, z1, x2, y2, z2)
    counts = reply.get("counts", reply)
    return {name.removeprefix("minecraft:"): n for name, n in counts.items() if isinstance(n, int)}


def reset_arena(mode="survival") -> None:
    """Une arène vide à y = 200, le joueur au-dessus du sol, aucune touche enfoncée."""
    if ctl_json("state")["screen"] == "dead":
        ctl("respawn")
        ctl("wait", 5)
    ctl("release")
    ctl("command", "gamerule send_command_feedback false")
    ctl("command", "gamemode creative")
    ctl("command", "difficulty peaceful")  # pas de monstres pendant les scénarios
    ctl("time", 6000)
    ctl("tp", 20.5, 202, 10.5)
    ctl("wait-ready")
    ctl("fill", 0, 200, 0, 40, 232, 40, "air")
    ctl("fill", 0, 200, 0, 40, 200, 40, "stone")
    ctl("command", "kill @e[type=item]")
    ctl("command", "kill @e[type=experience_orb]")
    ctl("tp", 20.5, 201, 10.5)
    ctl("look", 0, 0)
    ctl("command", "clear")
    ctl("command", "effect clear @s")
    ctl("command", "effect give @s minecraft:instant_health 1 10")
    ctl("command", "effect give @s minecraft:saturation 1 20")
    ctl("command", f"gamemode {mode}")
    ctl("wait", 2)


def scenario(function):
    SCENARIOS[function.__name__] = function
    return function


def hold(item: str) -> None:
    """Met `item` dans la main et la sélectionne (barre d'objets, case 1). La case 1 est écrite par son nom
    (`hotbar.0`) : `weapon.mainhand` viserait encore l'ancienne case si le serveur n'a pas reçu la sélection."""
    ctl("select", 1)
    ctl("command", f"item replace entity @s hotbar.0 with {item}")
    ctl("wait", 2)


def with_mine() -> bool:
    """Le jeu de test charge-t-il Mine for Horizon aussi (`E2E_MINE`) ? Il prend alors `²` et la molette sans baguette."""
    return bool(os.environ.get("E2E_MINE"))


def no_panic() -> None:
    log = ctl("logs", "--lines", 3000).lower()
    check("panicked" not in log, "panic dans le log")


# --- Scénarios -------------------------------------------------------------------------------


def loaded_mods() -> tuple[int, dict]:
    """Les mods wasm que le jeu a chargés : leur nombre d'après le log (« wasm mods loaded (N) »), et leurs ids.
    Le log ne les nomme pas ; il dit où le jeu a écrit leur contenu, et son horizon-enabled-mods.json les liste."""
    log = ctl("logs", "--lines", 3000)
    loaded = re.findall(r"wasm mods loaded \((\d+)\)", log)
    content = re.findall(r"content from \d+ mod\(s\) in (\S+)", log)
    check(loaded, "le log ne dit pas « wasm mods loaded »")
    check(content, "le log ne dit pas où est le contenu des mods")
    enabled = pathlib.Path(content[-1]) / "horizon-enabled-mods.json"
    return int(loaded[-1]), json.loads(enabled.read_text())


@scenario
def mod_loaded():
    """Le jeu de test charge dist/wands_for_horizon.hmod : l'arène se remet, le log le dit, rien n'a paniqué."""
    reset_arena()
    check(count(0, 200, 0, 40, 200, 40).get("stone") == 41 * 41, "le sol de l'arène n'est pas complet")
    number, ids = loaded_mods()
    check(number >= 1, "aucun mod wasm chargé")
    check("wands_for_horizon" in ids, f"wands_for_horizon n'est pas chargé : {ids}")
    no_panic()


WANDS = {  # baguette : durabilité (None : incassable)
    "stone": 131,
    "iron": 250,
    "diamond": 1561,
    "netherite": 2031,
    "unbreakable": None,
}
# Le nom de chaque baguette dans un jeu en `en_us` : `/give` le rend entre crochets (« Gave 2 [Stone Wand] to … »).
NAMES = {
    "stone": "Stone Wand",
    "iron": "Iron Wand",
    "diamond": "Diamond Wand",
    "netherite": "Netherite Wand",
    "unbreakable": "Unbreakable Wand",
}


def say(command: str) -> str:
    """Ce que le jeu répond à une commande : son retour est « ok » même quand elle échoue, c'est le texte qui le dit."""
    reply = " | ".join(ctl_json("command", command)["chat"])
    ctl("wait", 2)  # le client n'a l'inventaire qu'un tick ou deux après
    return reply


def set_random_tick_speed(speed: int) -> int:
    """Règle la vitesse des ticks aléatoires et rend celle d'avant. Coupe ensuite le retour des commandes, comme le laisse
    `reset_arena`."""
    ctl("command", "gamerule send_command_feedback true")
    try:
        before = say("gamerule random_tick_speed")
        found = re.search(r"random_tick_speed is currently set to:? (\d+)", before)
        check(found, f"vitesse des ticks aléatoires illisible : {before!r}")
        after = say(f"gamerule random_tick_speed {speed}")
        check(re.search(rf"random_tick_speed is now set to:? {speed}\b|random_tick_speed is already set to:? {speed}\b", after),
              f"vitesse des ticks aléatoires non réglée : {after!r}")
    finally:
        ctl("command", "gamerule send_command_feedback false")
    return int(found.group(1))


def stacks() -> list[dict]:
    """Les piles de l'inventaire, barre d'objets d'abord, sans les cases vides."""
    inventory = ctl_json("inventory")
    return [stack for stack in inventory["hotbar"] + inventory["main"] if stack["item"]]


def open_block(block: str) -> list[dict]:
    """Pose `block` devant le joueur, l'ouvre et rend les cases de son écran (inventaire du joueur compris)."""
    ctl("setblock", 20, 201, 12, block)
    ctl("wait", 3)  # le client doit avoir reçu le bloc avant d'interagir
    ctl("interact", 20, 201, 12, "up")
    ctl("wait", 3)
    return ctl_json("screen")["slots"]


@scenario
def wands_exist():
    """Les cinq baguettes existent : une pile de 1, la durabilité du tableau, l'enchantement de l'usure, aucune
    combustion au four, les recettes ; la baguette en pierre se fabrique à l'établi."""
    reset_arena("survival")
    ctl("command", "gamerule send_command_feedback true")
    for tier, durability in WANDS.items():
        item = f"wands_for_horizon:{tier}_wand"
        ctl("command", "clear")
        reply = say(f"give @s {item} 2")
        check("Gave 2" in reply, f"/give {item} : {reply}")
        check(f"[{NAMES[tier]}]" in reply, f"{tier} : le nom en en_us devrait être « {NAMES[tier]} » : {reply}")
        # Deux piles de 1 : `max_stack_size` vaut 1.
        found = stacks()
        check(
            [(s["item"], s["count"]) for s in found] == [(item, 1)] * 2,
            f"{tier} : attendu deux piles de 1, vu {found}",
        )
        if durability is not None:
            check(found[0].get("max_damage") == durability, f"{tier} : max_damage {found[0].get('max_damage')} != {durability}")
            check(found[0].get("durability_left") == durability, f"{tier} : durability_left {found[0]}")
        # L'incassable n'a ni `max_damage` ni `enchantable` ; les autres les ont. Le prédicat d'objet de `execute`
        # lit la présence du composant lui-même, ce que `inventory` ne montre pas.
        hold(item)
        for component in ("minecraft:max_damage", "minecraft:enchantable"):
            reply = say(f"execute if items entity @s weapon.mainhand *[{component}]")
            check(
                reply.startswith("Test passed") == (durability is not None),
                f"{tier} : {component} devrait être {'présent' if durability is not None else 'absent'} : {reply}",
            )
        # L'usure s'enchante (Solidité, Raccommodage) sauf pour l'incassable.
        for enchantment in ("minecraft:unbreaking 3", "minecraft:mending 1"):
            reply = say(f"enchant @s {enchantment}")
            if durability is None:
                check("cannot support" in reply, f"{tier} : {enchantment} aurait dû échouer : {reply}")
            else:
                check("Applied enchantment" in reply, f"{tier} : {enchantment} a échoué : {reply}")
    # Une baguette n'est pas un combustible : le Maj-clic sur un four la laisse dans l'inventaire.
    ctl("command", "clear")
    say("give @s wands_for_horizon:netherite_wand 1")
    try:
        open_block("furnace")
        ctl("click-slot", 0, "shift")
        fuel = next(s for s in ctl_json("screen")["slots"] if s["slot"] == 301)
    finally:
        ctl("close")
    ctl("wait", 2)
    check(fuel["item"] is None, f"la baguette en netherite est un combustible : {fuel}")
    check([s["item"] for s in stacks()] == ["wands_for_horizon:netherite_wand"], f"la baguette a quitté l'inventaire : {stacks()}")
    # Les quatre autres recettes existent.
    for tier in ("iron", "diamond", "netherite", "unbreakable"):
        ctl("command", f"recipe take @s wands_for_horizon:{tier}_wand")
        reply = say(f"recipe give @s wands_for_horizon:{tier}_wand")
        check("Unlocked 1 recipe" in reply, f"recette {tier} : {reply}")
    # La baguette en pierre se fabrique à l'établi : la pierre taillée en haut à droite (case 102), les bâtons au
    # centre et en bas à gauche (104, 106), la poudre de redstone en bas à droite (108).
    ctl("command", "clear")
    ctl("command", "recipe take @s wands_for_horizon:stone_wand")
    say("give @s minecraft:cobblestone 1")
    say("give @s minecraft:stick 2")
    say("give @s minecraft:redstone 1")
    try:
        slots = open_block("crafting_table")
        cobblestone = next(s["slot"] for s in slots if s["item"] == "minecraft:cobblestone")
        sticks = next(s["slot"] for s in slots if s["item"] == "minecraft:stick")
        redstone = next(s["slot"] for s in slots if s["item"] == "minecraft:redstone")
        ctl("click-slot", cobblestone)
        ctl("click-slot", 102)
        ctl("click-slot", sticks)
        ctl("click-slot", 104, "right")
        ctl("click-slot", 106, "right")
        ctl("click-slot", redstone)
        ctl("click-slot", 108)
        result = next(s for s in ctl_json("screen")["slots"] if s["slot"] == 200)
        # La baguette, et non la lance vanilla dont la diagonale seule a le même motif.
        check(
            result["item"] == "wands_for_horizon:stone_wand",
            f"le résultat de l'établi est {result['item']}, pas la baguette en pierre",
        )
        ctl("click-slot", 200, "shift")
    finally:
        ctl("close")
    ctl("wait", 2)  # le client n'a l'inventaire qu'un tick ou deux après
    check(
        [s["item"] for s in stacks()] == ["wands_for_horizon:stone_wand"],
        f"la baguette fabriquée n'est pas dans l'inventaire : {stacks()}",
    )
    no_panic()


@scenario
def wand_enchantable():
    """Solidité et Raccommodage s'appliquent à une baguette en fer : l'étiquette `enchantable/durability` (dans
    mod/data/minecraft/tags/item/enchantable/) porte l'id du mod. On relit les enchantements de la pile après la
    commande, et un enchantement d'arme (Tranchant) reste refusé : l'étiquette ne rend pas la baguette enchantable à
    tout."""
    reset_arena("survival")
    ctl("command", "gamerule send_command_feedback true")
    item = "wands_for_horizon:iron_wand"
    say(f"give @s {item} 1")
    hold(item)

    def enchantments() -> dict:
        wand = next((s for s in stacks() if s["item"] == item), None)
        check(wand is not None, f"la baguette n'est plus dans l'inventaire : {stacks()}")
        return json.loads(wand.get("components") or "{}").get("minecraft:enchantments", {})

    check(enchantments() == {}, f"la baguette neuve est déjà enchantée : {enchantments()}")
    for enchantment in ("minecraft:unbreaking 3", "minecraft:mending 1"):
        reply = say(f"enchant @s {enchantment}")
        check("Applied enchantment" in reply, f"{enchantment} sur {item} : {reply}")
    check(
        enchantments() == {"minecraft:unbreaking": 3, "minecraft:mending": 1},
        f"les enchantements de la baguette : {enchantments()}",
    )
    reply = say("enchant @s minecraft:sharpness 1")
    check("cannot support" in reply, f"Tranchant aurait dû être refusé : {reply}")
    check("minecraft:sharpness" not in enchantments(), f"Tranchant est sur la baguette : {enchantments()}")
    no_panic()


# --- Pose au clic droit (§7) ------------------------------------------------------------------
# Le joueur est en (20.5, 201, 10.5) et regarde le sud. Un sol de pierre 5×5 posé sur l'arène, en y = 201 (x 18 à 22,
# z 12 à 16), est seul dans son plan : la couche de sa face du dessus est ce sol, et les blocs se posent en y = 202.

STONE_PLACE = "minecraft:block.stone.place"


def give(item: str, count: int = 1) -> None:
    ctl("command", f"give @s {item} {count}")
    ctl("wait", 2)  # le client n'a l'inventaire qu'un tick ou deux après


def offhand(item: str, count: int) -> None:
    ctl("command", f"item replace entity @s weapon.offhand with {item} {count}")
    ctl("wait", 2)


def floor_5x5() -> None:
    ctl("fill", 18, 201, 12, 22, 201, 16, "stone")


def wand_click(x: int, y: int, z: int, face: str | None = None) -> None:
    """Vise une face du bloc et fait un clic droit, comme un joueur."""
    ctl("wait", 3)  # le client doit avoir reçu les blocs posés juste avant pour les viser
    ctl("look-at", "block", x, y, z, *([face] if face else []))
    ctl("mouse", "right", "click")
    ctl("wait", 4)


def hold_use(x: int, y: int, z: int, face: str, ticks: int) -> dict:
    """Vise une face du bloc et maintient le bouton droit `ticks` ticks. Rend l'état du client juste avant de relâcher
    (`looking_at` : le bloc visé)."""
    ctl("wait", 3)
    ctl("look-at", "block", x, y, z, face)
    ctl("mouse", "right", "down")
    try:
        ctl("wait", ticks)
        state = ctl_json("state")
    finally:
        ctl("mouse", "right", "up")
    ctl("wait", 4)
    return state


def held() -> dict:
    """La pile de la main principale, avec `durability_left` pour une baguette usable."""
    return ctl_json("inventory")["held"]


def item_count(item: str) -> int:
    """Le nombre de `item` dans l'inventaire, main gauche comprise (pas le contenu des bundles ni des shulkers)."""
    inventory = ctl_json("inventory")
    found = inventory["hotbar"] + inventory["main"] + [inventory["offhand"]]
    return sum(stack["count"] for stack in found if stack["item"] == item)


def heard(sound: str) -> int:
    """Combien de fois le client a entendu `sound` depuis le lancement."""
    return ctl_json("status").get("heard", {}).get(sound, 0)


@scenario
def place_floor():
    """Sans verrou, baguette en fer, 64 pierres : un clic sur le dessus d'un sol 5×5 pose 25 pierres au-dessus, en
    paie 25, use la baguette de 25 et ne joue qu'un son."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    floor_5x5()
    before = heard(STONE_PLACE)
    wand_click(20, 201, 14, "up")
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 25}, f"couche posée : {count(18, 202, 12, 22, 202, 16)}")
    check(count(10, 202, 5, 30, 210, 25) == {"stone": 25}, f"posé hors de la couche : {count(10, 202, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 39, f"pierres restantes : {item_count('minecraft:stone')} au lieu de 39")
    check(held().get("durability_left") == 225, f"durabilité : {held()}")
    sounds = heard(STONE_PLACE) - before
    check(sounds == 1, f"{sounds} sons de pose au lieu d'un")
    no_panic()


@scenario
def place_limit():
    """La baguette en pierre pose au plus 9 blocs par coup, sur un sol 10×10."""
    reset_arena("survival")
    hold("wands_for_horizon:stone_wand")
    give("minecraft:stone", 64)
    ctl("fill", 16, 201, 12, 25, 201, 21, "stone")
    wand_click(20, 201, 14, "up")
    check(count(10, 202, 5, 30, 210, 25) == {"stone": 9}, f"posé : {count(10, 202, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 55, f"pierres restantes : {item_count('minecraft:stone')}")
    check(held().get("durability_left") == 122, f"durabilité : {held()}")
    no_panic()


@scenario
def place_wall_offhand():
    """Des escaliers en chêne en main gauche, sur un mur de pierre 5×5 : les 25 cases posées sont des escaliers en
    chêne, payés par la main gauche."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    offhand("minecraft:oak_stairs", 64)
    ctl("fill", 18, 201, 13, 22, 205, 13, "stone")
    wand_click(20, 203, 13, "north")
    check(count(18, 201, 12, 22, 205, 12) == {"oak_stairs": 25}, f"devant le mur : {count(18, 201, 12, 22, 205, 12)}")
    check(count(10, 201, 5, 30, 210, 12) == {"oak_stairs": 25}, f"posé ailleurs : {count(10, 201, 5, 30, 210, 12)}")
    check(item_count("minecraft:oak_stairs") == 39, f"escaliers restants : {item_count('minecraft:oak_stairs')}")
    no_panic()


@scenario
def place_through_water_grass():
    """Devant un mur de pierre 5×2, une source d'eau (tenue par du verre) et des herbes hautes, dont la moitié haute
    dépasse le mur : les dalles de la main gauche y sont posées, celle de l'eau `waterlogged=true`, et la moitié
    haute des herbes part avec la basse. Le verre et la terre qui porte les herbes ferment leur case du mur."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    offhand("minecraft:stone_slab", 64)
    ctl("fill", 18, 201, 13, 22, 202, 13, "stone")
    for x, y, z in ((17, 201, 12), (18, 201, 11), (19, 201, 12)):
        ctl("setblock", x, y, z, "glass")
    ctl("setblock", 18, 201, 12, "water")
    ctl("setblock", 21, 201, 12, "dirt")
    ctl("command", "setblock 21 202 12 minecraft:tall_grass[half=lower]")
    ctl("command", "setblock 21 203 12 minecraft:tall_grass[half=upper]")
    ctl("wait", 3)
    check(ctl_json("block", 21, 203, 12)["state"].startswith("minecraft:tall_grass"), "les herbes hautes ne tiennent pas")
    wand_click(20, 202, 13, "north")
    front = count(17, 201, 12, 23, 203, 12)
    check(front == {"stone_slab": 8, "glass": 2, "dirt": 1}, f"devant le mur : {front}")
    water = ctl_json("block", 18, 201, 12)["state"]
    check("waterlogged=true" in water, f"la dalle posée dans l'eau : {water}")
    grass = ctl_json("block", 21, 202, 12)["state"]
    check(grass.startswith("minecraft:stone_slab") and "waterlogged=false" in grass, f"la dalle des herbes : {grass}")
    check(item_count("minecraft:stone_slab") == 56, f"dalles restantes : {item_count('minecraft:stone_slab')}")
    no_panic()


@scenario
def place_sources():
    """Aucune pierre en vrac, 9 dans un bundle et 16 dans une shulker : les 25 sont posées, le bundle et la shulker
    sont vides après."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give('minecraft:bundle[bundle_contents=[{id:"minecraft:stone",count:9}]]')
    give('minecraft:shulker_box[container=[{slot:0,item:{id:"minecraft:stone",count:16}}]]')
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(10, 202, 5, 30, 210, 25) == {"stone": 25}, f"posé : {count(10, 202, 5, 30, 210, 25)}")
    for item in ("minecraft:bundle", "minecraft:shulker_box"):
        found = [stack for stack in stacks() if stack["item"] == item]
        check(len(found) == 1, f"{item} : {found}")
        check("stone" not in found[0].get("components", ""), f"{item} n'est pas vide : {found[0]}")
    check(held().get("durability_left") == 225, f"durabilité : {held()}")
    no_panic()


@scenario
def place_not_enough():
    """10 pierres pour 25 cases : 10 sont posées."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 10)
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(10, 202, 5, 30, 210, 25) == {"stone": 10}, f"posé : {count(10, 202, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 0, f"pierres restantes : {item_count('minecraft:stone')}")
    check(held().get("durability_left") == 240, f"durabilité : {held()}")
    no_panic()


@scenario
def place_durability_limit():
    """Une baguette en fer à 6 de durabilité pose 5 blocs sur 25 cases, en paie 5 et finit à 1 : elle ne se casse
    jamais elle-même (§6.4)."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand[damage=244]")
    check(held().get("durability_left") == 6, f"durabilité de départ : {held()}")
    give("minecraft:stone", 64)
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(10, 202, 5, 30, 210, 25) == {"stone": 5}, f"posé : {count(10, 202, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 59, f"pierres restantes : {item_count('minecraft:stone')}")
    check(held().get("durability_left") == 1, f"durabilité : {held()}")
    no_panic()


@scenario
def place_double_slab_cost():
    """Une dalle double coûte 2 dalles (§7.5) : sur un sol de dalles doubles, avec 3 dalles, une seule dalle double est
    posée, 2 dalles sont prises et 1 reste."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone_slab", 3)
    ctl("command", "fill 18 201 12 22 201 16 minecraft:stone_slab[type=double]")
    wand_click(20, 201, 14, "up")
    check(count(10, 202, 5, 30, 210, 25) == {"stone_slab": 1}, f"posé : {count(10, 202, 5, 30, 210, 25)}")
    state = ctl_json("block", 20, 202, 14)["state"]
    check(state.startswith("minecraft:stone_slab") and "type=double" in state, f"la dalle posée : {state}")
    check(item_count("minecraft:stone_slab") == 1, f"dalles restantes : {item_count('minecraft:stone_slab')}")
    check(held().get("durability_left") == 249, f"durabilité : {held()}")
    no_panic()


@scenario
def place_player_cells_excluded():
    """Point de vigilance 1 : le joueur debout sur le sol 5×5, à cheval sur deux cases (x = 20.0). Ses deux cases restent
    vides, les 23 autres sont posées : il n'est jamais enfermé."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    floor_5x5()
    ctl("tp", 20.0, 202, 14.5)
    ctl("wait", 3)
    position = ctl_json("state")["player"]["position"]
    check(position == [20.0, 202.0, 14.5], f"le joueur n'est pas à cheval sur deux cases : {position}")
    wand_click(20, 201, 16, "up")
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 23}, f"couche posée : {count(18, 202, 12, 22, 202, 16)}")
    for x in (19, 20):
        check(ctl_json("block", x, 202, 14)["state"] == "minecraft:air", f"la case du joueur en x = {x} est remplie")
    check(item_count("minecraft:stone") == 41, f"pierres restantes : {item_count('minecraft:stone')}")
    no_panic()


@scenario
def place_worn():
    """Une baguette en fer à 1 de durabilité ne pose rien et affiche « Wand worn out »."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand[damage=249]")
    check(held().get("durability_left") == 1, f"durabilité de départ : {held()}")
    give("minecraft:stone", 64)
    floor_5x5()
    ctl("command", 'title @s actionbar "-"')
    ctl("wait", 2)
    wand_click(20, 201, 14, "up")
    check(count(10, 202, 5, 30, 210, 25) == {}, f"posé : {count(10, 202, 5, 30, 210, 25)}")
    actionbar = ctl_json("messages", 1)["actionbar"]
    check(actionbar == "Wand worn out", f"barre d'action : {actionbar!r}")
    check(item_count("minecraft:stone") == 64, f"pierres restantes : {item_count('minecraft:stone')}")
    check(held().get("durability_left") == 1, f"durabilité : {held()}")
    no_panic()


@scenario
def chest_still_opens():
    """Un clic droit sur un coffre, baguette en main, ouvre le coffre et ne pose rien. Accroupi, la baguette est
    utilisée : le coffre est refusé (entité de bloc), rien n'est posé et aucun écran ne s'ouvre."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    ctl("setblock", 20, 201, 12, "chest")
    ctl("wait", 3)
    try:
        wand_click(20, 201, 12, "up")
        screen = ctl_json("screen")["screen"]
    finally:
        ctl("close")
    ctl("wait", 2)
    check(screen != "playing", "l'écran du coffre ne s'est pas ouvert")
    check(count(10, 201, 5, 30, 210, 25) == {"chest": 1}, f"posé : {count(10, 201, 5, 30, 210, 25)}")
    ctl("key", "shift", "down")
    try:
        ctl("wait", 3)
        wand_click(20, 201, 12, "up")
        screen = ctl_json("screen")["screen"]
    finally:
        ctl("key", "shift", "up")
        ctl("close")
    check(screen == "playing", f"accroupi, un écran s'est ouvert : {screen}")
    check(count(10, 201, 5, 30, 210, 25) == {"chest": 1}, f"accroupi, posé : {count(10, 201, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 64, f"pierres restantes : {item_count('minecraft:stone')}")
    no_panic()


@scenario
def creative_free():
    """En créatif, la baguette pose sans rien consommer ni s'user."""
    reset_arena("creative")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(10, 202, 5, 30, 210, 25) == {"stone": 25}, f"posé : {count(10, 202, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 64, f"pierres restantes : {item_count('minecraft:stone')}")
    check(held().get("durability_left") == 250, f"durabilité : {held()}")
    no_panic()


@scenario
def torch_target_refused():
    """Une torche n'est pas un bloc de construction : un clic dessus ne fait rien, même avec des torches à poser."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:torch", 64)
    ctl("setblock", 20, 201, 12, "torch")
    ctl("wait", 3)
    wand_click(20, 201, 12)
    check(count(10, 201, 5, 30, 210, 25) == {"torch": 1}, f"posé : {count(10, 201, 5, 30, 210, 25)}")
    check(item_count("minecraft:torch") == 64, f"torches restantes : {item_count('minecraft:torch')}")
    no_panic()


@scenario
def place_hold_no_repeat():
    """Le bouton droit maintenu 2 s sur le dessus d'un sol 5×5 ne pose qu'une couche : 25 pierres payées, 25 points
    d'usure. Le viseur passe alors sur la couche posée, que la baguette prolongerait, mais l'appui maintenu ne recommence
    pas : un coup par appui, comme la casse (§8.1). Un nouveau clic, lui, pose."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    floor_5x5()
    state = hold_use(20, 201, 14, "up", 40)
    layer = count(18, 202, 12, 22, 202, 16)
    placed = count(10, 202, 5, 30, 220, 25)
    aimed = (state["looking_at"].get("block") or {}).get("pos")
    check(layer == {"stone": 25}, f"couche : {layer}")
    check(placed == {"stone": 25}, f"posé en tout : {placed} au lieu d'une couche de 25 pierres")
    check(item_count("minecraft:stone") == 39, f"pierres restantes : {item_count('minecraft:stone')} au lieu de 39")
    check(held().get("durability_left") == 225, f"durabilité : {held()} (225 pour une couche)")
    check(aimed is not None and aimed[1] == 202, f"le viseur n'est pas sur la couche posée : {aimed}")
    ctl("mouse", "right", "click")
    ctl("wait", 4)
    after = count(10, 202, 5, 30, 220, 25).get("stone", 0)
    check(after > 25, f"un nouveau clic ne pose rien : {after} pierres posées")
    no_panic()


@scenario
def place_offhand_full_block():
    """Une pierre, bloc plein, en main gauche ; un sol 5×5 de pierres taillées, dont le joueur n'a aucune. Le serveur pose
    25 pierres, payées par la main gauche (§7.1). Le client le prévoit aussi : il ne lit pas la forme d'un bloc qui n'est
    pas posé, le serveur la lui dit.
    - Le clic droit du client n'est pas `Pass` : il ne tente pas en plus la pose à la main du bloc de la main gauche, et on
      n'entend qu'un son de pose, celui de la baguette.
    - L'aperçu : preview_offhand (pierre en main gauche) et preview_offhand_control (le même sol, 64 pierres taillées
      dans l'inventaire, rien en main gauche) doivent montrer le même texte, « No lock · place 25 · break 25 », et les
      mêmes contours : leurs pixels blancs purs (le texte, les contours blancs) sont les mêmes. Les captures se lisent
      aussi à la main."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    ctl("command", "item replace entity @s inventory.0 with minecraft:stone_bricks 64")
    ctl("fill", 18, 201, 12, 22, 201, 16, "stone_bricks")
    ctl("wait", 3)
    ctl("look-at", "block", 20, 201, 14, "up")
    shot_clean("preview_offhand_control")
    ctl("command", "clear @s minecraft:stone_bricks")
    offhand("minecraft:stone", 64)
    shot("preview_offhand")
    control, seen = white_pixels("preview_offhand_control"), white_pixels("preview_offhand")
    before = heard(STONE_PLACE)
    wand_click(20, 201, 14, "up")
    sounds = heard(STONE_PLACE) - before
    layer = count(18, 202, 12, 22, 202, 16)
    check(layer == {"stone": 25}, f"couche : {layer}")
    check(count(10, 202, 5, 30, 210, 25) == {"stone": 25}, f"posé ailleurs : {count(10, 202, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 39, f"pierres restantes : {item_count('minecraft:stone')} au lieu de 39")
    check(held().get("durability_left") == 225, f"durabilité : {held()}")
    check(sounds == 1, f"{sounds} sons de pose au lieu d'un : le client a aussi tenté la pose de la main gauche (Pass)")
    check(
        len(control) > 100 and seen == control,
        f"l'aperçu diffère de celui du contrôle : {len(seen)} pixels blancs contre {len(control)}, "
        f"{len(seen ^ control)} différents (lire preview_offhand et preview_offhand_control)",
    )
    no_panic()


# --- Casse au clic gauche (§8) ----------------------------------------------------------------
# La même arène : le joueur en (20.5, 201, 10.5), le sol de pierre de l'arène en y = 200 (41 × 41), et les blocs à
# casser posés dessus, en y = 201.

STONE_BREAK = "minecraft:block.stone.break"
ARENA_FLOOR = {"stone": 41 * 41}


def wand_attack(x: int, y: int, z: int, face: str) -> None:
    """Vise une face du bloc et fait un clic gauche, comme un joueur."""
    ctl("wait", 3)  # le client doit avoir reçu les blocs posés juste avant pour les viser
    ctl("look-at", "block", x, y, z, face)
    ctl("mouse", "left", "click")
    ctl("wait", 4)


def hold_attack(x: int, y: int, z: int, face: str, ticks: int) -> dict:
    """Vise une face du bloc et maintient le bouton gauche `ticks` ticks. Rend l'état du client juste avant de
    relâcher : son minage (`mining` : `{pos, progress, ticks}`, `None` sans minage) et le bloc visé (`looking_at`)."""
    ctl("wait", 3)
    ctl("look-at", "block", x, y, z, face)
    ctl("mouse", "left", "down")
    try:
        ctl("wait", ticks)
        state = ctl_json("state")
    finally:
        ctl("mouse", "left", "up")
    ctl("wait", 4)
    return state


def ground_items() -> list[dict]:
    """Les objets au sol près du joueur : `{item, count, pos}`."""
    found = ctl_json("entities", 16, "item")["entities"]
    return [{**entity["item"], "pos": entity["pos"]} for entity in found]


def experience() -> int:
    """L'XP du joueur, plus celle des orbes qui ne l'ont pas encore rejoint."""
    total = ctl_json("state")["player"]["xp"]["total"]
    orbs = ctl_json("entities", 16, "experience_orb")["entities"]
    return total + sum(orb.get("value", 0) for orb in orbs)


@scenario
def break_stone():
    """Baguette en pierre, sol de pierre 5×5 : un clic gauche sur le dessus casse d'un coup 9 cases, dont le bloc
    visé, rend 9 pierres dans l'inventaire, use la baguette de 9 et ne joue qu'un son de casse (§8.1, §8.3)."""
    reset_arena("survival")
    hold("wands_for_horizon:stone_wand")
    floor_5x5()
    before = heard(STONE_BREAK)
    wand_attack(20, 201, 14, "up")
    check(count(18, 201, 12, 22, 201, 16) == {"stone": 16}, f"sol après la casse : {count(18, 201, 12, 22, 201, 16)}")
    check(ctl_json("block", 20, 201, 14)["state"] == "minecraft:air", "le bloc visé n'est pas cassé")
    check(count(0, 200, 0, 40, 200, 40) == ARENA_FLOOR, "le sol de l'arène a été cassé")
    check(item_count("minecraft:stone") == 9, f"pierres reçues : {item_count('minecraft:stone')} au lieu de 9")
    check(held().get("durability_left") == 122, f"durabilité : {held()}")
    check(ground_items() == [], f"objets au sol : {ground_items()}")
    sounds = heard(STONE_BREAK) - before
    check(sounds == 1, f"{sounds} sons de casse au lieu d'un")
    no_panic()


@scenario
def break_glass_keeps_glass():
    """Un mur de verre 5×5, baguette en fer : les 25 cases cassées rendent 25 blocs de verre, pas rien (§8.3)."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    ctl("fill", 18, 201, 13, 22, 205, 13, "glass")
    wand_attack(20, 203, 13, "north")
    check(count(18, 201, 13, 22, 205, 13) == {}, f"mur après la casse : {count(18, 201, 13, 22, 205, 13)}")
    check(item_count("minecraft:glass") == 25, f"verre reçu : {item_count('minecraft:glass')} au lieu de 25")
    check(held().get("durability_left") == 225, f"durabilité : {held()}")
    check(ground_items() == [], f"objets au sol : {ground_items()}")
    no_panic()


@scenario
def break_tier_refused():
    """De l'obsidienne et une baguette en fer, qui ne la récolte pas (§8.2) : le clic gauche maintenu 1 s mine à la
    main, lentement, et aucune case n'est vide."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    ctl("fill", 18, 201, 12, 22, 201, 16, "obsidian")
    mining = hold_attack(20, 201, 14, "up", 20)["mining"]
    check(mining is not None and mining["progress"] > 0, f"pas de minage à la main : {mining}")
    check(count(18, 201, 12, 22, 201, 16) == {"obsidian": 25}, f"sol : {count(18, 201, 12, 22, 201, 16)}")
    check(item_count("minecraft:obsidian") == 0, "de l'obsidienne dans l'inventaire")
    check(held().get("durability_left") == 250, f"durabilité : {held()}")
    no_panic()


@scenario
def break_ore_loot():
    """3 minerais de diamant et une baguette en diamant : le butin d'une pioche en diamant sans enchantement, soit
    3 diamants (sans Fortune) dans l'inventaire et de l'XP, et aucun bloc de minerai (§8.3)."""
    reset_arena("survival")
    hold("wands_for_horizon:diamond_wand")
    ctl("fill", 19, 201, 14, 21, 201, 14, "diamond_ore")
    before = experience()
    wand_attack(20, 201, 14, "up")
    ctl("wait", 20)  # les orbes rejoignent le joueur
    check(count(10, 201, 5, 30, 210, 25) == {}, f"blocs restants : {count(10, 201, 5, 30, 210, 25)}")
    check(item_count("minecraft:diamond") == 3, f"diamants reçus : {item_count('minecraft:diamond')} au lieu de 3")
    check(item_count("minecraft:diamond_ore") == 0, "un bloc de minerai dans l'inventaire")
    check(experience() > before, "aucune XP")
    check(held().get("durability_left") == 1558, f"durabilité : {held()}")
    check(ground_items() == [], f"objets au sol : {ground_items()}")
    no_panic()


@scenario
def break_chest_refused():
    """Un coffre plein n'est jamais cassé par la baguette (§3, §8.1) : le clic gauche maintenu 1 s le mine à la main,
    sans le casser, et son contenu reste dedans."""
    reset_arena("survival")
    hold("wands_for_horizon:netherite_wand")
    ctl("setblock", 20, 201, 12, "chest")
    ctl("container", 20, 201, 12, "diamond", 5)
    mining = hold_attack(20, 201, 12, "up", 20)["mining"]
    check(mining is not None and mining["progress"] > 0, f"pas de minage à la main : {mining}")
    check(count(10, 201, 5, 30, 210, 25) == {"chest": 1}, f"blocs : {count(10, 201, 5, 30, 210, 25)}")
    inside = [slot for slot in ctl_json("container", 20, 201, 12)["slots"] if slot]
    check(inside == [{"count": 5, "item": "minecraft:diamond"}], f"contenu du coffre : {inside}")
    check(item_count("minecraft:chest") == 0 and item_count("minecraft:diamond") == 0, f"inventaire : {stacks()}")
    check(ground_items() == [], f"objets au sol : {ground_items()}")
    no_panic()


@scenario
def break_hold_no_repeat():
    """Deux murs de pierre 5×5 l'un derrière l'autre (z = 13 et 14) : le bouton gauche maintenu 2 s sur le premier
    n'en casse qu'une couche. Le viseur passe alors sur le second, que la baguette casserait, mais l'appui maintenu
    ne recommence pas et ne mine pas (§8.1) ; un nouveau clic, lui, le casse."""
    reset_arena("survival")
    hold("wands_for_horizon:stone_wand")
    ctl("fill", 18, 201, 13, 22, 205, 14, "stone")
    state = hold_attack(20, 203, 13, "north", 40)
    check(count(18, 201, 13, 22, 205, 13) == {"stone": 16}, f"premier mur : {count(18, 201, 13, 22, 205, 13)}")
    check(count(18, 201, 14, 22, 205, 14) == {"stone": 25}, f"second mur : {count(18, 201, 14, 22, 205, 14)}")
    aimed = (state["looking_at"].get("block") or {}).get("pos")
    check(aimed == [20, 203, 14], f"le viseur n'est pas sur le second mur : {aimed}")
    check(item_count("minecraft:stone") == 9, f"pierres reçues : {item_count('minecraft:stone')} au lieu de 9")
    check(held().get("durability_left") == 122, f"durabilité : {held()}")
    mining = state["mining"]
    check(mining is None or mining["progress"] == 0, f"barre de progression : {mining}")
    ctl("mouse", "left", "click")
    ctl("wait", 4)
    check(count(18, 201, 14, 22, 205, 14) == {"stone": 16}, f"second mur après un clic : {count(18, 201, 14, 22, 205, 14)}")
    no_panic()


@scenario
def break_full_inventory():
    """Inventaire plein, sauf 4 places dans une pile de pierre : 4 des 9 pierres complètent la pile, les 5 autres
    tombent aux pieds du joueur (§8.3)."""
    reset_arena("survival")
    hold("wands_for_horizon:stone_wand")
    give("minecraft:stone", 60)
    give("minecraft:dirt", 34 * 64)
    check(len(stacks()) == 36, f"l'inventaire n'est pas plein : {len(stacks())} piles")
    floor_5x5()
    wand_attack(20, 201, 14, "up")
    ctl("wait", 20)  # le surplus touche le sol
    check(count(18, 201, 12, 22, 201, 16) == {"stone": 16}, f"sol après la casse : {count(18, 201, 12, 22, 201, 16)}")
    check(item_count("minecraft:stone") == 64, f"pierres dans l'inventaire : {item_count('minecraft:stone')}")
    found = ground_items()
    check(sum(i["count"] for i in found if i["item"] == "minecraft:stone") == 5 and len(found) >= 1, f"au sol : {found}")
    feet = ctl_json("state")["player"]["position"]
    for item in found:
        far = ((item["pos"][0] - feet[0]) ** 2 + (item["pos"][2] - feet[2]) ** 2) ** 0.5
        check(far < 1.0 and abs(item["pos"][1] - feet[1]) < 1.0, f"pas aux pieds du joueur ({feet}) : {item}")
    no_panic()


@scenario
def break_creative():
    """En créatif, la baguette casse la même couche, sans rien donner ni s'user, avec un seul son de casse (§8.1)."""
    reset_arena("creative")
    hold("wands_for_horizon:stone_wand")
    floor_5x5()
    before = heard(STONE_BREAK)
    wand_attack(20, 201, 14, "up")
    sounds = heard(STONE_BREAK) - before
    check(sounds == 1, f"{sounds} sons de casse au lieu d'un")
    check(count(18, 201, 12, 22, 201, 16) == {"stone": 16}, f"sol après la casse : {count(18, 201, 12, 22, 201, 16)}")
    check(item_count("minecraft:stone") == 0, f"pierres reçues : {item_count('minecraft:stone')}")
    check(held().get("durability_left") == 131, f"durabilité : {held()}")
    check(ground_items() == [], f"objets au sol : {ground_items()}")
    no_panic()


# --- Annuler avec U (§9) ----------------------------------------------------------------------
# La même arène et les mêmes poses et casses que plus haut, suivies d'un appui sur U.


def undo() -> str:
    """Appuie sur U, comme un joueur, et rend le texte de la barre d'action qui suit. La barre est d'abord remise à
    « - », pour ne pas relire le message d'un appui précédent. La touche reste enfoncée 2 ticks : le client la lit à
    chaque tick."""
    ctl("command", 'title @s actionbar "-"')
    ctl("wait", 2)
    ctl("key", "u", "down")
    ctl("wait", 2)
    ctl("key", "u", "up")
    ctl("wait", 4)
    return ctl_json("messages", 1)["actionbar"]


def all_stone() -> int:
    """La pierre du joueur : celle de son inventaire et celle qui est au sol près de lui."""
    ground = sum(item["count"] for item in ground_items() if item["item"] == "minecraft:stone")
    return item_count("minecraft:stone") + ground


@scenario
def undo_place():
    """Une pose de 25 pierres, puis U : les 25 cases sont vides, les 25 pierres reviennent, l'usure reste (§9)."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 25}, f"couche posée : {count(18, 202, 12, 22, 202, 16)}")
    message = undo()
    check(message == "Undone: 25 blocks", f"barre d'action : {message!r}")
    check(count(10, 202, 5, 30, 210, 25) == {}, f"après U : {count(10, 202, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 64, f"pierres : {item_count('minecraft:stone')} au lieu de 64")
    check(held().get("durability_left") == 225, f"l'usure a été rendue : {held()}")
    check(ground_items() == [], f"objets au sol : {ground_items()}")
    no_panic()


@scenario
def undo_no_dupe():
    """#29 : une pose de 25, une des pierres cassée à la main (pioche en fer : elle rend une pierre taillée), puis U,
    pioche en main. Les 24 restantes sont retirées et rendues, pas la 25e : la pierre du joueur (inventaire et sol)
    fait 63, les 64 du départ moins celle que la main a cassée, rien de plus."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    ctl("command", "item replace entity @s hotbar.1 with minecraft:iron_pickaxe")
    give("minecraft:stone", 64)
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 25}, f"couche posée : {count(18, 202, 12, 22, 202, 16)}")
    ctl("select", 2)
    ctl("break", 20, 202, 12)
    ctl("wait", 10)  # le butin rejoint le joueur
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 24}, f"après la casse à la main : {count(18, 202, 12, 22, 202, 16)}")
    message = undo()
    check(message == "Undone: 24 of 25 blocks", f"barre d'action : {message!r}")
    check(count(10, 202, 5, 30, 210, 25) == {}, f"après U : {count(10, 202, 5, 30, 210, 25)}")
    check(all_stone() == 63, f"pierre du joueur : {all_stone()} au lieu de 63")
    no_panic()


@scenario
def undo_break():
    """Une casse de 9 pierres, puis U : les 9 cases reprennent leur pierre, l'inventaire en perd 9, l'usure reste
    (§9)."""
    reset_arena("survival")
    hold("wands_for_horizon:stone_wand")
    give("minecraft:stone", 10)
    floor_5x5()
    wand_attack(20, 201, 14, "up")
    check(count(18, 201, 12, 22, 201, 16) == {"stone": 16}, f"sol après la casse : {count(18, 201, 12, 22, 201, 16)}")
    check(item_count("minecraft:stone") == 19, f"pierres après la casse : {item_count('minecraft:stone')}")
    message = undo()
    check(message == "Undone: 9 blocks", f"barre d'action : {message!r}")
    check(count(10, 201, 5, 30, 210, 25) == {"stone": 25}, f"après U : {count(10, 201, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 10, f"pierres : {item_count('minecraft:stone')} au lieu de 10")
    check(held().get("durability_left") == 122, f"l'usure a été rendue : {held()}")
    no_panic()


@scenario
def undo_break_short():
    """Une casse de 9 pierres, dont 5 quittent ensuite l'inventaire : U ne remet que les 4 qu'il paie, et aucune case
    sans son objet (§9)."""
    reset_arena("survival")
    hold("wands_for_horizon:stone_wand")
    floor_5x5()
    wand_attack(20, 201, 14, "up")
    check(item_count("minecraft:stone") == 9, f"pierres après la casse : {item_count('minecraft:stone')}")
    ctl("command", "clear @s minecraft:stone 5")
    ctl("wait", 2)
    message = undo()
    check(message == "Undone: 4 of 9 blocks", f"barre d'action : {message!r}")
    check(count(18, 201, 12, 22, 201, 16) == {"stone": 20}, f"après U : {count(18, 201, 12, 22, 201, 16)}")
    check(item_count("minecraft:stone") == 0, f"pierres : {item_count('minecraft:stone')} au lieu de 0")
    check(ground_items() == [], f"objets au sol : {ground_items()}")
    no_panic()


@scenario
def undo_ore_not_restored():
    """Les minerais ne sont jamais remis (§3, §9). Une couche ne contient qu'un type de bloc : 2 pierres et 1 minerai
    de diamant se cassent en deux coups, baguette en diamant. Le premier U, sur le minerai, ne remet rien et ne
    reprend pas le diamant (« Undone: 0 of 1 blocks ») ; le second remet les 2 pierres."""
    reset_arena("survival")
    hold("wands_for_horizon:diamond_wand")
    ctl("fill", 18, 201, 14, 19, 201, 14, "stone")
    ctl("setblock", 21, 201, 14, "diamond_ore")
    wand_attack(19, 201, 14, "up")
    wand_attack(21, 201, 14, "up")
    ctl("wait", 20)  # les orbes rejoignent le joueur
    check(count(10, 201, 5, 30, 210, 25) == {}, f"blocs après les casses : {count(10, 201, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 2, f"pierres : {item_count('minecraft:stone')}")
    check(item_count("minecraft:diamond") == 1, f"diamants : {item_count('minecraft:diamond')}")
    message = undo()
    check(message == "Undone: 0 of 1 blocks", f"barre d'action après le premier U : {message!r}")
    check(count(10, 201, 5, 30, 210, 25) == {}, f"remis après le premier U : {count(10, 201, 5, 30, 210, 25)}")
    check(item_count("minecraft:diamond") == 1, f"diamant repris : {item_count('minecraft:diamond')}")
    message = undo()
    check(message == "Undone: 2 blocks", f"barre d'action après le second U : {message!r}")
    check(count(10, 201, 5, 30, 210, 25) == {"stone": 2}, f"remis après le second U : {count(10, 201, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 0, f"pierres : {item_count('minecraft:stone')} au lieu de 0")
    check(item_count("minecraft:diamond") == 1, f"diamants : {item_count('minecraft:diamond')}")
    no_panic()


@scenario
def undo_water():
    """#49 : devant un mur de pierre 5×2, une source d'eau tenue par du verre. La pose de pierre la remplit avec 8
    autres cases, puis U : la source revient dans sa case, les autres cases sont vides."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    ctl("fill", 18, 201, 13, 22, 202, 13, "stone")
    for x, y, z in ((17, 201, 12), (18, 201, 11), (19, 201, 12)):
        ctl("setblock", x, y, z, "glass")
    ctl("setblock", 18, 201, 12, "water")
    wand_click(20, 202, 13, "north")
    front = count(18, 201, 12, 22, 202, 12)
    check(front == {"stone": 9, "glass": 1}, f"devant le mur : {front}")
    message = undo()
    check(message == "Undone: 9 blocks", f"barre d'action : {message!r}")
    water = ctl_json("block", 18, 201, 12)["state"]
    check(water.startswith("minecraft:water") and "level=0" in water, f"la source n'est pas revenue : {water}")
    front = count(18, 201, 12, 22, 202, 12)
    check(front.get("stone", 0) == 0, f"devant le mur après U : {front}")
    check(item_count("minecraft:stone") == 64, f"pierres : {item_count('minecraft:stone')} au lieu de 64")
    no_panic()


@scenario
def undo_ten():
    """11 poses d'un bloc, baguette en pierre, sur la face ouest d'une ligne qui grandit vers l'ouest (le joueur suit
    pour viser la nouvelle face), puis 11 appuis sur U : les 10 dernières poses sont annulées, une par appui, et le
    11e dit « Nothing to undo ». La première pose reste (§9)."""
    reset_arena("survival")
    hold("wands_for_horizon:stone_wand")
    give("minecraft:stone", 64)
    ctl("setblock", 31, 202, 13, "stone")
    for x in range(31, 20, -1):
        ctl("tp", x - 1.5, 201, 10.5)
        wand_click(x, 202, 13, "west")
    line = count(15, 202, 13, 35, 202, 13)
    check(line == {"stone": 12}, f"ligne posée : {line}")
    check(item_count("minecraft:stone") == 53, f"pierres après les poses : {item_count('minecraft:stone')}")
    for i in range(10):
        message = undo()
        check(message == "Undone: 1 blocks", f"barre d'action au U n° {i + 1} : {message!r}")
    message = undo()
    check(message == "Nothing to undo", f"barre d'action au 11e U : {message!r}")
    line = count(15, 202, 13, 35, 202, 13)
    check(line == {"stone": 2}, f"ligne après les U : {line}")
    check(ctl_json("block", 30, 202, 13)["state"] == "minecraft:stone", "la première pose a été annulée")
    check(item_count("minecraft:stone") == 63, f"pierres : {item_count('minecraft:stone')} au lieu de 63")
    no_panic()


@scenario
def undo_relog_and_dimension():
    """Point de vigilance 5. Une pose, puis le monde quitté et rouvert : U dit « Nothing to undo », sans rien rendre ni
    retirer. Une autre pose, puis le Nether : U dit « Nothing to undo » ; de retour dans l'Overworld, U l'annule."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 25}, f"couche posée : {count(18, 202, 12, 22, 202, 16)}")
    ctl("disconnect")
    ctl("open", "arene")
    ctl("wait-ready")
    ctl("wait", 20)
    message = undo()
    check(message == "Nothing to undo", f"après la reconnexion : {message!r}")
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 25}, f"après la reconnexion : {count(18, 202, 12, 22, 202, 16)}")
    check(item_count("minecraft:stone") == 39, f"pierres après la reconnexion : {item_count('minecraft:stone')}")

    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 25}, f"seconde pose : {count(18, 202, 12, 22, 202, 16)}")
    # En créatif le temps d'arriver : la case d'arrivée peut être dans la roche. Puis une poche d'air et un sol, et le
    # joueur remis dessus, s'il est tombé entre-temps.
    ctl("command", "gamemode creative")
    ctl("command", "execute in minecraft:the_nether run tp @s 0.5 120 0.5")
    ctl("wait-ready")
    ctl("command", "fill -2 120 -2 2 123 2 minecraft:air")
    ctl("command", "fill -2 119 -2 2 119 2 minecraft:obsidian")
    ctl("command", "tp @s 0.5 120 0.5")
    ctl("command", "gamemode survival")
    ctl("wait", 5)
    dimension = ctl_json("state")["dimension"]
    check(dimension == "minecraft:the_nether", f"le joueur n'est pas dans le Nether : {dimension}")
    message = undo()
    check(message == "Nothing to undo", f"dans le Nether : {message!r}")
    check(item_count("minecraft:stone") == 39, f"pierres dans le Nether : {item_count('minecraft:stone')}")
    ctl("command", "execute in minecraft:overworld run tp @s 20.5 201 10.5")
    ctl("wait-ready")
    ctl("wait", 5)
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 25}, f"retour du Nether : {count(18, 202, 12, 22, 202, 16)}")
    message = undo()
    check(message == "Undone: 25 blocks", f"de retour dans l'Overworld : {message!r}")
    check(item_count("minecraft:stone") == 64, f"pierres de retour : {item_count('minecraft:stone')}")
    no_panic()


@scenario
def undo_stairs_shape():
    """Des escaliers posés devant un mur, puis, à la main, un escalier derrière celui du bout, qui le change en coin
    intérieur : U retire quand même les 25, car la forme ne compte pas (§9). L'escalier posé à la main reste."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    offhand("minecraft:oak_stairs", 64)
    ctl("fill", 18, 201, 13, 22, 205, 13, "stone")
    wand_click(20, 203, 13, "north")
    check(count(18, 201, 12, 22, 205, 12) == {"oak_stairs": 25}, f"devant le mur : {count(18, 201, 12, 22, 205, 12)}")
    before = ctl_json("block", 18, 201, 12)["state"]
    ctl("command", "setblock 18 201 11 minecraft:oak_stairs[facing=west]")
    ctl("wait", 3)
    after = ctl_json("block", 18, 201, 12)["state"]
    check("shape=straight" in before and "shape=inner" in after, f"la forme n'a pas changé : {before} → {after}")
    message = undo()
    check(message == "Undone: 25 blocks", f"barre d'action : {message!r}")
    check(count(18, 201, 12, 22, 205, 12) == {}, f"après U : {count(18, 201, 12, 22, 205, 12)}")
    check(ctl_json("block", 18, 201, 11)["state"].startswith("minecraft:oak_stairs"), "l'escalier posé à la main est parti")
    check(item_count("minecraft:oak_stairs") == 64, f"escaliers : {item_count('minecraft:oak_stairs')} au lieu de 64")
    no_panic()


@scenario
def undo_creative():
    """#31 : en créatif, U retire une pose sans rien rendre, et remet une casse sans rien reprendre (§9)."""
    reset_arena("creative")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 64)
    floor_5x5()
    wand_click(20, 201, 14, "up")
    check(count(18, 202, 12, 22, 202, 16) == {"stone": 25}, f"couche posée : {count(18, 202, 12, 22, 202, 16)}")
    message = undo()
    check(message == "Undone: 25 blocks", f"barre d'action après la pose : {message!r}")
    check(count(10, 202, 5, 30, 210, 25) == {}, f"après U : {count(10, 202, 5, 30, 210, 25)}")
    check(item_count("minecraft:stone") == 64, f"pierres après la pose : {item_count('minecraft:stone')} au lieu de 64")
    wand_attack(20, 201, 14, "up")
    check(count(18, 201, 12, 22, 201, 16) == {}, f"sol après la casse : {count(18, 201, 12, 22, 201, 16)}")
    message = undo()
    check(message == "Undone: 25 blocks", f"barre d'action après la casse : {message!r}")
    check(count(18, 201, 12, 22, 201, 16) == {"stone": 25}, f"sol après U : {count(18, 201, 12, 22, 201, 16)}")
    check(item_count("minecraft:stone") == 64, f"pierres après la casse : {item_count('minecraft:stone')} au lieu de 64")
    no_panic()


# --- Modes, aperçu et texte (§5, §10) ---------------------------------------------------------
# Le mode ne se lit pas directement. Le texte sous le viseur se voit seulement à l'écran (captures de preview_screens),
# et le `diag!` qui l'écrit ne sort pas d'un mod wasm : sa sortie d'erreur ne va nulle part. Le mode se reconnaît donc
# à ce que le serveur pose : un clic droit sur le dessus d'un sol et un sur la face est d'un mur, en créatif, font une
# empreinte propre à chacun des sept modes (§6.3). Le mode vit dans le client jusqu'à la fermeture du jeu : chaque
# scénario qui le change le remet à Sans verrou, le mode des scénarios de pose et de casse.

MODES = ["Nord-Sud", "Nord-Sud + vertical", "Est-Ouest", "Est-Ouest + vertical", "Horizontal", "Vertical", "Sans verrou"]
# Par mode : les blocs posés sur le sol, dont la ligne nord-sud de la case visée, et contre le mur, dont la rangée
# nord-sud de la case visée.
PRINTS = {
    "Nord-Sud": (5, 5, 5, 5),
    "Nord-Sud + vertical": (5, 5, 25, 5),
    "Est-Ouest": (5, 1, 0, 0),
    "Est-Ouest + vertical": (5, 1, 5, 1),
    "Horizontal": (0, 0, 5, 5),
    "Vertical": (0, 0, 5, 1),
    "Sans verrou": (25, 5, 25, 5),
}
WHEEL_KEY = "key.keyboard.grave.accent"
SHOTS = E2E_HOME / "shots"


def clear_print_area() -> None:
    """Vide le sol 5×5 et le mur de l'empreinte, et ce qui a été posé devant."""
    ctl("fill", 18, 201, 12, 22, 202, 16, "air")
    ctl("fill", 16, 201, 8, 17, 205, 12, "air")


def server_mode() -> str:
    """Le mode que le serveur applique, d'après ce qu'il pose (voir plus haut), en créatif et baguette en main. Un sol
    5×5 (x 18 à 22, z 12 à 16, en y = 201) visé par le dessus, un mur 5×5 (x = 16, y 201 à 205, z 8 à 12) visé par sa
    face est ; tout est retiré après."""
    clear_print_area()
    floor_5x5()
    ctl("fill", 16, 201, 8, 16, 205, 12, "stone")
    wand_click(20, 201, 14, "up")
    wand_click(16, 203, 10, "east")
    found = (
        count(18, 202, 12, 22, 202, 16).get("stone", 0),
        count(20, 202, 12, 20, 202, 16).get("stone", 0),
        count(17, 201, 8, 17, 205, 12).get("stone", 0),
        count(17, 203, 8, 17, 203, 12).get("stone", 0),
    )
    clear_print_area()
    for name, expected in PRINTS.items():
        if found == expected:
            return name
    raise AssertionError(f"aucun mode ne pose ça : {found}")


def press_mode() -> None:
    """Appuie sur M, comme un joueur. La touche reste enfoncée 2 ticks : le client la lit à chaque tick."""
    ctl("key", "m", "down")
    ctl("wait", 2)
    ctl("key", "m", "up")
    ctl("wait", 2)


def set_mode(name: str) -> None:
    """Appuie sur M jusqu'au mode `name`, en créatif et baguette en main."""
    for _ in range((MODES.index(name) - MODES.index(server_mode())) % len(MODES)):
        press_mode()


def restore_mode() -> None:
    """Remet Sans verrou, le mode des autres scénarios."""
    ctl("release")
    ctl("command", "gamemode creative")
    hold("wands_for_horizon:iron_wand")
    set_mode("Sans verrou")


@scenario
def mode_key():
    """M passe au mode suivant (§5) : le jeu démarre en Sans verrou, et sept appuis font passer le serveur par les
    sept modes, dans l'ordre de §6.3, jusqu'à Sans verrou."""
    reset_arena("creative")
    hold("wands_for_horizon:iron_wand")
    start = server_mode()
    seen = []
    try:
        for _ in MODES:
            press_mode()
            seen.append(server_mode())
    finally:
        restore_mode()
    check(start == "Sans verrou", f"mode de départ : {start}")
    check(seen == MODES, f"modes vus : {seen}")
    no_panic()


def wheel_notch(steps: int) -> int:
    """`²` enfoncée, un tour de molette de `steps` crans (positif vers le haut). Rend la case choisie de la barre."""
    ctl("key", WHEEL_KEY, "down")
    try:
        ctl("wait", 2)
        ctl("scroll-at", 320, 180, steps)
        ctl("wait", 3)
        return ctl_json("state")["selected"]
    finally:
        ctl("key", WHEEL_KEY, "up")
        ctl("wait", 2)


@scenario
def mode_wheel():
    """`²` maintenue, baguette en main, la molette change de mode (§5) : un cran vers le bas donne le mode suivant, un
    cran vers le haut le précédent, et la barre d'objets ne défile pas. Une pierre en main, elle défile (sauf avec Mine for Horizon,
    pour qui `²` et la molette restent la forme)."""
    reset_arena("creative")
    hold("wands_for_horizon:iron_wand")
    try:
        start = server_mode()
        selected_down = wheel_notch(-1)
        down = server_mode()
        selected_up = wheel_notch(1)
        up = server_mode()
        hold("minecraft:stone")
        selected_stone = wheel_notch(-1)
        if with_mine():
            wheel_notch(1)  # `²` et la molette sont à Mine for Horizon avec une pierre : un cran de retour lui rend sa forme
        hold("wands_for_horizon:iron_wand")
        after_stone = server_mode()
    finally:
        restore_mode()
    check(start == "Sans verrou", f"mode de départ : {start}")
    check(down == "Nord-Sud", f"un cran vers le bas : {down} au lieu de Nord-Sud")
    check(up == "Sans verrou", f"un cran vers le haut : {up} au lieu de Sans verrou")
    check(selected_down == 1 and selected_up == 1, f"la barre d'objets a défilé : cases {selected_down}, {selected_up}")
    # Une pierre en main, la molette est au jeu (la barre défile), ou à Mine for Horizon s'il est chargé (elle ne défile pas).
    expected = 1 if with_mine() else 2
    check(selected_stone == expected, f"une pierre en main : case {selected_stone} au lieu de {expected}")
    check(after_stone == "Sans verrou", f"une pierre en main, le mode a changé : {after_stone}")
    no_panic()


@scenario
def mode_applies_to_server():
    """Point de vigilance 2 : M pressée juste avant le clic. Le mode passe de Nord-Sud + vertical à Est-Ouest et le clic
    droit part au tick suivant, en survie : seule une ligne est-ouest est posée, le serveur applique le mode
    affiché."""
    reset_arena("creative")
    hold("wands_for_horizon:iron_wand")
    try:
        set_mode("Nord-Sud + vertical")
        ctl("command", "gamemode survival")
        give("minecraft:stone", 64)
        floor_5x5()
        ctl("wait", 3)
        ctl("look-at", "block", 20, 201, 14, "up")
        ctl("key", "m", "down")
        ctl("wait", 1)
        ctl("mouse", "right", "click")
        ctl("key", "m", "up")
        ctl("wait", 4)
        placed = count(10, 202, 5, 30, 210, 25)
        row = count(18, 202, 14, 22, 202, 14)
        stone = item_count("minecraft:stone")
    finally:
        restore_mode()
    check(placed == {"stone": 5} and row == {"stone": 5}, f"posé : {placed}, dont la ligne z = 14 : {row}")
    check(stone == 59, f"pierres restantes : {stone}")
    no_panic()


@scenario
def mode_after_relog():
    """Le mode reste celui du client jusqu'à la fermeture du jeu (§5). Le serveur l'oublie à la déconnexion et le
    reçoit à la connexion : en Est-Ouest, le monde quitté et rouvert, il pose toujours en Est-Ouest."""
    reset_arena("creative")
    hold("wands_for_horizon:iron_wand")
    try:
        set_mode("Est-Ouest")
        ctl("disconnect")
        ctl("open", "arene")
        ctl("wait-ready")
        ctl("wait", 20)
        reset_arena("creative")
        hold("wands_for_horizon:iron_wand")
        after = server_mode()
    finally:
        restore_mode()
    check(after == "Est-Ouest", f"mode du serveur après la reconnexion : {after}")
    no_panic()


@scenario
def mode_break_agrees():
    """Le client juge la casse avec le mode affiché, comme le serveur (§8.1) : en Horizontal, la baguette ne fait rien
    sur un sol, et le bouton gauche maintenu y mine à la main au lieu d'être annulé."""
    reset_arena("creative")
    hold("wands_for_horizon:iron_wand")
    try:
        set_mode("Horizontal")
        ctl("command", "gamemode survival")
        floor_5x5()
        state = hold_attack(20, 201, 14, "up", 10)
        floor = count(18, 201, 12, 22, 201, 16)
    finally:
        restore_mode()
    mining = state["mining"]
    check(mining is not None and mining["progress"] > 0, f"pas de minage à la main : {mining}")
    check(floor == {"stone": 25}, f"sol : {floor}")
    no_panic()


def shot(name: str) -> None:
    """Une capture de l'écran dans E2E_HOME/shots/, que Claude lit : le texte sous le viseur et les contours."""
    SHOTS.mkdir(exist_ok=True)
    ctl("wait", 4)
    ctl("screenshot", SHOTS / f"{name}.png")


def white_pixels(name: str) -> set:
    """Les pixels blanc pur de la capture `name`, au milieu de l'écran (la moitié du milieu en largeur, de 45 % aux trois
    quarts de la hauteur) : le texte sous le viseur et les contours blancs. Derrière, seulement l'arène, qui ne bouge pas,
    et dont les blocs n'ont pas de blanc pur. Le ciel et l'horizon, où le terrain lointain se charge encore (le bord
    adouci d'un contour qui le croise change d'une image à l'autre), les notifications, les barres de vie et d'objets et
    les deux mains sont hors de la zone."""
    from PIL import Image  # seulement pour les scénarios qui comparent deux captures

    with Image.open(SHOTS / f"{name}.png") as image:
        rgb = image.convert("RGB")
    width, height = rgb.size
    pixels = rgb.load()
    return {
        (x, y)
        for x in range(width // 4, 3 * width // 4)
        for y in range(height * 9 // 20, 3 * height // 4)
        if pixels[x, y] == (255, 255, 255)
    }


@scenario
def preview_screens():
    """Les textes et les contours de §10, en captures (le texte ne se lit pas autrement) :
    - preview_counts : sol 5×5, 10 pierres, baguette en fer → « No lock · place 10 · break 25 », 10 cases blanches
      au-dessus du sol, le sol en rouge ;
    - preview_missing : sans pierre → « No lock · place 0 (no stone) » ;
    - preview_sky : le ciel visé → « No lock » ;
    - preview_face : Horizontal sur le sol → « Horizontal · nothing on this face » ;
    - preview_mode_m : un appui sur M de plus → « Vertical · … » ;
    - preview_wall : Est-Ouest + vertical sur un mur face nord → « East-West + vertical · place 25 · break 25 » ;
    - preview_worn : à 1 de durabilité → « Wand worn out »."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 10)
    floor_5x5()
    # Debout sur un bloc derrière le sol, pour le voir d'en haut, à portée.
    ctl("setblock", 20, 202, 11, "stone")
    ctl("tp", 20.5, 203, 11.5)
    ctl("wait", 3)
    ctl("look-at", "block", 20, 201, 14, "up")
    shot("preview_counts")
    ctl("setblock", 20, 202, 11, "air")
    ctl("tp", 20.5, 201, 10.5)
    ctl("wait", 3)
    ctl("look-at", "block", 20, 201, 14, "up")
    ctl("command", "clear @s minecraft:stone")
    shot("preview_missing")
    ctl("look", 0, -90)
    shot("preview_sky")
    try:
        ctl("command", "gamemode creative")
        set_mode("Horizontal")
        ctl("command", "gamemode survival")
        give("minecraft:stone", 64)
        floor_5x5()
        ctl("wait", 3)
        ctl("look-at", "block", 20, 201, 14, "up")
        shot("preview_face")
        press_mode()
        shot("preview_mode_m")
        ctl("command", "gamemode creative")
        set_mode("Est-Ouest + vertical")
        ctl("command", "gamemode survival")
        ctl("fill", 18, 201, 12, 22, 201, 16, "air")
        ctl("fill", 18, 201, 13, 22, 205, 13, "stone")
        ctl("wait", 3)
        ctl("look-at", "block", 20, 203, 13, "north")
        shot("preview_wall")
    finally:
        restore_mode()
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand[damage=249]")
    floor_5x5()
    ctl("wait", 3)
    ctl("look-at", "block", 20, 201, 14, "up")
    shot("preview_worn")
    no_panic()


# --- Barrières, vitres et murets (§7.0, §7.2) -------------------------------------------------
# Ces blocs ne sont posés que si leurs connexions sont exactement celles d'une pose à la main. Chaque cas bâtit deux
# scènes identiques, `hand` et `wand`, puis pose la même couche de devant à la main d'un côté (`horizon-ctl place`, un
# clic droit complet de vanilla, dans l'ordre où la baguette pose) et à la baguette de l'autre. Les deux scènes doivent
# avoir les mêmes états, case par case : la couche posée, ce qu'elle touche (ses bouts, son support) et ce qui est
# au-dessus.

FENCE_X = {"hand": 8, "wand": 26}  # x de la case ouest du support, par scène
FENCE_Z = 20  # z du support ; la couche posée est en z - 1, de y = 201 à 200 + hauteur
ROW = 5
# Les familles : le bloc, et ce qu'on met au-dessus de la couche (un muret a besoin de ces cas : sa hauteur et son poteau
# dépendent du bloc du dessus), par numéro de case, sur la rangée du haut.
FAMILIES = {
    "oak_fence": {},
    "glass_pane": {},
    "stone_brick_wall": {0: "stone", 1: "oak_slab[type=top]", 2: "oak_fence", 4: "mossy_stone_brick_wall"},
}
# Les bouts de la couche (case ouest, case est) et ce qu'on y ajoute : de quoi se joindre ou non, et de l'eau.
CONTEXTS = {
    "pierre et portillon": ("stone", "oak_fence_gate[facing=north]", []),
    "escaliers": ("stone_stairs[facing=east,half=bottom]", "stone_stairs[facing=north,half=bottom]", []),
    "feuilles et citrouille": ("oak_leaves[persistent=true]", "carved_pumpkin[facing=north]", []),
    "vitre et muret": ("glass_pane", "cobblestone_wall", []),
    "barrière du Nether et dalle double": ("nether_brick_fence", "oak_slab[type=double]", []),
    "eau": ("stone", "air", [(1, 0, "water")]),
}
FENCE_HOTBAR = ["wands_for_horizon:iron_wand", "oak_fence", "glass_pane", "stone_brick_wall"]
FENCE_KINDS = ["nether_brick_fence", "iron_bars", "copper_bars", "red_stained_glass_pane", "mud_brick_wall"]


def hand_place(x: int, y: int, z: int, item: str) -> None:
    """Pose `item` en (x, y, z) comme un joueur, par `horizon-ctl place` : le clic droit complet de vanilla."""
    ctl("place", x, y, z, "--item", item)


def layer_order(width: int, height: int, start: tuple[int, int]) -> list[tuple[int, int]]:
    """L'ordre de la baguette sur un plan `width` × `height` visé en `start` : un parcours en largeur, +X, −X, +Y, −Y
    (§6.2, `NEIGHBOURS`)."""
    order, queue = [start], [start]
    while queue:
        x, y = queue.pop(0)
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            cell = (x + dx, y + dy)
            if 0 <= cell[0] < width and 0 <= cell[1] < height and cell not in order:
                order.append(cell)
                queue.append(cell)
    return order


def fence_scene(side: str, block: str, width: int, height: int, support: str, west: str, east: str, extra: list, above: dict) -> None:
    """Bâtit la scène `side` : le contexte autour de la couche, puis le support. `support` est `block` (posé à la main, de
    gauche à droite : ses connexions sont celles d'une pose) ou un bloc plein."""
    x0 = FENCE_X[side]
    ctl("fill", x0 - 2, 201, FENCE_Z - 3, x0 + width + 1, 206, FENCE_Z + 1, "air")
    for y in range(201, 201 + height):
        ctl("setblock", x0 - 1, y, FENCE_Z - 1, west)
        ctl("setblock", x0 + width, y, FENCE_Z - 1, east)
    for dx, dy, extra_block in extra:
        ctl("setblock", x0 + dx, 201 + dy, FENCE_Z - 1, extra_block)
    for i, over in above.items():
        ctl("setblock", x0 + i, 201 + height, FENCE_Z - 1, over)
    ctl("tp", x0 + width / 2, 201, FENCE_Z - 3 + 0.5)
    ctl("wait", 3)
    if support == "row":
        for i in range(width):
            hand_place(x0 + i, 201, FENCE_Z, block)
    else:
        ctl("fill", x0, 201, FENCE_Z, x0 + width - 1, 200 + height, FENCE_Z, support)


def fence_states(x0: int, width: int, height: int) -> dict:
    """Les états de la scène en x0 : la couche de devant et son support, leurs bouts, et la rangée du dessus."""
    cells = {}
    for dx in range(-1, width + 1):
        for y in range(201, 202 + height):
            for dz in (-1, 0):
                cells[(dx, y, dz)] = ctl_json("block", x0 + dx, y, FENCE_Z + dz)["state"]
    return cells


def fence_layer_case(
    block: str, width: int, height: int, support: str, west: str, east: str, extra: list, above: dict
) -> None:
    """La couche de devant d'un support, `width` de large et `height` de haut, posée à la main dans l'ordre de la baguette,
    puis à la baguette : mêmes états partout. Avec `support = "row"` (une rangée de `block`, `height` vaut 1), la baguette
    copie le support ; avec un bloc plein, elle pose `block`, tenu en main gauche."""
    item = block.removeprefix("minecraft:")
    for side in FENCE_X:
        fence_scene(side, block, width, height, support, west, east, extra, above)
    middle = (width // 2, height // 2)
    order = layer_order(width, height, middle)
    x0 = FENCE_X["hand"]
    ctl("tp", x0 + width / 2, 201, FENCE_Z - 3 + 0.5)
    ctl("wait", 3)
    for dx, dy in order:
        hand_place(x0 + dx, 201 + dy, FENCE_Z - 1, item)
    x0 = FENCE_X["wand"]
    ctl("tp", x0 + width / 2, 201, FENCE_Z - 3 + 0.5)
    ctl("select", 1)
    if support != "row":
        offhand(f"minecraft:{item}", 1)
    wand_click(x0 + middle[0], 201 + middle[1], FENCE_Z, "north")
    hand, wand = fence_states(FENCE_X["hand"], width, height), fence_states(FENCE_X["wand"], width, height)
    layer = {(dx, 201 + dy, -1): hand[(dx, 201 + dy, -1)] for dx, dy in order}
    check(all(item in state for state in layer.values()), f"la couche à la main n'est pas posée : {layer}")
    different = {cell: (hand[cell], wand[cell]) for cell in hand if hand[cell] != wand[cell]}
    label = f"{block} sur {'sa rangée' if support == 'row' else support} entre {west} et {east}"
    check(
        not different,
        f"{label} : la baguette ne pose pas comme la main :\n"
        + "\n".join(f"  {cell}\n    main     {a}\n    baguette {b}" for cell, (a, b) in different.items()),
    )
    if support != "row":
        ctl("command", "item replace entity @s weapon.offhand with minecraft:air")


@scenario
def place_fence_row():
    """Une rangée de barrières en chêne, de vitres et de murets en pierre posée à la baguette a exactement les états d'une
    rangée posée à la main, case par case (`block`) : entre une pierre et un portillon, contre des escaliers, dans l'eau,
    et pour les murets sous des blocs qui changent leur hauteur et leur poteau. Les connexions des voisins se mettent à
    jour comme à la main."""
    reset_arena("creative")
    for slot, item in enumerate(FENCE_HOTBAR):
        ctl("command", f"item replace entity @s hotbar.{slot} with {item}")
    ctl("wait", 2)
    for block, above in FAMILIES.items():
        for west, east, extra in CONTEXTS.values():
            fence_layer_case(block, ROW, 1, "row", west, east, extra, above)
    no_panic()


@scenario
def place_fence_kinds():
    """Les autres blocs de ces familles se posent comme à la main aussi : la barrière du Nether (qui ne se joint pas aux
    barrières en bois), les barreaux de fer et de cuivre, une vitre teintée, un muret de brique de boue."""
    reset_arena("creative")
    for slot, item in enumerate(["wands_for_horizon:iron_wand", *FENCE_KINDS]):
        ctl("command", f"item replace entity @s hotbar.{slot} with {item}")
    ctl("wait", 2)
    for block in FENCE_KINDS:
        for context in ("pierre et portillon", "vitre et muret", "barrière du Nether et dalle double"):
            west, east, extra = CONTEXTS[context]
            fence_layer_case(block, ROW, 1, "row", west, east, extra, {})
    no_panic()


# Des voisins que le jeu juge à sa façon (`isFaceSturdy` et `isExceptionForConnection`) : pleins ou non, minces, à contenu,
# exclus. Lus par `LevelRef::block_face_sturdy`, ils doivent donner les mêmes connexions qu'à la main.
FENCE_NEIGHBOURS = [
    "chest[facing=north]",
    "hopper",
    "cauldron",
    "farmland",
    "soul_sand",
    "snow[layers=8]",
    "snow[layers=1]",
    "oak_trapdoor[half=bottom,open=true,facing=north]",
    "oak_trapdoor[half=top,open=false,facing=north]",
    "oak_door[half=lower,facing=north]",
    "oak_slab[type=bottom]",
    "oak_slab[type=double]",
    "white_shulker_box",
    "carved_pumpkin[facing=north]",
    "melon",
    "barrier",
    "glass",
    "piston[facing=north]",
    "bell[attachment=floor,facing=north]",
    "lectern[facing=north]",
]


@scenario
def place_fence_neighbours():
    """Une barrière en chêne et un muret posés entre un support de pierre et l'un de ces voisins : mêmes états qu'à la
    main pour chacun (coffre, trémie, chaudron, terre labourée, sable des âmes, neige, trappe, porte, dalles, shulker,
    citrouille, pastèque, barrière invisible, verre, piston, cloche, pupitre).

    Sans ticks aléatoires, remis ensuite comme avant : une terre labourée sèche redeviendrait de la terre sur l'un d'eux,
    parfois dans une seule des deux scènes, entre la pose et la lecture."""
    reset_arena("creative")
    speed = set_random_tick_speed(0)
    try:
        for slot, item in enumerate(FENCE_HOTBAR):
            ctl("command", f"item replace entity @s hotbar.{slot} with {item}")
        ctl("wait", 2)
        for block in ("oak_fence", "stone_brick_wall"):
            for neighbour in FENCE_NEIGHBOURS:
                fence_layer_case(block, 1, 1, "stone", neighbour, "air", [], {})
    finally:
        set_random_tick_speed(speed)
    no_panic()


@scenario
def place_fence_layer():
    """Une couche de 5 × 3 devant un mur de pierre, posée à la baguette avec le bloc de la main gauche : barrières, vitres
    et murets ont les mêmes états que posés à la main un à un dans l'ordre de la baguette, case par case. Les murets se
    superposent : chaque case voit celles posées avant elle, au-dessus et à côté."""
    reset_arena("creative")
    for slot, item in enumerate(FENCE_HOTBAR):
        ctl("command", f"item replace entity @s hotbar.{slot} with {item}")
    ctl("wait", 2)
    for block, above in FAMILIES.items():
        west, east, extra = CONTEXTS["pierre et portillon"]
        fence_layer_case(block, ROW, 3, "stone", west, east, extra, above)
    no_panic()


# Ce que le mur voit au-dessus de lui : sa hauteur et son poteau en dépendent, et rien ne les corrige ensuite quand il n'a
# pour voisins que des blocs pleins (qui ne changent pas) : c'est l'état de la pose qui reste.
WALL_ABOVE = [
    "air",
    "stone",
    "oak_slab[type=top]",
    "oak_slab[type=bottom]",
    "oak_fence",
    "oak_fence_gate[facing=north]",
    "stone_stairs[facing=north,half=bottom]",
    "stone_stairs[facing=north,half=top]",
    "mossy_stone_brick_wall",
    "white_carpet",
    "glass",
]


@scenario
def place_wall_above():
    """Un seul muret, posé à la baguette entre deux pierres sous divers blocs : mêmes états qu'à la main. Personne ne corrige
    ensuite son état (les pierres ne changent pas) : la hauteur de ses côtés et son poteau sont ceux de la pose, calculés
    d'après le bloc du dessus."""
    reset_arena("creative")
    for slot, item in enumerate(FENCE_HOTBAR):
        ctl("command", f"item replace entity @s hotbar.{slot} with {item}")
    ctl("wait", 2)
    for over in WALL_ABOVE:
        fence_layer_case("stone_brick_wall", 1, 1, "stone", "stone", "stone", [], {0: over})
    no_panic()


@scenario
def place_fence_survival():
    """En survie, une rangée de barrières posée à la baguette est payée en barrières et use la baguette, et U la reprend :
    même si un voisin posé à la main a changé les connexions du bout (§9 : la forme ne compte pas), les 5 sont retirées
    et rendues, et la barrière posée à la main reste."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:oak_fence", 20)
    ctl("fill", 18, 201, 13, 22, 201, 13, "oak_fence")
    wand_click(20, 201, 13, "north")
    check(count(18, 201, 12, 22, 201, 12) == {"oak_fence": 5}, f"rangée posée : {count(18, 201, 12, 22, 201, 12)}")
    check(item_count("minecraft:oak_fence") == 15, f"barrières restantes : {item_count('minecraft:oak_fence')} au lieu de 15")
    check(held().get("durability_left") == 245, f"durabilité : {held()}")
    ctl("setblock", 23, 201, 12, "oak_fence")
    ctl("wait", 3)
    end = ctl_json("block", 22, 201, 12)["state"]
    check("east=true" in end, f"le bout n'a pas changé de connexion : {end}")
    message = undo()
    check(message == "Undone: 5 blocks", f"barre d'action : {message!r}")
    check(count(18, 201, 12, 22, 201, 12) == {}, f"après U : {count(18, 201, 12, 22, 201, 12)}")
    check(ctl_json("block", 23, 201, 12)["state"].startswith("minecraft:oak_fence"), "la barrière posée à la main est partie")
    check(item_count("minecraft:oak_fence") == 20, f"barrières : {item_count('minecraft:oak_fence')} au lieu de 20")
    no_panic()


@scenario
def break_fence_undo():
    """Casser une rangée à la baguette laisse les voisins dans les mêmes états que la casser à la main un bloc à la fois
    (le portillon, la vitre ou le muret d'à côté, ce qui est au-dessus), et U la remet dans les états d'une pose à la
    main : barrières en chêne, vitres et murets en pierre."""
    reset_arena("creative")
    for slot, item in enumerate(FENCE_HOTBAR):
        ctl("command", f"item replace entity @s hotbar.{slot} with {item}")
    ctl("wait", 2)
    for block, above in FAMILIES.items():
        item = block.removeprefix("minecraft:")
        for west, east in (("stone", "oak_fence_gate[facing=north]"), ("glass_pane", "cobblestone_wall")):
            for side in FENCE_X:
                fence_scene(side, block, ROW, 1, "row", west, east, [], above)
            # À la main : un bloc à la fois, la main vide (la case 9 de la barre est vide).
            x0 = FENCE_X["hand"]
            ctl("tp", x0 + ROW / 2, 201, FENCE_Z - 3 + 0.5)
            ctl("select", 9)
            for i in range(ROW):
                ctl("break", x0 + i, 201, FENCE_Z)
            # À la baguette : un clic gauche sur la rangée.
            x0 = FENCE_X["wand"]
            ctl("tp", x0 + ROW / 2, 201, FENCE_Z - 3 + 0.5)
            ctl("select", 1)
            wand_attack(x0 + ROW // 2, 201, FENCE_Z, "north")
            hand, wand = fence_states(FENCE_X["hand"], ROW, 1), fence_states(FENCE_X["wand"], ROW, 1)
            label = f"{block} entre {west} et {east}"
            check(all("air" in hand[(dx, 201, 0)] for dx in range(ROW)), f"{label} : la casse à la main n'a pas tout cassé")
            different = {cell: (hand[cell], wand[cell]) for cell in hand if hand[cell] != wand[cell]}
            check(not different, f"{label} : après la casse, la baguette laisse d'autres états : {different}")
            # U remet la rangée ; à la main, on la repose de gauche à droite.
            message = undo()
            check(message == "Undone: 5 blocks", f"{label} : barre d'action {message!r}")
            x0 = FENCE_X["hand"]
            ctl("tp", x0 + ROW / 2, 201, FENCE_Z - 3 + 0.5)
            ctl("wait", 3)
            for i in range(ROW):
                hand_place(x0 + i, 201, FENCE_Z, item)
            hand, wand = fence_states(FENCE_X["hand"], ROW, 1), fence_states(FENCE_X["wand"], ROW, 1)
            different = {cell: (hand[cell], wand[cell]) for cell in hand if hand[cell] != wand[cell]}
            check(not different, f"{label} : après U, la rangée n'a pas les états d'une pose à la main : {different}")
    no_panic()


# Un carré de 3 × 2 sur le dessus d'un socle de pierre : toutes les cases de la couche ont des voisins du coup sur leurs
# quatre côtés. Le socle est en y = 201, la couche en y = 202, x de x0 + 1 à x0 + 3, z de FENCE_Z - 1 à FENCE_Z.
PATCH = (3, 2)
# Au-dessus de la couche (y = 203), par (colonne, rangée) : de quoi changer la hauteur et le poteau des murets.
PATCH_ABOVE = {(0, 0): "stone", (1, 0): "oak_slab[type=top]", (2, 1): "oak_fence", (1, 1): "stone_brick_wall"}


def patch_scene(side: str, west: str, east: str) -> None:
    x0 = FENCE_X[side]
    ctl("fill", x0 - 1, 201, FENCE_Z - 3, x0 + 5, 205, FENCE_Z + 2, "air")
    ctl("fill", x0 + 1, 201, FENCE_Z - 1, x0 + PATCH[0], 201, FENCE_Z - 1 + PATCH[1] - 1, "stone")
    for dz in range(PATCH[1]):
        ctl("setblock", x0, 202, FENCE_Z - 1 + dz, west)
        ctl("setblock", x0 + 1 + PATCH[0], 202, FENCE_Z - 1 + dz, east)
    for (column, row), over in PATCH_ABOVE.items():
        ctl("setblock", x0 + 1 + column, 203, FENCE_Z - 1 + row, over)


def patch_states(x0: int) -> dict:
    cells = {}
    for dx in range(0, PATCH[0] + 2):
        for y in (202, 203):
            for dz in range(-1, PATCH[1] + 1):
                cells[(dx, y, dz)] = ctl_json("block", x0 + dx, y, FENCE_Z + dz)["state"]
    return cells


@scenario
def place_fence_patch():
    """Une couche de 3 × 2 posée sur le dessus d'un socle de pierre, avec le bloc de la main gauche (barrière, vitre ou
    muret) : mêmes états qu'à la main, dans l'ordre de la baguette. Chaque case a des voisines du coup de tous les côtés."""
    reset_arena("creative")
    for slot, item in enumerate(FENCE_HOTBAR):
        ctl("command", f"item replace entity @s hotbar.{slot} with {item}")
    ctl("wait", 2)
    west, east, _ = CONTEXTS["pierre et portillon"]
    for block in FAMILIES:
        item = block.removeprefix("minecraft:")
        for side in FENCE_X:
            patch_scene(side, west, east)
        start = (PATCH[0] // 2, 0)
        order = layer_order(PATCH[0], PATCH[1], start)
        x0 = FENCE_X["hand"]
        for column, row in order:
            # La rangée du fond se pose depuis le sud : les cases de la rangée de devant, déjà posées, boucheraient la vue.
            ctl("tp", x0 + column + 0.5, 201, FENCE_Z + 2.5 if row else FENCE_Z - 2.5)
            ctl("wait", 2)
            hand_place(x0 + 1 + column, 202, FENCE_Z - 1 + row, item)
        x0 = FENCE_X["wand"]
        ctl("tp", x0 + 2.5, 201, FENCE_Z - 3 + 0.5)
        ctl("select", 1)
        offhand(f"minecraft:{item}", 1)
        wand_click(x0 + 1 + start[0], 201, FENCE_Z - 1 + start[1], "up")
        hand, wand = patch_states(FENCE_X["hand"]), patch_states(FENCE_X["wand"])
        placed = {(1 + c, 202, row - 1): hand[(1 + c, 202, row - 1)] for c, row in order}
        check(all(item in state for state in placed.values()), f"{block} : la couche à la main n'est pas posée : {placed}")
        different = {cell: (hand[cell], wand[cell]) for cell in hand if hand[cell] != wand[cell]}
        check(
            not different,
            f"{block} : la baguette ne pose pas comme la main :\n"
            + "\n".join(f"  {cell}\n    main     {a}\n    baguette {b}" for cell, (a, b) in different.items()),
        )
        ctl("command", "item replace entity @s weapon.offhand with minecraft:air")
    no_panic()


# --- Mine for Horizon (§5) ----------------------------------------------------------------------------
# Les deux mods se partagent `²` (touche `wheel` de Wands for Horizon, touche de Mine for Horizon, même défaut). Ces scénarios
# demandent le jeu de test avec Mine for Horizon : `E2E_MINE=<mine_for_horizon.hmod> tools/test_instance.sh play`. Mine for Horizon ne
# fait rien avec une baguette en main principale ; avec tout autre objet, il agit comme seul.


# --- Deux langues, et l'anglais pour les autres (spec §5.3) -----------------------------------
# Le jeu change de langue en cours de partie (`options-set lang`, comme l'écran Langue) : la barre d'action, le nom des
# objets, le texte sous le viseur et l'infobulle sont ceux de la langue du joueur qui lit. Une langue sans fichier dans le
# mod (de_de) montre l'anglais, jamais une clé brute.

LANGUAGES = {  # langue : (« rien à annuler », nom de chaque baguette)
    "fr_fr": (
        "Rien à annuler",
        {
            "stone": "Baguette en pierre",
            "iron": "Baguette en fer",
            "diamond": "Baguette en diamant",
            "netherite": "Baguette en netherite",
            "unbreakable": "Baguette incassable",
        },
    ),
    "en_us": ("Nothing to undo", NAMES),
}
# La case 1 de la barre d'objets, en pixels du jeu (échelle 3) dans l'écran d'inventaire de la fenêtre de test, 1280×720 :
# le curseur y fait paraître l'infobulle de la baguette.
HOTBAR_SLOT_1 = (141, 187)


def set_language(code: str) -> None:
    """Change la langue du jeu comme l'écran Langue : `options-set` l'applique tout de suite et l'écrit dans options.txt."""
    ctl("options-set", "lang", code)
    ctl("wait", 40)  # les ressources se rechargent
    chosen = ctl_json("options-get", "lang")["options"]["lang"]["value"]
    check(chosen == code, f"la langue du jeu est {chosen}, pas {code}")


def drain_history() -> None:
    """Appuie sur U jusqu'à ce que l'historique d'annulation du joueur soit vide (10 coups au plus) : les scénarios d'avant
    ont pu y laisser des coups. Un message qui n'annule rien (« Nothing to undo ») le dit ; « - » est la barre remise à zéro,
    U n'a pas été lue."""
    for _ in range(12):
        message = undo()
        if message != "-" and not message.startswith("Undone"):
            return
    raise AssertionError("l'historique d'annulation ne se vide pas")


def hover_wand(name: str) -> None:
    """Capture l'infobulle de la baguette de la case 1 : l'inventaire ouvert, le curseur dessus."""
    ctl("open-inventory")
    try:
        ctl("scroll-at", *HOTBAR_SLOT_1, 0)
        shot(name)
    finally:
        ctl("close")
    ctl("wait", 2)


def language_screens(prefix: str) -> None:
    """Les captures d'une langue, que Claude lit : le texte sous le viseur (nombres, pierre manquante, baguette usée) et
    l'infobulle. Sol 5×5 de pierre, baguette en fer, 10 pierres : « No lock · place 10 · break 25 » en anglais."""
    reset_arena("survival")
    hold("wands_for_horizon:iron_wand")
    give("minecraft:stone", 10)
    floor_5x5()
    # Debout sur un bloc derrière le sol, pour le voir d'en haut, à portée.
    ctl("setblock", 20, 202, 11, "stone")
    ctl("tp", 20.5, 203, 11.5)
    ctl("wait", 3)
    ctl("look-at", "block", 20, 201, 14, "up")
    # La discussion se tait avant la première capture : elle cache le texte sous le viseur. Les commandes d'après ne disent
    # rien (`reset_arena` coupe leur retour).
    shot_clean(f"{prefix}_hud_counts")
    ctl("command", "clear @s minecraft:stone")
    shot(f"{prefix}_hud_missing")
    hold("wands_for_horizon:iron_wand[damage=249]")
    ctl("look-at", "block", 20, 201, 14, "up")
    shot(f"{prefix}_hud_worn")
    hold("wands_for_horizon:iron_wand")
    hover_wand(f"{prefix}_tooltip")


@scenario
def language_fr_en():
    """En `fr_fr`, U sans rien à annuler affiche « Rien à annuler » et les cinq objets s'appellent « Baguette en pierre »,
    « Baguette en fer »… ; en `en_us`, « Nothing to undo » et « Stone Wand »… Le texte sous le viseur et l'infobulle de
    chaque langue sont en capture (fr_hud_*, fr_tooltip, en_hud_*, en_tooltip) : les mots français sont ceux d'avant."""
    reset_arena("survival")
    drain_history()
    try:
        for code, prefix in (("fr_fr", "fr"), ("en_us", "en")):
            nothing, names = LANGUAGES[code]
            set_language(code)
            reset_arena("survival")
            message = undo()
            check(message == nothing, f"{code} : barre d'action {message!r} au lieu de {nothing!r}")
            ctl("command", "gamerule send_command_feedback true")
            for tier, name in names.items():
                ctl("command", "clear")
                reply = say(f"give @s wands_for_horizon:{tier}_wand")
                check(f"[{name}]" in reply, f"{code} : la baguette {tier} devrait s'appeler « {name} » : {reply}")
            language_screens(prefix)
    finally:
        set_language("en_us")
    no_panic()


@scenario
def language_fallback():
    """Une langue sans fichier dans le mod (de_de) : le joueur lit l'anglais (« Nothing to undo », « Stone Wand »), jamais
    une clé brute. Le texte sous le viseur et l'infobulle sont en capture (de_hud_*, de_tooltip)."""
    reset_arena("survival")
    drain_history()
    try:
        set_language("de_de")
        reset_arena("survival")
        message = undo()
        check(message == "Nothing to undo", f"de_de : barre d'action {message!r}")
        check("wands_for_horizon" not in message, f"une clé brute dans la barre d'action : {message!r}")
        ctl("command", "gamerule send_command_feedback true")
        ctl("command", "clear")
        reply = say("give @s wands_for_horizon:stone_wand")
        check("[Stone Wand]" in reply, f"de_de : la baguette devrait s'appeler « Stone Wand » : {reply}")
        language_screens("de")
    finally:
        set_language("en_us")
    no_panic()


def need_mine() -> None:
    if not with_mine():
        raise Skip("E2E_MINE n'est pas défini : le jeu de test n'a pas Mine for Horizon")
    _, ids = loaded_mods()
    check("mine_for_horizon" in ids, f"mine_for_horizon n'est pas chargé : {ids}")


def shot_clean(name: str) -> None:
    """Une capture après que la discussion s'est effacée (10 s) : les erreurs des commandes de `reset_arena` cachent le
    texte sous le viseur."""
    ctl("wait", 220)
    shot(name)


@scenario
def mine_still_works():
    """Une pioche en fer, `²` maintenue et une ligne de 5 pierres, en survie : les 5 cassent d'un seul minage, comme
    avant (forme « Libre », celle du départ). Il passe aussi après le suivant, qui tourne la molette `²` : la forme
    de Mine for Horizon n'a pas bougé."""
    need_mine()
    reset_arena("survival")
    hold("minecraft:iron_pickaxe")
    ctl("fill", 20, 202, 14, 20, 202, 18, "stone")
    ctl("key", WHEEL_KEY, "down")
    try:
        ctl("wait", 3)
        ctl("look-at", "block", 20, 202, 14, "north")
        ctl("wait", 3)
        shot_clean("mine_pickaxe")
        ctl_json("break", 20, 202, 14, "--timeout", 40)
        ctl("wait", 3)
    finally:
        ctl("key", WHEEL_KEY, "up")
        ctl("wait", 2)
    left = count(20, 202, 14, 20, 202, 18)
    check(left == {}, f"il reste {left} : Mine for Horizon doit casser les 5 pierres")
    no_panic()


@scenario
def mine_inert_with_wand():
    """Une baguette en main principale et `²` maintenue : Mine for Horizon ne fait rien. Ce que le scénario vérifie :
    - la molette change le mode de la baguette (lu par ce que le serveur pose), et la barre d'objets ne défile pas ;
    - une rangée de 5 blocs d'obsidienne, minée à la main (en Horizontal, la baguette ne fait rien sur un sol) : seul le
      bloc visé casse, en créatif où Mine for Horizon casse toute la rangée sinon.
    La capture mine_wand se lit à la main, le scénario ne la vérifie pas : ni texte ni contours de Mine for Horizon n'y sont
    attendus, seulement le texte de la baguette sous le viseur. `diag!` ne dit rien d'un mod wasm : l'absence de Mine for Horizon
    se lit à ces effets."""
    need_mine()
    reset_arena("creative")
    hold("wands_for_horizon:iron_wand")
    try:
        start = server_mode()
        selected = wheel_notch(-1)
        after = server_mode()
        check(start == "Sans verrou", f"mode de départ : {start}")
        check(after == "Nord-Sud", f"la molette, `²` maintenue, n'a pas changé le mode de la baguette : {after}")
        check(selected == 1, f"la barre d'objets a défilé : case {selected}")
        set_mode("Horizontal")
        ctl("fill", 20, 201, 12, 20, 201, 16, "obsidian")
        ctl("key", WHEEL_KEY, "down")
        try:
            ctl("wait", 3)
            ctl("look-at", "block", 20, 201, 14, "up")
            shot_clean("mine_wand")
            ctl("mouse", "left", "click")
            ctl("wait", 4)
        finally:
            ctl("key", WHEEL_KEY, "up")
            ctl("wait", 2)
        row = count(20, 201, 12, 20, 201, 16)
        check(row == {"obsidian": 4}, f"la rangée d'obsidienne : {row} au lieu de 4 blocs (seul le bloc visé casse)")
        check(count(20, 201, 14, 20, 201, 14) == {}, "le bloc visé est encore là")
    finally:
        restore_mode()
    no_panic()


# --- Textures ----------------------------------------------------------------------------------


def magenta_pixels(name: str) -> int:
    """Les pixels magenta de la capture `name` : la couleur de la texture manquante (un damier noir et magenta), même
    assombrie par l'éclairage. Rien dans l'arène ni dans les baguettes n'a cette couleur."""
    from PIL import Image

    with Image.open(SHOTS / f"{name}.png") as image:
        data = image.convert("RGB").tobytes()
    return sum(
        1 for r, g, b in zip(data[0::3], data[1::3], data[2::3]) if r > 90 and b > 90 and g < r // 5 and abs(r - b) < r // 6
    )


@scenario
def textures_in_game():
    """Chaque baguette en main (tex_hand_*, à la première personne) et au sol (tex_ground_*_0 à 2), en captures que
    Claude lit, et les cinq ensemble dans la barre d'objets (tex_hotbar). Aucune capture ne montre la texture manquante.
    Un objet au sol tourne : trois captures à 21 ticks d'écart, pour qu'il ne soit pas vu par la tranche sur toutes. La
    discussion et le tutoriel sont cachés le temps des captures."""
    shots = []

    def take(name: str) -> None:
        shot(name)
        shots.append(name)

    ctl("options-set", "tutorialStep", "none")
    ctl("options-set", "chatVisibility", 2)
    try:
        for tier in WANDS:
            item = f"wands_for_horizon:{tier}_wand"
            reset_arena("creative")
            hold(item)
            ctl("look", 0, 10)
            ctl("wait", 50)  # l'objet remonte dans la main, son nom s'efface
            take(f"tex_hand_{tier}")
            ctl("command", "clear")
            ctl("command", f'summon item 20.5 201.1 11.9 {{Item:{{id:"{item}",count:1}},PickupDelay:32767,Motion:[0.0,0.0,0.0]}}')
            ctl("wait", 10)
            ctl("look", 0, 42)
            found = ground_items()
            check([entity["item"] for entity in found] == [item], f"{tier} : au sol, attendu la baguette seule : {found}")
            for turn in range(3):
                take(f"tex_ground_{tier}_{turn}")
                ctl("wait", 17)  # 21 ticks avec ceux de shot
        reset_arena("creative")
        for slot, tier in enumerate(WANDS):
            ctl("command", f"item replace entity @s hotbar.{slot} with wands_for_horizon:{tier}_wand")
        ctl("select", 9)
        ctl("wait", 40)
        take("tex_hotbar")
    finally:
        ctl("options-set", "chatVisibility", 0)
    missing = {name: n for name in shots if (n := magenta_pixels(name))}
    check(not missing, f"texture manquante (pixels magenta) : {missing}")
    no_panic()


def main() -> int:
    names = sys.argv[1:] or list(SCENARIOS)
    failed = 0
    for name in names:
        try:
            SCENARIOS[name]()
            print(f"{name} ok")
        except Skip as why:
            print(f"{name} SKIP: {why}")
        except Exception as error:  # chaque scénario continue après l'échec d'un autre
            failed += 1
            print(f"{name} FAIL: {error}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
