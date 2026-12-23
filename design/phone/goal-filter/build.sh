#!/bin/sh
# Rebuilds the canvas. screen.html is put together from the approved designs (../frame, ../goals, ../new-work, ../search) and this
# folder's parts, so a style or a sample there shows here too. filter.js comes last and replaces the goal page's task list.
U=${ULTRAHAND:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.21.1}
cd "$(dirname "$0")" || exit 1
mkdir -p rounds
node "$U/shared/theme/check.mjs" ../theme.tokens.json | tail -1 || exit 1
node "$U/shared/theme/css.mjs" ../theme.tokens.json --style --out theme.html
F=../frame/screen.html N=../new-work/screen.html
{
  echo '<template id="uh-screen">'
  sed -n '/^<style>/,/^<\/style>/p' $F | sed -e '/^\/\* Connecting a Mac/,/^$/d' -e '/^<\/style>/d'
  sed -e 's/\.bar + \.field/.bar:not(.main) + .field/' -e 's/\.bar:has(+ \.field)/.bar:not(.main):has(+ .field)/' -e 's/#results/:is(#results, #found)/g' ../goals/parts.css
  grep -E '^(\[data-tone="release"\]|\.work |\.ver |\.log |\.projbtn |\.group\.padded|\.threadnote|\.facts|\.gist|\.ways|\.pro )' $N
  sed -e 's/#results/:is(#results, #found)/g' ../search/parts.css; cat parts.css; echo '</style>'
  grep -E 'data-screen="(goal|task|goals|search|need)"' ../search/sections.html | sed -e 's/ data-group="[^"]*"//'
  echo '<div id="layer" class="layer" hidden></div>'; echo '</template>'; echo '<script>'
  cat ../goals/world.js world-more.js
  sed -n -e '/^  var ITEMS = {/,/^  };/p' $F
  sed -n -e '/^  var IDEAS = {/,/^  };/p' -e '/^  var WORK = {/,/^  };/p' $N
  echo 'window.ultrahandSetup = function (canvas) {'
  sed -n -e '/^  function holds(/p' -e '/^  function optionRows(/,/^  }/p' -e '/^  function reply(/p' -e '/^  function preview(/,/^  }/p' -e '/^  var BODY = {/,/^  };/p' $F
  # A to-do in a goal is done by the owner, so its button isn't Answer.
  sed -e '/^  canvas\.root\.addEventListener(.click./,$d' -e 's/^  reset();$/  reset();/' -e "/^  function goalActs/,/^  }/s/main('Answer', 'answer'/main(W.T[g.key].todo ? 'See what to do' : 'Answer', 'answer'/" -e "/^  function taskActs/,/^  }/s/case 'n': return (/case 'n': return t.todo ? main('Done', 'elsewhere', 0, { id: 'Works as in the approved Needs me' }) : (/" ../search/app.js |
    sed -e '/^    if (is(.limit.)) { Object.keys(W.T)/a\
    fresh();'
  cat filter.js
  sed -n '/^  canvas\.root\.addEventListener(.click./,$p' ../search/app.js
  echo '</script>'
} > screen.html
cat head.html theme.html > rounds/head.tmp.html
node "$U/shared/canvas/build.mjs" --presets "$U/skills/mobile/references/presets.md" --config config.json --screen screen.html --head rounds/head.tmp.html --title "Taskboard for iPhone: Filter a Goal's Tasks" --out index.html
rm -f rounds/head.tmp.html
