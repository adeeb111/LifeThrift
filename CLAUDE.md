# Working on LifeThrift

LifeThrift is Adeeb's offline app for money and daily life on Windows (Tauri 2, Rust), with a separate phone web app.
Read this file and `HANDOVER.md`, then start. Nothing else first. `README.md` says which folder is what.

## Adeeb's orders come first

1. **Do what he asked, only that.** Anything else you find is one line for him at the end, not a fix.
2. **"Push", "stop" or "finish" means now.** Commit, push, say what fails, stop.
3. **His last message wins** over every file here. Think a decision of his is wrong? Say so once and ask.
4. **Short replies in plain words:** what is better for him, what still fails, what he has to do.

## Don't go round in circles

| Situation | Limit |
| --- | --- |
| Looking around before the first change | about 10 files. No audit, no review of finished work |
| The same thing fails | 2 tries, then stop: what fails, what you tried, 2 ways on. He chooses |
| Full test run | at most 2 in a task. After the second: push, list what fails |
| A test failed before your change | one line in `HANDOVER.md`, go on |
| Anything that can hang | a timeout. Not done by then: end it and say so |
| About 1 hour without something he can see or try | stop and show what there is |
| Helper agents, bug hunts, new reviews | only if he asks |

Fix the cause, not the one case. Say "not checked on Windows" when it wasn't. Never call something working that you didn't see working.

## This repository is public

- Never commit a real statement, receipt, email, screenshot, name, balance, holding, key or password. Not in tests, comments or commit messages.
- Test data is made up. Something real found in a file: don't commit, tell him.
- Never ask for a key or password in the chat. He types them himself.

## Promises of the app, never bent

- Nothing leaves the PC unless he puts it in a folder himself. Nothing watches in the background until it is switched on.
- Every number can be traced to the file and row it came from. An amount that can't be read is refused, never guessed.
- Emails ask before anything is added. Files are read only by the separate `lt-parse` process.
- Information, never advice to buy or sell. Tax is Canada only.
- Short text, calm colours, a page shows only once it has data. The phone app has its own screens.

## Checks, once, when the change is done

| Changed | Run |
| --- | --- |
| Only text | nothing |
| Rust | `cargo test -p <crate>` for the crate you changed. `cargo test --workspace` only when he asks |
| `desktop/src` or `mobile/src` | `npx tsc --noEmit -p .` in that folder |

`desktop/public/ask/` is built from MindBot, never edited by hand (`MINDBOT-PIN.txt`). A MindBot bug is fixed in MindBot.
The first build takes about 30 minutes (OpenSSL): start it once, don't clean `target`.

## Git

Work goes to `main`, author Adeeb. One commit per finished piece. Tags, releases and signing are his.

## Before you end

Rewrite `HANDOVER.md` so that it is true now: replace lines, no diary, under 90 lines. No second handover, plan or report file.
