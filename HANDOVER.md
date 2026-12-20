# Handover: what is true now

Last rewritten 20 December 2026. The only handover and the only list of what is next. Rewrite it at the end of your session.

## In one minute

- Branch `main`, version 0.1.0. Last change to the app: 13 December 2026.
- The Windows app was built and tested as a release build that day with made-up data: setup, unlock, imports, every page, Ask.
- Ask runs on MindBot `df7b993` and answers money questions from the vault.
- Nothing of it is planned as started. What comes next is Adeeb's call.

## Next, only when he picks one

| What | State |
| --- | --- |
| Newer MindBot for Ask (`node ask/build.mjs <checkout>` in `desktop`) | MindBot has moved on since |
| Daily market report from ProjectONE, picked up by LifeThrift | idea, the ProjectONE side exists |
| Reading from Gmail | idea; saved emails work today |
| Phone app on GitHub Pages with Google Drive sign-in | idea |
| Notes, journal, health and meals | idea |

## Decided, don't ask again

- Uploads are the main way in. Automatic bank connection is parked.
- Phone and PC are two separate designs. Device sync stays switched off until it is rebuilt.
- Ask has no Academy tab, and its chat is cleared at every lock.

## Traps that cost time before

- Windows builds need Perl (Strawberry) for the vault's encryption.
- A release build stops without the real `lt-parse.exe`; debug builds and tests don't need it.
- `LNK4099` lines while linking are harmless.
