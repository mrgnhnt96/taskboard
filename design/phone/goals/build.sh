#!/bin/sh
# Rebuilds the canvas. screen.html is put together from the first phone design's styles (../frame) and this folder's parts.
U=${ULTRAHAND:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.21.0}
cd "$(dirname "$0")" || exit 1
node "$U/shared/theme/check.mjs" ../theme.tokens.json | tail -1 || exit 1
node "$U/shared/theme/css.mjs" ../theme.tokens.json --style --out theme.html
{
  echo '<template id="uh-screen">'
  sed -n '/^<style>/,/^<\/style>/p' ../frame/screen.html | sed -e '/^\/\* Connecting a Mac/,/^$/d' -e '/^\/\* The lock screen/,/^$/d' -e '/^<\/style>/d'
  cat parts.css; echo '</style>'
  cat sections.html; echo '</template>'; echo '<script>'
  cat world.js app.js; echo '</script>'
} > screen.html
cat head.html theme.html > rounds/head.tmp.html
node "$U/shared/canvas/build.mjs" --presets "$U/skills/mobile/references/presets.md" --config config.json --screen screen.html --head rounds/head.tmp.html --title "Taskboard for iPhone: Goals, Tasks, Search and Backlog" --out index.html
rm -f rounds/head.tmp.html
