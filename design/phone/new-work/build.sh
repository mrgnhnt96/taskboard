#!/bin/sh
# Rebuilds the canvas from the phone theme, the config and the screens.
U=${ULTRAHAND:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.21.0}
cd "$(dirname "$0")" || exit 1
node "$U/shared/theme/check.mjs" ../theme.tokens.json | tail -1 || exit 1
node "$U/shared/theme/css.mjs" ../theme.tokens.json --style --out theme.html
cat head.html theme.html > rounds/head.tmp.html
node "$U/shared/canvas/build.mjs" --presets "$U/skills/mobile/references/presets.md" --config config.json --screen screen.html --head rounds/head.tmp.html --title "Taskboard for iPhone: New Work, Ideas, Releases and Macs" --out index.html
rm -f rounds/head.tmp.html
