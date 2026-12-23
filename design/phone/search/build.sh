#!/bin/sh
# Rebuilds the canvas. screen.html is put together from the approved designs (../frame, ../goals, ../new-work) and this folder's parts,
# so a style or a sample there shows here too.
U=${ULTRAHAND:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.21.1}
cd "$(dirname "$0")" || exit 1
node "$U/shared/theme/check.mjs" ../theme.tokens.json | tail -1 || exit 1
node "$U/shared/theme/css.mjs" ../theme.tokens.json --style --out theme.html
F=../frame/screen.html N=../new-work/screen.html
{
  echo '<template id="uh-screen">'
  sed -n '/^<style>/,/^<\/style>/p' $F | sed -e '/^\/\* Connecting a Mac/,/^$/d' -e '/^<\/style>/d'
  sed -e 's/\.bar + \.field/.bar:not(.main) + .field/' -e 's/\.bar:has(+ \.field)/.bar:not(.main):has(+ .field)/' ../goals/parts.css  # Needs me keeps its title above the first item
  grep -E '^(\[data-tone="release"\]|\.work |\.ver |\.log |\.projbtn |\.group\.padded|\.threadnote|\.facts|\.gist|\.ways|\.pro )' $N
  cat parts.css; echo '</style>'
  cat sections.html; echo '</template>'; echo '<script>'
  cat ../goals/world.js
  sed -n -e '/^  var ITEMS = {/,/^  };/p' $F
  sed -n -e '/^  var IDEAS = {/,/^  };/p' -e '/^  var WORK = {/,/^  };/p' $N
  echo 'window.ultrahandSetup = function (canvas) {'
  sed -n -e '/^  function holds(/p' -e '/^  function optionRows(/,/^  }/p' -e '/^  function reply(/p' -e '/^  function preview(/,/^  }/p' -e '/^  var BODY = {/,/^  };/p' $F
  cat app.js; echo '</script>'
} > screen.html
cat head.html theme.html > rounds/head.tmp.html
node "$U/shared/canvas/build.mjs" --presets "$U/skills/mobile/references/presets.md" --config config.json --screen screen.html --head rounds/head.tmp.html --title "Taskboard for iPhone: Search Everywhere, and Releases" --out index.html
rm -f rounds/head.tmp.html
