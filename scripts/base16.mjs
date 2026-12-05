// Rebuilds the bundled base16 catalog (decision 0022) from a checkout of
// https://github.com/tinted-theming/schemes: `node scripts/base16.mjs <checkout>`.
import { copyFileSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const checkout = process.argv[2];
if (!checkout) throw new Error("usage: node scripts/base16.mjs <tinted-theming/schemes checkout>");
const out = join(import.meta.dirname, "..", "src", "lib", "features", "themes");
const keys = Array.from({ length: 16 }, (_, i) => `base0${i.toString(16).toUpperCase()}`);

const schemes = readdirSync(join(checkout, "base16"))
  .filter((file) => file.endsWith(".yaml"))
  .map((file) => {
    const text = readFileSync(join(checkout, "base16", file), "utf8");
    const field = (key) =>
      new RegExp(`^${key}:\\s*"?([^"\\n]*?)"?\\s*$`, "m").exec(text)?.[1]?.trim();
    const colors = keys.map((key) =>
      new RegExp(`^\\s+${key}:\\s*"(#[0-9a-fA-F]{6})"`, "m").exec(text)?.[1]?.toLowerCase(),
    );
    if (colors.some((color) => !color)) throw new Error(`${file}: missing a color`);
    return { name: field("name"), variant: field("variant"), colors };
  })
  .sort((a, b) => a.name.localeCompare(b.name));
writeFileSync(join(out, "base16-schemes.json"), `${JSON.stringify(schemes)}\n`);
copyFileSync(join(checkout, "LICENSE"), join(out, "base16-schemes.LICENSE"));
console.log(`${schemes.length} schemes`);
