# LifeThrift

Your money, on your PC. Free, open source, offline. No account, no server, no telemetry.

## Layout

| Folder | What it is |
|---|---|
| `core/` | Money type, encrypted vault, audit log, module registry |
| `modules/money` | Transactions, transfers, refunds, budgets, bills, debt |
| `modules/capture` | Documents, receipts, matching them to transactions |
| `modules/invest` | Holdings, Canadian ACB, returns, **stock watchers** |
| `modules/household` | Things you own, renewals, warranties, grocery prices |
| `modules/radar` | Alert rules |
| `modules/insights` | Net worth, cash forecast, daily briefing |
| `modules/sim` | What-if calculators |
| `crypto/`, `sync/` | Keys, recovery, device sync (preview) |
| `parsers/` | File readers, run as a separate `lt-parse` process |
| `connectors/quotes` | Price services and market hours (ported from an earlier desktop app) |
| `desktop/` | Tauri 2 app |
| `tests/acceptance` | Release gates |

A new feature is a new folder under `modules/` plus one line in `desktop/src-tauri/src/session.rs`.

## Build (Windows)

```
cd desktop
npm install
cargo build --release -p lt-parsers --bin lt-parse
copy ..\target\release\lt-parse.exe src-tauri\binaries\lt-parse-x86_64-pc-windows-msvc.exe
npm run tauri build
```

Licence: GPL-3.0-or-later.
