/* Ask: builds MindBot's screens for LifeThrift from a MindBot checkout, and pins them. The same layout as Topogram's
   and AdeeboMeter's Ask builds, so every app pins MindBot the same way.
     node ask/build.mjs <MindBot checkout>     (from desktop/; the checkout must be clean and have npm install done)
     node ask/build.mjs --check                (the package in public/ask/mindbot matches the pin)
   It writes, into public/ask/:
     mindbot/           MindBot's package (its own scripts/build-lib.mjs), unchanged
     app.js             ask/main.ts + ask/host.ts with MindBot's site/chat-view, mind-view, mind-map, bundled
     mindbot.css        MindBot's site/style.css, unchanged
     MINDBOT-PIN.txt    the commit, and a hash of mindbot/ to check it by
   index.html and lifethrift.css there are LifeThrift's own. */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));
const out = resolve(here, '..', 'public', 'ask');

/* sha256 of the lines "<sha256 of the file>  ./<path>" sorted by path, as `find . -type f | LC_ALL=C sort | xargs sha256sum | sha256sum` */
/** Line endings don't count: a Windows checkout writes CRLF, git keeps LF, and the pin must hold on both. */
const lf = b => b.includes(13) ? Buffer.from(b.toString('latin1').replace(/\r\n/g, '\n'), 'latin1') : b;
function treeOf() {
  const files = [];
  const walk = d => { for (const n of readdirSync(d)) { const p = join(d, n); if (statSync(p).isDirectory()) walk(p); else files.push(p); } };
  walk(join(out, 'mindbot'));
  const rel = p => './' + relative(join(out, 'mindbot'), p).split(sep).join('/');
  const list = files.map(rel).sort().map(r => createHash('sha256').update(lf(readFileSync(join(out, 'mindbot', r)))).digest('hex') + '  ' + r + '\n').join('');
  return { tree: createHash('sha256').update(list).digest('hex').slice(0, 16), count: files.length };
}
if (process.argv[2] === '--check') {
  const want = (/^tree .*: ([0-9a-f]{16})$/m.exec(readFileSync(join(out, 'MINDBOT-PIN.txt'), 'utf8')) || [])[1];
  const { tree, count } = treeOf();
  console.log(tree === want ? `public/ask/mindbot matches the pin (${count} files, ${tree})` : `public/ask/mindbot does NOT match the pin: ${tree}, pinned ${want}`);
  process.exit(tree === want ? 0 : 1);
}
const mb = resolve(process.argv[2] || '');
const git = (...a) => execFileSync('git', ['-C', mb, ...a], { encoding: 'utf8' }).trim();
if (!existsSync(join(mb, 'site', 'chat-view.ts'))) throw new Error('Not a MindBot checkout: ' + mb);
if (git('status', '--porcelain')) throw new Error('The MindBot checkout has changes: commit or stash them, so the pin is exactly one commit.');
const commit = git('rev-parse', 'HEAD');

/* 1. MindBot's package, as MindBot builds it */
execFileSync(process.execPath, [join(mb, 'scripts', 'build-lib.mjs')], { cwd: mb, stdio: 'inherit' });
rmSync(join(out, 'mindbot'), { recursive: true, force: true });
cpSync(join(mb, 'dist', 'mindbot'), join(out, 'mindbot'), { recursive: true });

/* 2. the page: LifeThrift's host and MindBot's screens in one file; MindBot itself stays the package above */
const { build } = createRequire(join(mb, 'package.json'))('esbuild');
await build({
  entryPoints: [join(here, 'main.ts')], bundle: true, format: 'esm', target: 'es2022', minify: true, legalComments: 'none',
  outfile: join(out, 'app.js'), alias: { 'mindbot-site': join(mb, 'site') }, external: ['./mindbot/index.js'], logLevel: 'warning',
  banner: { js: `/* LifeThrift Ask, built by desktop/ask/build.mjs from desktop/ask/main.ts and MindBot ${commit.slice(0, 7)} site/ (MIT). Don't edit. */` },
});
cpSync(join(mb, 'site', 'style.css'), join(out, 'mindbot.css'));

/* 3. the pin */
const { tree, count } = treeOf();
const version = JSON.parse(readFileSync(join(out, 'mindbot', 'package.json'), 'utf8')).version;
writeFileSync(join(out, 'MINDBOT-PIN.txt'), [
  `commit ${commit}`,
  `MindBot pinned for LifeThrift's Ask.`,
  `repo     github.com/adeeb111/MindBot`,
  `version  ${version} (dist/mindbot/package.json)`,
  `built    node ask/build.mjs <checkout>: build-lib -> public/ask/mindbot (${count} files); site/chat-view, mind-view,`,
  `         mind-map + ask/main.ts -> public/ask/app.js; site/style.css -> public/ask/mindbot.css`,
  `tree     sha256 of every file's sha256, sorted by path: ${tree}`,
  `         check: node ask/build.mjs --check`,
  `options  createMindBot({ host, space: 'lifethrift', store: <the vault>, autoStudy: false, languages: ['en'] })`,
  `         no research engine, no model, no files: money questions go to Host.money (modules/ask).`,
  `Never edit public/ask/mindbot, app.js or mindbot.css. To move the pin: check out the new commit, run this again.`,
  ''].join('\n'));
console.log(`Ask built from MindBot ${commit.slice(0, 7)}: ${count} package files, tree ${tree}`);
