#!/bin/sh
# Rebuilds the canvas: styles from ../new-work, ../search, ../frame and ../mac-names, then parts.css and app.js.
# Name and picture is ../mac-names's own page, taken from its app.js.
U=${ULTRAHAND:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.21.1}
cd "$(dirname "$0")" || exit 1
node "$U/shared/theme/css.mjs" ../theme.tokens.json --style --out theme.html
N=../mac-names/app.js
{
  echo '<template id="uh-screen">'
  sed -n '/^<style>/,/^<\/style>/p' ../new-work/screen.html | sed '/^<\/style>/d'
  sed -n '/^\/\* The lock screen \*\//,/^\.note \.acts input/p' ../frame/screen.html
  grep -E '^(\.find |\.find:active|\[data-text-scale="2"\]\[data-width-class="compact"\] \.find |\[data-height-class="compact"\] :is\(\.find|\.dock \.tab |@container screen \(width < 350px\)|\.finddock)' ../search/parts.css
  cat ../mac-names/parts.css parts.css; echo '</style>'
  for s in 'goals|Goals' 'mac|One Mac' 'edit|Name and picture' 'three|Hours, usage and alerts'; do echo "<section data-screen=\"${s%%|*}\" data-title=\"${s#*|}\" data-uh=\"${s%%|*}\"></section>"; done
  echo '<div class="layer" id="layer" hidden></div></template>'; echo '<script>'
  echo 'window.ultrahandSetup = function (canvas) {'
  sed -n -e '/^  var PHOTO = /p' -e '/^  var EMOJI = /p' -e '/^  function esc(/p' -e '/^  function hap(/p' -e '/^  function note(/,/^  }/p' -e '/^  function changed(/p' -e '/^  function preview(/,/^  }/p' -e '/^  function tile(/p' -e '/^  function tiles(/,/^  }/p' -e '/^  function edit(/,/^  }/p' -e '/^  function redraw(/p' -e '/^  function tell(/p' $N
  cat app.js; echo '</script>'
} > screen.html
cat head.html theme.html > rounds/head.tmp.html
node "$U/shared/canvas/build.mjs" --presets "$U/skills/mobile/references/presets.md" --config config.json --screen screen.html --head rounds/head.tmp.html --title "Taskboard for iPhone: Opening and Editing a Mac" --out index.html
rm -f rounds/head.tmp.html
