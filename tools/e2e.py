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
