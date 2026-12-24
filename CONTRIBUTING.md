# Contributing

Bug reports, ideas and pull requests are welcome. For anything larger than a small fix, please open an issue first, so we can agree on the approach before you put time into it.

## Reporting a problem

Say what you did, what you expected and what you got. The kind of file matters most: scanned or exported, how many pages, how large. Issues are public, so do not attach private documents.

## Setting up

You need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org). On Windows, Rust also asks for the Visual Studio C++ build tools.

```bash
cd app
npx @tauri-apps/cli@2 build
```

The engine in `engine/` does not depend on Windows. You can work on it and test it on Linux or macOS.

## Tests

| What | How |
|---|---|
| Engine | `cargo test --release -p engine` |
| Window position on any set of screens | `rustc --edition 2021 --test app/src/place.rs -o place && ./place` |
| Interface, in Chromium with a fake bridge | `node app/ui-test.js OUTDIR` (needs Playwright, writes screenshots to OUTDIR) |
| The whole app on real Windows | `python app/robot.py path\to\dropsill.exe` |

The last one moves the mouse, drags files out of Explorer and checks the results on disk. It takes over the desktop while it runs and changes the theme and language, so use a virtual machine, or push to your fork and let the **App** workflow run it on GitHub's Windows machines.

## Style

- Code, comments and file names are in English.
- Every text in the interface exists in both languages, in `app/ui/texts.js` and, for the tray menu and file names, through `pick(english, indonesian)` in Rust.
- The original file is never changed or overwritten. Results get a new name.
- New dependencies need a license that fits MIT. That rules out Ghostscript and other AGPL code.

## After adding or updating a package

Run `python app/licenses.py` and commit the new `THIRD-PARTY-LICENSES.txt`. The installer includes it.
