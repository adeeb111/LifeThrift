// Prints {name: "<svg…>"} for the lucide icons named on the command line,
// read from the desktop app's own lucide copy (no network, same icons as the app).
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
const dir = resolve(process.argv[2]);
const out = {};
for (const name of process.argv.slice(3)) {
  const mod = await import(pathToFileURL(`${dir}/${name}.js`).href);
  const node = Object.values(mod)[0];
  const kids = node[2].map(([tag, attrs]) => `<${tag} ${Object.entries(attrs).map(([k, v]) => `${k}="${v}"`).join(" ")}/>`).join("");
  out[name] = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${kids}</svg>`;
}
console.log(JSON.stringify(out));
