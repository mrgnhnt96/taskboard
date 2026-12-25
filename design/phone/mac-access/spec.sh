#!/bin/sh
# Measures the built canvas and writes spec.json. The two sheets open over Goals, so they're opened by their own controls.
U=${ULTRAHAND:-$HOME/.claude/plugins/cache/mrgnhnt96/ultrahand/0.21.1}
cd "$(dirname "$0")" || exit 1
T=$(mktemp -d)
node "$U/shared/handoff/spec.mjs" --steps --blueprint blueprint/blueprint.json --presets blueprint/presets.json > "$T/plain.json" || exit 1
node -e '
const fs = require("fs"), steps = JSON.parse(fs.readFileSync(process.argv[1])), out = [];
const click = (s) => `ultrahandCanvas.root.querySelector(${JSON.stringify(s)}).click();`;
for (let i = 0; i < steps.length; i += 3) {
  const [go, wait, look] = steps.slice(i, i + 3), screen = look.name.split(".")[0];
  if (screen === "three") { out.push(go, wait, look); continue; }
  const open = click("[data-act=macs]") + (screen === "mac" ? click("#layer [data-act=open]") : "");
  out.push({ eval: go.eval.replace(JSON.stringify(screen), "\"goals\"") }, wait, { eval: open }, wait, { ...look, inspect: ".sheet" });
}
fs.writeFileSync(process.argv[2], JSON.stringify(out));' "$T/plain.json" "$T/steps.json" || exit 1
node "$U/shared/input/drive.mjs" run index.html "$T/steps.json" --out "$T/inspect" > "$T/log" 2>&1 || { tail -c 800 "$T/log"; exit 1; }
node "$U/shared/handoff/spec.mjs" --blueprint blueprint/blueprint.json --presets blueprint/presets.json --parts blueprint/parts.json \
  --tokens ../theme.tokens.json --inventory ../THEME.md --inspect "$T/inspect" --round 2 --approved 2026-12-24 --root ../../.. --out spec.json
rm -rf "$T"
