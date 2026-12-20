# LifeThrift

Your money, on your PC. Free, open source, offline. No account, no server, no telemetry.

The whole app in pictures: [Theory of Everything (PDF)](docs/LifeThrift-Theory-of-Everything.pdf).

## What it does

- **This month**: will you break even, what's safe to spend per day, bills left.
- **Why did I spend more?** The change split into plain reasons, down to the shop and the bank line.
- **Money found**: charged twice, fees, price rises, charges after you cancelled.
- **Reads your files**: bank CSV / OFX / PDF statements, app screenshots, receipts (photo or PDF), saved emails (.eml, .mbox, Outlook .msg), broker CSVs. You check before anything is added.
- **Groceries**: item prices across receipts, your own inflation.
- **Canada tax** and a **retirement** plan, from your own numbers.
- **Ask**: questions in plain words ("how much did I spend on coffee last month"), answered from your own records, offline.
- **Phone**: a separate phone web app shows a locked summary and sends receipt photos back, through a folder your cloud app syncs.

## Promises

- Nothing leaves your PC unless you put it in a folder yourself. The phone summary is locked before it's written.
- Nothing listens. Background watching (Downloads, the phone folder) is off until you turn it on.
- Every number can be traced to the file and row it came from.

## Layout

| Folder | What it is |
|---|---|
| `core/` | Money type, encrypted vault, audit log, module registry |
| `modules/money` | Transactions, transfers, refunds, budgets, bills, debt |
| `modules/capture` | Documents, receipts, matching them to transactions |
| `modules/invest` | Holdings, Canadian ACB, returns, **stock watchers** |
| `modules/household` | Things you own, renewals, warranties, grocery prices |
| `modules/radar` | Alert rules |
| `modules/insights` | Net worth, cash forecast, briefing, "why did I spend more", money found |
| `modules/tax` | Canadian tax year, contribution room, refund estimate |
| `modules/sim` | Retirement and what-if calculators |
| `modules/invoice` | Invoices, saved as PDF |
| `modules/desk` | Notes and to-do |
| `modules/ask` | Answers money questions from your records, for the Ask page |
| `crypto/`, `sync/` | Vault keys, recovery, the phone lock; device sync (switched off until rebuilt) |
| `parsers/` | File readers, run as a separate `lt-parse` process |
| `connectors/quotes` | Price services and market hours |
| `desktop/` | Tauri 2 app (Rust commands in `src-tauri/src`, screens in `src/`) |
| `mobile/` | Phone web app (Vite + TypeScript), its own screens |
| `tests/acceptance` | Release gates |
| `docs/` | Theory of Everything; rebuild with `python3 tools/toe/build.py` |

A new feature is a new folder under `modules/` plus one line in `desktop/src-tauri/src/session.rs`.

## Build (Windows)

You need Rust (MSVC), Node.js, the Visual Studio C++ Build Tools, WebView2 and Perl. The vault's encryption
(SQLCipher) builds OpenSSL from source, and that needs Perl: install Strawberry Perl
(`winget install StrawberryPerl.StrawberryPerl`) and open a new terminal.

The first build takes a long time (about 30 minutes for debug and again for release, most of it compiling OpenSSL);
later builds reuse it. The `LNK4099 PDB 'ossl_static.pdb' was not found` lines while linking are harmless: OpenSSL's
debug-symbol file isn't kept.

```
cd desktop
npm install
cargo build --release -p lt-parsers --bin lt-parse
copy ..\target\release\lt-parse.exe src-tauri\binaries\lt-parse-x86_64-pc-windows-msvc.exe
npm run tauri build
```

Phone app:

```
cd mobile
npm install
npm run build
```

The `mobile/dist` folder is a static site (GitHub Pages works).

## Tests

Tests don't need the `lt-parse` sidecar: without it a debug build uses an empty stand-in (with a warning) and the app
says the file reader is missing. A release build stops until the real one is built.

```
cargo test --workspace
cd desktop && npx tsc --noEmit -p .
cd ../mobile && npx tsc --noEmit -p .
```

Test data in this repo is made up. Never commit real statements, receipts or emails.

Licence: GPL-3.0-or-later.
