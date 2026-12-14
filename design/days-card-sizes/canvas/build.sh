#!/bin/sh
# Assemble screen.html from src/ and build the canvas.
set -e
cd "$(dirname "$0")"
{
  echo '<template id="uh-screen">'
  echo '<style>'; cat src/*.css; echo '</style>'
  cat src/sections.html
  echo '</template>'
  echo '<script>'; cat src/*.js
  echo 'window.ultrahandSetup = function (c) { setup(c); };'
  echo '</script>'
} > screen.html
UH="${UH:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.18.0}"
node "$UH/shared/canvas/build.mjs" --presets "$UH/skills/desktop/references/presets.md" \
  --config config.json --head head.html --screen screen.html --title "Days card sizes" --out index.html
