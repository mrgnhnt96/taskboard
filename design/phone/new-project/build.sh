#!/bin/sh
# Rebuilds the canvas. screen.html is the approved new-work design (../new-work) with the parts this folder replaces:
# parts.css and attach.css after its styles, create.js and attach.js after its functions. The dock with Search is from ../search.
U=${ULTRAHAND:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.21.1}
cd "$(dirname "$0")" || exit 1
mkdir -p rounds
cat create.js attach.js > rounds/js.tmp
node "$U/shared/theme/check.mjs" ../theme.tokens.json | tail -1 || exit 1
node "$U/shared/theme/css.mjs" ../theme.tokens.json --style --out theme.html
N=../new-work/screen.html
{
  echo '<template id="uh-screen">'
  sed -n '/^<style>/,/^<\/style>/p' $N | sed -e '/^<\/style>/d'
  grep -E '^(\.searchbar|\.filters|\.choice \.tick|\.row \.state|\.row:is\(|\.progress)' ../goals/parts.css
  grep -E '^(\.find |\.find:|\.filters|\.rel|\[data-text-scale="2"\]\[data-width-class="compact"\] \.find |\[data-height-class="compact"\] :is\(\.find, \.new\)|\.searchbar|\.dock \.tab|@container screen \(width < 350px\))' ../search/parts.css
  cat parts.css attach.css; echo '</style>'
  echo '<section data-screen="goals" data-title="Goals" data-uh="goals"></section>'
  grep -E '^<section data-screen="(newtask|newgoal|newidea|newbacklog|plan)"' $N | sed -e 's/ data-group="[^"]*"//' -e 's/data-title="New goal"/data-title="New prompt"/'
  echo '<div class="layer" id="layer" hidden></div>'; echo '</template>'
  sed -n '/^<script>/,/^<\/script>/p' $N | sed -e "s/to === 'needs' || to === 'goals'/to !== 'goals'/" -e "s/^  var TYPES = '/  var TYPES = '[data-find],/" \
    -e "s/\['task', 'goal', 'idea', 'backlog'\]\.map/['goal', 'task', 'idea', 'backlog'].map/" -e "s/^  function \(reset\|clear\|submit\|bring\|render\|setStage\|planPage\|face\)(/  var \1 = function (/" |
    awk 'FNR==NR { extra = extra $0 "\n"; next } /^  canvas\.root\.addEventListener\(.click./ && !done { printf "%s", extra; done = 1 } { print }' rounds/js.tmp -
} > screen.html
cat head.html theme.html > rounds/head.tmp.html
node "$U/shared/canvas/build.mjs" --presets "$U/skills/mobile/references/presets.md" --config config.json --screen screen.html --head rounds/head.tmp.html --title "Taskboard for iPhone: New Work in the Right Project" --out index.html
rm -f rounds/head.tmp.html rounds/js.tmp
