#!/bin/sh
U=/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.18.0
cd "$(dirname "$0")" && node $U/shared/canvas/build.mjs --presets $U/skills/desktop/references/presets.md --config config.json --screen screen.html --title "Goals list · calmer" --out index.html
