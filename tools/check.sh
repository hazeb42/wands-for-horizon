#!/usr/bin/env bash
# Vérifie le mod de mod/ contre le SDK de la version que vise mod/horizon-mod.toml, sans rien exécuter du mod :
# `cargo horizon-mod check` (cargo check pour l'hôte et pour wasm32, les règles du format, et ce que le mod
# utilise de l'API). Dans une copie, target/check/, pour que mod/ reste tel que le launcher le veut ; la copie
# garde le SDK (.horizon/) et la compilation d'une fois sur l'autre.
# Il faut cargo-horizon-mod (~/.local/bin/cargo-horizon-mod, ou CARGO_HORIZON_MOD).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
STAGE=$ROOT/target/check
TOOL=${CARGO_HORIZON_MOD:-cargo-horizon-mod}

mkdir -p "$STAGE"
# Le SDK de mod/.horizon (copié du cache d'Ultimine, voir README) amorce le dossier de travail la première fois.
if [ ! -e "$STAGE/.horizon" ] && [ -e "$ROOT/mod/.horizon" ]; then cp -a "$ROOT/mod/.horizon" "$STAGE/.horizon"; fi
for part in src assets data icon.png horizon-mod.toml Cargo.toml; do
    rm -rf "${STAGE:?}/$part"
    if [ -e "$ROOT/mod/$part" ]; then cp -r "$ROOT/mod/$part" "$STAGE/$part"; fi
done
cd "$STAGE" && "$TOOL" check
