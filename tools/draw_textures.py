#!/usr/bin/env python3
"""Dessine les textures 32×32 des cinq baguettes : python3 tools/draw_textures.py <dossier>
(il faut Pillow, `python3-pil`). Écrit les cinq PNG, puis `planche.png` : la série agrandie ×8, avec la taille réelle
et ×2 en dessous. Pour mettre à jour le mod : dessiner dans un dossier à part, puis copier les cinq `*_wand.png` dans
mod/assets/wands_for_horizon/textures/item/.

Dessin original, fait pour ce mod. Le manche, la bague et le contour sont calculés ; chaque tête est peinte case par
case ci-dessous, une lettre par ton, la lumière venant d'en haut à gauche."""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

SIZE = 32

# Les tons d'une matière : W reflet pur, H très clair, L clair, M moyen, D sombre, K creux, O contour.
WOOD = {"L": (184, 136, 80), "D": (106, 72, 40), "O": (50, 32, 16)}
GOLD = {"H": (255, 240, 160), "L": (250, 214, 90), "M": (218, 170, 48), "D": (160, 112, 28), "O": (88, 56, 8)}
PURPLE = {"H": (232, 196, 255), "L": (196, 138, 238), "M": (148, 90, 202), "D": (100, 54, 150), "O": (48, 22, 76)}
STONE = {
    "H": (190, 190, 186), "L": (160, 160, 157), "M": (126, 126, 125), "D": (96, 96, 97), "K": (70, 70, 73),
    "O": (36, 36, 40),
}
IRON = {
    "W": (255, 255, 255), "H": (242, 243, 246), "L": (218, 220, 224), "M": (188, 190, 196), "D": (146, 149, 159),
    "K": (112, 115, 128), "O": (54, 56, 68),
}
DIAMOND = {
    "W": (255, 255, 255), "H": (214, 255, 248), "L": (150, 246, 232), "M": (76, 216, 208), "D": (36, 170, 176),
    "K": (20, 124, 140), "O": (10, 62, 74),
}
NETHERITE = {
    "H": (176, 154, 158), "L": (128, 108, 113), "M": (94, 78, 84), "D": (70, 57, 64), "K": (48, 39, 45),
    "O": (18, 13, 16),
}
STAR = {
    "W": (255, 255, 255), "H": (255, 253, 224), "L": (250, 240, 176), "M": (228, 208, 132), "D": (188, 162, 104),
    "O": (92, 56, 128),
}


def darker_collar(m: dict) -> dict:
    """La bague de pierre ou de fer : sa matière, un ton plus bas pour se détacher de la tête."""
    return {"H": m["L"], "L": m["M"], "M": m["D"], "D": m["K"], "O": m["O"]}


# Une tête : la case (x, y) de son premier caractère, puis une ligne de texte par rangée. « . » laisse la case vide.

# Un éclat de roche brut : contour brisé, trois pans (dessus clair, face gauche, flanc dans l'ombre) et une fente.
STONE_HEAD = ((17, 1), [
    "......H.......",
    ".....HHL......",
    ".....HLLL..HH.",
    ".....HLLLLHLLD",
    ".HHHLLLLLLLKD.",
    "..HLLLLLLKDDD.",
    "..LLLLLKKDDDDD",
    ".HMMMMKDDDDDD.",
    "HMMMMKMKDDKKK.",
    "LMMMMKMMKDK...",
    "..MMMMKDDDK...",
    "..DMMDDKK.....",
    "..DDDK........",
])

# Un bloc de fer biseauté, en volume : dessus clair, flanc dans l'ombre (la profondeur suit l'axe du manche), et une
# face polie sertie d'un biseau, traversée d'un reflet.
IRON_HEAD = ((19, 1), [
    "...HHHHHHHHD",
    "..HHHHHHHHKD",
    ".HHHHHHHHKDD",
    "WWWWWWWWWKDD",
    "WHHHHHHHDKDD",
    "WHMMMMLWDKDD",
    "WHMMMLWMDKDD",
    "WHMMLWMMDKDD",
    "WHMLWMMLDKDD",
    "WHLWMMLMDKD.",
    "WHWMMLMMDK..",
    "LDDDDDDDDD..",
])

# Diamant en taille radiant, penché dans l'axe du manche : une couronne en « glace pilée » (petites facettes de tons
# alternés), une table dont le X sépare quatre pans (deux clairs, deux sombres, face à face) et une seule étincelle.
DIAMOND_HEAD = ((19, 1), [
    ".....HHLM..",
    "....LMHHML.",
    "...HHHHDDMD",
    "..MHHHDDDLM",
    ".LLHWHDDDKD",
    "HMHWWWLLLMM",
    "LHDDWLLLLD.",
    "MMDDDLLLK..",
    "LKDDKLMD...",
    "MLMKMDK....",
    ".DDMKD.....",
])

# Netherite : une pointe sombre et anguleuse, trois angles vifs prolongés d'ergots, une arête dans l'axe du manche qui
# sépare le pan éclairé du pan dans l'ombre, et un rivet d'or.
NETHERITE_HEAD = ((18, 1), [
    "............H",
    ".........HHHD",
    "......HHHLLD.",
    ".HHHHHLLLLKD.",
    "..HLLLLLLKD..",
    "..HLLLLLKDD..",
    "..HMMLgGDDD..",
    "...HMMGgDD...",
    "...HMKMDDD...",
    "...HKDDDDD...",
    "...KDDDDDDD..",
    "........KDD..",
    ".........KD..",
])

