#!/usr/bin/env bash
# Construit le mod de mod/ en .hmod WebAssembly : dist/<id>.hmod. On le glisse sur la fenêtre du launcher
# (ou on le copie dans horizon-mods/ de l'instance) : pas de build natif, pas d'autorisation de code natif.
#   tools/hmod.sh
# Même code que mod/, pour la version d'Horizon que fixe `horizon` dans [native] de mod/horizon-mod.toml.
# Un mod porte du code natif ou du wasm, pas les deux : le build se fait dans une copie, target/hmod/, où le
# manifeste perd [native] et Cargo.toml gagne [package.metadata.horizon] sdk. La copie garde le SDK
# (.horizon/) et la compilation entre deux builds.
# Il faut cargo-horizon-mod (~/.local/bin/cargo-horizon-mod, ou CARGO_HORIZON_MOD).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
STAGE=$ROOT/target/hmod
TOOL=${CARGO_HORIZON_MOD:-cargo-horizon-mod}

mkdir -p "$STAGE"
# Le SDK de mod/.horizon (copié du cache d'Ultimine, voir README) amorce le dossier de travail la première fois.
if [ ! -e "$STAGE/.horizon" ] && [ -e "$ROOT/mod/.horizon" ]; then cp -a "$ROOT/mod/.horizon" "$STAGE/.horizon"; fi
for part in src assets data icon.png; do
    rm -rf "${STAGE:?}/$part"
    if [ -e "$ROOT/mod/$part" ]; then cp -r "$ROOT/mod/$part" "$STAGE/$part"; fi
done

ID=$(python3 -I - "$ROOT/mod" "$STAGE" <<'EOF'
import pathlib, sys, tomllib
mod, stage = map(pathlib.Path, sys.argv[1:])
text = (mod / "horizon-mod.toml").read_text()
manifest = tomllib.loads(text)
horizon = manifest["native"]["horizon"]
lines = text.splitlines()
start = lines.index("[native]")
end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("[")), len(lines))
# Les commentaires et lignes vides juste au-dessus de [native] partent avec lui.
while start > 0 and (lines[start - 1].startswith("#") or not lines[start - 1].strip()):
    start -= 1
(stage / "horizon-mod.toml").write_text("\n".join(lines[:start] + lines[end:]).rstrip() + "\n")
cargo = (mod / "Cargo.toml").read_text()
if "[package.metadata.horizon]" in cargo:
    sys.exit("mod/Cargo.toml a déjà [package.metadata.horizon]")
cargo = cargo.rstrip() + (
    "\n\n# Ajouté par tools/hmod.sh : le build d'Horizon de [native] horizon.\n"
    f'[package.metadata.horizon]\nsdk = "{horizon}"\n'
)
(stage / "Cargo.toml").write_text(cargo)
print(manifest["id"])
EOF
)

(cd "$STAGE" && "$TOOL" build --wasm)
mkdir -p "$ROOT/dist"
cp "$STAGE/target/horizon-mod/$ID.hmod" "$ROOT/dist/$ID.hmod"
"$TOOL" check "$ROOT/dist/$ID.hmod"
echo "dist/$ID.hmod"
