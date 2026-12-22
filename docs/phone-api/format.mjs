/** JSON with every value that fits in 160 columns on one line, so a changed fixture is a short diff. */
export function format(value) {
  const inline = (v) =>
    v === null || typeof v !== "object" ? JSON.stringify(v)
    : Array.isArray(v) ? `[${v.map(inline).join(", ")}]`
    : Object.keys(v).length ? `{${Object.entries(v).map(([k, x]) => `${JSON.stringify(k)}: ${inline(x)}`).join(", ")}}` : "{}";
  const block = (v, pad, used) => {
    const line = inline(v);
    if (v === null || typeof v !== "object" || pad.length + used + line.length <= 159) return line;
    const deeper = pad + "  ";
    const rows = Array.isArray(v)
      ? v.map((x) => deeper + block(x, deeper, 0))
      : Object.entries(v).map(([k, x]) => `${deeper}${JSON.stringify(k)}: ${block(x, deeper, k.length + 4)}`);
    return Array.isArray(v) ? `[\n${rows.join(",\n")}\n${pad}]` : `{\n${rows.join(",\n")}\n${pad}}`;
  };
  return block(value, "", 0) + "\n";
}
