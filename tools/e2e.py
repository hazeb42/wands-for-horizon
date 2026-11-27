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