# L'étoile du Nether : quatre longs rayons effilés aux flancs creux, un cœur blanc. Quatre éclats violets, détachés et
# sans contour, scintillent entre les rayons.
STAR_HEAD = ((16, 1), [
    ".......H.......",
    ".......H.......",
    ".......H.......",
    "......HLM......",
    "......HLM......",
    ".....HHLMM.....",
    "...HHHWWWLMM...",
    "HHHLLWWWWWLLMMD",
    "...MMLWWWLDD...",
    ".....MLLMDD....",
    "......HLD......",
    "......LMD......",
    ".......D.......",
    ".......D.......",
    ".......D.......",
])

# Les éclats : des cases posées après le contour, là où elles ne touchent rien.
GLINTS = {
    (cx + dx, cy + dy): tone
    for cx, cy in ((19, 4), (28, 3), (27, 12))
    for dx, dy, tone in ((0, 0, PURPLE["H"]), (1, 0, PURPLE["M"]), (-1, 0, PURPLE["M"]), (0, 1, PURPLE["M"]), (0, -1, PURPLE["M"]))
}
WANDS = {
    "stone": dict(label="Pierre", head=STONE_HEAD, tones=STONE, collar=darker_collar(STONE), collar_at=3),
    "iron": dict(label="Fer", head=IRON_HEAD, tones=IRON, collar=darker_collar(IRON), collar_at=3),
    "diamond": dict(label="Diamant", head=DIAMOND_HEAD, tones=DIAMOND, collar=GOLD, collar_at=4),
    "netherite": dict(label="Netherite", head=NETHERITE_HEAD, tones=NETHERITE, collar=GOLD, collar_at=3),
    "unbreakable": dict(label="Incassable", head=STAR_HEAD, tones=STAR, collar=PURPLE, collar_at=4, glints=GLINTS),
}
# Les lettres propres à une tête, hors des tons de sa matière : g et G, le rivet d'or de la netherite.
EXTRA = {"g": GOLD["L"], "G": GOLD["M"]}


def handle() -> dict:
    """Le manche en bois : une diagonale de 2 cases, du bas à gauche jusque sous la tête, un nœud tous les 5 pas."""
    cells = {}
    for x in range(3, 22):
        for tone, total in (("L", 31), ("D", 32)):
            y = total - x
            if 10 <= y <= 28:
                cells[(x, y)] = WOOD["D" if tone == "L" and x % 5 == 2 else tone]
    for position in ((3, 28), (4, 28), (3, 27)):  # le bout, plus sombre
        cells[position] = WOOD["D"]
    return cells


def collar(tones: dict, start: int) -> dict:
    """La bague, en travers du manche sous la tête : deux rangs à partir de x - y = `start`, éclairée en haut."""
    cells = {}
    for x in range(SIZE):
        for y in range(SIZE):
            across, along = x + y - 31, x - y - start
            if -1 <= across <= 2 and 0 <= along <= 1:
                cells[(x, y)] = tones[("H", "L", "M", "D")[across + 1] if along == 0 else ("L", "M", "D", "D")[across + 1]]
    return cells


def head(wand: dict) -> dict:
    (left, top), rows = wand["head"]
    tones = wand["tones"] | EXTRA
    return {(left + i, top + j): tones[letter] for j, row in enumerate(rows) for i, letter in enumerate(row) if letter != "."}


def draw(wand: dict) -> Image.Image:
    parts = [  # du dessous au dessus : (cases, couleur du contour)
        (handle(), WOOD["O"]),
        (collar(wand["collar"], wand["collar_at"]), wand["collar"]["O"]),
        (head(wand), wand["tones"]["O"]),
    ]
    colour, edge = {}, {}
    for rank, (cells, line) in enumerate(parts):
        for position, tone in cells.items():
            colour[position] = tone
            edge[position] = (rank, line)

    image = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    for position, tone in colour.items():
        image.putpixel(position, tone + (255,))
    # Contour d'une case, de la couleur de la partie touchée (la plus haute l'emporte).
    for x in range(SIZE):
        for y in range(SIZE):
            near = [edge[p] for p in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)) if p in edge]
            if near and (x, y) not in colour:
                image.putpixel((x, y), max(near)[1] + (255,))
    for position, tone in wand.get("glints", {}).items():
        image.putpixel(position, tone + (255,))
    return image


def sheet(images: dict) -> Image.Image:
    """La planche : chaque baguette ×8, son nom, puis la taille réelle et ×2, sur les gris de l'inventaire."""
    pad, cell = 20, SIZE * 8
    width = len(images) * (cell + pad) + pad
    result = Image.new("RGBA", (width, pad + cell + 120), (139, 139, 139, 255))
    pen = ImageDraw.Draw(result)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 20)
    except OSError:
        font = ImageFont.load_default()
    for i, (name, image) in enumerate(images.items()):
        x = pad + i * (cell + pad)
        result.alpha_composite(image.resize((cell, cell), Image.Resampling.NEAREST), (x, pad))
        pen.text((x, pad + cell + 10), WANDS[name]["label"], fill=(255, 255, 255, 255), font=font)
        for offset, scale in ((0, 1), (50, 2), (132, 2)):
            if offset == 132:  # une case de barre d'objets sombre, pour juger les contours sur fond foncé
                pen.rectangle((x + 128, pad + cell + 40, x + 199, pad + cell + 111), fill=(48, 48, 48, 255))
            size = SIZE * scale
            top = pad + cell + 44 + (64 - size) // 2
            result.alpha_composite(image.resize((size, size), Image.Resampling.NEAREST), (x + offset, top))
    return result


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__.splitlines()[0], file=sys.stderr)
        return 2
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    images = {name: draw(wand) for name, wand in WANDS.items()}
    for name, image in images.items():
        image.save(out / f"{name}_wand.png")
    sheet(images).save(out / "planche.png")
    print(out / "planche.png")
    return 0


if __name__ == "__main__":
    sys.exit(main())
