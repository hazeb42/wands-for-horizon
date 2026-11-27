#!/usr/bin/env python3
"""Scénarios en jeu de Builder's Wand : python3 tools/e2e.py [noms...]. Le jeu de test doit tourner
(E2E_HOME=$PWD/target/e2e tools/test_instance.sh play). Chaque scénario réussi écrit « nom ok »."""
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
    """Met `item` dans la main et la sélectionne (barre d'objets, case 1)."""
    ctl("select", 1)
    ctl("command", f"item replace entity @s weapon.mainhand with {item}")
    ctl("wait", 2)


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
    """Le jeu de test charge dist/builderswand.hmod : l'arène se remet, le log le dit, rien n'a paniqué."""
    reset_arena()
    check(count(0, 200, 0, 40, 200, 40).get("stone") == 41 * 41, "le sol de l'arène n'est pas complet")
    number, ids = loaded_mods()
    check(number >= 1, "aucun mod wasm chargé")
    check("builderswand" in ids, f"builderswand n'est pas chargé : {ids}")
    no_panic()


WANDS = {  # baguette : durabilité (None : incassable)
    "stone": 131,
    "iron": 250,
    "diamond": 1561,
    "netherite": 2031,
    "unbreakable": None,
}


def say(command: str) -> str:
    """Ce que le jeu répond à une commande : son retour est « ok » même quand elle échoue, c'est le texte qui le dit."""
    reply = " | ".join(ctl_json("command", command)["chat"])
    ctl("wait", 2)  # le client n'a l'inventaire qu'un tick ou deux après
    return reply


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
        item = f"builderswand:{tier}_wand"
        ctl("command", "clear")
        reply = say(f"give @s {item} 2")
        check("Gave 2" in reply, f"/give {item} : {reply}")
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
    say("give @s builderswand:netherite_wand 1")
    try:
        open_block("furnace")
        ctl("click-slot", 0, "shift")
        fuel = next(s for s in ctl_json("screen")["slots"] if s["slot"] == 301)
    finally:
        ctl("close")
    ctl("wait", 2)
    check(fuel["item"] is None, f"la baguette en netherite est un combustible : {fuel}")
    check([s["item"] for s in stacks()] == ["builderswand:netherite_wand"], f"la baguette a quitté l'inventaire : {stacks()}")
    # Les quatre autres recettes existent.
    for tier in ("iron", "diamond", "netherite", "unbreakable"):
        ctl("command", f"recipe take @s builderswand:{tier}_wand")
        reply = say(f"recipe give @s builderswand:{tier}_wand")
        check("Unlocked 1 recipe" in reply, f"recette {tier} : {reply}")
    # La baguette en pierre se fabrique à l'établi : la pierre taillée en haut à droite (case 102), les bâtons au
    # centre et en bas à gauche (104, 106), la poudre de redstone en bas à droite (108).
    ctl("command", "clear")
    ctl("command", "recipe take @s builderswand:stone_wand")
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
            result["item"] == "builderswand:stone_wand",
            f"le résultat de l'établi est {result['item']}, pas la baguette en pierre",
        )
        ctl("click-slot", 200, "shift")
    finally:
        ctl("close")
    ctl("wait", 2)  # le client n'a l'inventaire qu'un tick ou deux après
    check(
        [s["item"] for s in stacks()] == ["builderswand:stone_wand"],
        f"la baguette fabriquée n'est pas dans l'inventaire : {stacks()}",
    )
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:stone_wand")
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:iron_wand[damage=244]")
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:iron_wand")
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
    """Une baguette en fer à 1 de durabilité ne pose rien et affiche « Baguette usée »."""
    reset_arena("survival")
    hold("builderswand:iron_wand[damage=249]")
    check(held().get("durability_left") == 1, f"durabilité de départ : {held()}")
    give("minecraft:stone", 64)
    floor_5x5()
    ctl("command", 'title @s actionbar "-"')
    ctl("wait", 2)
    wand_click(20, 201, 14, "up")
    check(count(10, 202, 5, 30, 210, 25) == {}, f"posé : {count(10, 202, 5, 30, 210, 25)}")
    actionbar = ctl_json("messages", 1)["actionbar"]
    check(actionbar == "Baguette usée", f"barre d'action : {actionbar!r}")
    check(item_count("minecraft:stone") == 64, f"pierres restantes : {item_count('minecraft:stone')}")
    check(held().get("durability_left") == 1, f"durabilité : {held()}")
    no_panic()


@scenario
def chest_still_opens():
    """Un clic droit sur un coffre, baguette en main, ouvre le coffre et ne pose rien. Accroupi, la baguette est
    utilisée : le coffre est refusé (entité de bloc), rien n'est posé et aucun écran ne s'ouvre."""
    reset_arena("survival")
    hold("builderswand:iron_wand")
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:iron_wand")
    give("minecraft:torch", 64)
    ctl("setblock", 20, 201, 12, "torch")
    ctl("wait", 3)
    wand_click(20, 201, 12)
    check(count(10, 201, 5, 30, 210, 25) == {"torch": 1}, f"posé : {count(10, 201, 5, 30, 210, 25)}")
    check(item_count("minecraft:torch") == 64, f"torches restantes : {item_count('minecraft:torch')}")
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
    hold("builderswand:stone_wand")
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:iron_wand")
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
    hold("builderswand:diamond_wand")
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
    hold("builderswand:netherite_wand")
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
    hold("builderswand:stone_wand")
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
    hold("builderswand:stone_wand")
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
    hold("builderswand:stone_wand")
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


def main() -> int:
    names = sys.argv[1:] or list(SCENARIOS)
    failed = 0
    for name in names:
        try:
            SCENARIOS[name]()
            print(f"{name} ok")
        except Exception as error:  # chaque scénario continue après l'échec d'un autre
            failed += 1
            print(f"{name} FAIL: {error}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
