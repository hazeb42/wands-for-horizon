#!/usr/bin/env bash
# Le jeu de test de Wands for Horizon : build | play | stop.
# E2E_HOME est le dossier temporaire du jeu de test. Rien n'est changé dans ~/.local/share/horizon ni dans le
# launcher : le jeu lancé est une copie de la version, dans E2E_HOME, avec dist/wands_for_horizon.hmod en --dev-mod.
# E2E_MINE, s'il pointe vers un mine_for_horizon.hmod, le charge aussi (les scénarios de compatibilité).
# Depuis les leases du launcher (nightly du 19 novembre 2026), un client installé par le launcher refuse d'être
# lancé hors de son bouton Jouer, d'où la copie (1 Go, faite une fois par dossier de test).
set -euo pipefail

: "${E2E_HOME:?E2E_HOME doit pointer vers un dossier temporaire}"
ROOT=$(cd "$(dirname "$0")/.." && pwd)
GAME=$HOME/.local/share/horizon
# La version du joueur, celle où le mod est testé. Le mod est construit avec le SDK du 19 novembre (f00125f), que
# cette version charge aussi (voir [native] de mod/horizon-mod.toml).
BASE=nightly-2026-11-22-f1bb66f
INSTALLED=$HOME/.local/share/horizon-launcher/versions/$BASE
V=$E2E_HOME/horizon
PACK=wisdom_horizon_lite_sans_brouillard-1.3.7.hshader

case "${1:-}" in
build)
    "$ROOT/tools/hmod.sh"
    ;;
play)
    [ -d "$INSTALLED" ] || { echo "$BASE n'est pas installée : horizon-launcher install $BASE" >&2; exit 2; }
    [ -x "$V/horizon-client" ] || cp -a "$INSTALLED" "$V"
    mkdir -p "$E2E_HOME/shaderpacks"
    rm -f "$E2E_HOME/.shape"
    cp "$GAME/shaderpacks/$PACK" "$GAME/shaderpacks/$PACK.txt" "$E2E_HOME/shaderpacks/" 2>/dev/null || true
    [ -e "$E2E_HOME/horizon-graphics.txt" ] || cp "$GAME/horizon-graphics.txt" "$E2E_HOME/"
    # E2E_SHADER : l'id du pack à activer, vide pour aucun.
    sed -i "s/^pickedShaderPack:.*/pickedShaderPack:${E2E_SHADER:-}/" "$E2E_HOME/horizon-graphics.txt"
    MODS=(--dev-mod "$ROOT/dist/wands_for_horizon.hmod")
    if [ -n "${E2E_MINE:-}" ]; then MODS+=(--dev-mod "$E2E_MINE"); fi
    HORIZON_HOME=$E2E_HOME HORIZON_NO_AUDIO=1 HORIZON_TELEMETRY_URL=off \
        HORIZON_API_DISCOVERY=http://127.0.0.1:9/ \
        "$V/horizon-ctl" --socket "$E2E_HOME/c.sock" launch --world arene --creative --wait \
        --game "$V/horizon-client" --offscreen --resources "$V/.local/horizon-client/26.3" --radius 6 \
        "${MODS[@]}"
    ;;
stop)
    HORIZON_HOME=$E2E_HOME "$V/horizon-ctl" --socket "$E2E_HOME/c.sock" quit || true
    # Le chemin du binaire de la copie seulement : jamais le jeu du joueur, ni ce script.
    for _ in $(seq 1 60); do
        pgrep -f "^$V/horizon-client" > /dev/null || exit 0
        sleep 1
    done
    echo "le jeu de test ne s'est pas arrêté" >&2
    exit 1
    ;;
*)
    echo "usage : $0 build | play | stop" >&2
    exit 2
    ;;
esac
