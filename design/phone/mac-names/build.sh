#!/bin/sh
# Rebuilds the canvas: styles from ../new-work and the lock screen's from ../frame, then parts.css and app.js.
U=${ULTRAHAND:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.21.1}
cd "$(dirname "$0")" || exit 1
node "$U/shared/theme/css.mjs" ../theme.tokens.json --style --out theme.html
{
  echo '<template id="uh-screen">'
  sed -n '/^<style>/,/^<\/style>/p' ../new-work/screen.html | sed '/^<\/style>/d'
  sed -n '/^\/\* The lock screen \*\//,/^\.note \.acts input/p' ../frame/screen.html
  cat parts.css; echo '</style>'
  for s in 'lock|Lock screen' 'macs|Macs' 'mac|One Mac' 'edit|Name and picture'; do echo "<section data-screen=\"${s%%|*}\" data-title=\"${s#*|}\" data-uh=\"${s%%|*}\"></section>"; done
  echo '<div class="layer" id="layer" hidden></div></template>'; echo '<script>'; cat app.js; echo '</script>'
} > screen.html
cat head.html theme.html > rounds/head.tmp.html
node "$U/shared/canvas/build.mjs" --presets "$U/skills/mobile/references/presets.md" --config config.json --screen screen.html --head rounds/head.tmp.html --title "Taskboard for iPhone: Mac Nicknames, Pictures and Notifications" --out index.html
rm -f rounds/head.tmp.html
