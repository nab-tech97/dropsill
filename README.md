<p align="center"><img src="app/icons/icon.png" width="112" alt=""></p>

<h1 align="center">Dropsill</h1>

<p align="center">Shrink, merge, split and convert PDFs and images<br>by dragging them to the edge of your screen.</p>

<p align="center">
  <a href="../../actions/workflows/app.yml"><img src="../../actions/workflows/app.yml/badge.svg" alt="Test status"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-4A6BE0" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-4A6BE0" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-4A6BE0" alt="Built with Rust and Tauri">
</p>

<p align="center">
  <a href="../../releases/latest"><b>Download</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#how-to-use-it">How to use it</a> ·
  <a href="#questions">Questions</a> ·
  <a href="#build-it-yourself">Build</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center"><img src="docs/images/demo.webp" width="880" alt="A PDF is dragged from Explorer to a tab at the right edge of the screen, dropped on Balanced, and an 895 KB copy of the 8 MB file appears next to it"></p>

Dropsill stays out of sight until you start dragging a PDF or an image. Then a small tab grows out of the right edge of the screen. Drop the file on what you want done, and drag the result wherever it has to go.

- **Your files stay on your computer.** Nothing is uploaded, and it works without internet.
- **The original is never changed.** You always get a new copy next to it.
- **No window to manage.** The tab goes away when you drop the file somewhere else.
- **Free and open source**, without ads or accounts.

## Features

### Compress PDFs and images

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/pick-dark.webp"><img src="docs/images/pick-light.webp" width="340" align="right" alt="Panel with four boxes: Smallest, Balanced, Sharpest and Size limit, each with the expected size"></picture>

Pick **Smallest**, **Balanced** or **Sharpest**, and see the expected size before you choose.

Is there an upload limit to stay under? **Size limit** finds the best quality that fits, for example 1 MB. If text would become hard to read, you see a sample first and can choose a better size.

In a PDF only the images are made smaller. Text stays sharp and can still be selected and copied.

<br clear="both">

### Merge PDFs

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/merge-dark.webp"><img src="docs/images/merge-light.webp" width="340" align="right" alt="List of three PDFs that can be dragged into the right order"></picture>

Drop several PDFs at once, or add more to the open list. Drag the rows into the right order and click **Merge**.

Links, bookmarks and form fields keep working.

<br clear="both">

### Split PDFs

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/split-dark.webp"><img src="docs/images/split-light.webp" width="340" align="right" alt="Small pictures of the pages, with three pages picked"></picture>

Click the pages you want, or type them, for example `1-3, 8`. You get one PDF with those pages, or one file per page in a new folder.

The text and images of the other pages are left out of the copy, so it is safe to share.

<br clear="both">

### Turn images into a PDF

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/album-dark.webp"><img src="docs/images/album-light.webp" width="340" align="right" alt="List of five images with small previews and a switch for A4 pages"></picture>

One image per page, in the order you choose. Pages are A4, or exactly as large as each image when you switch **A4 pages** off.

JPG and PNG images go in without losing quality.

<br clear="both">

### Convert images

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/convert-dark.webp"><img src="docs/images/convert-light.webp" width="340" align="right" alt="Choice between JPG, PNG and WebP"></picture>

To **JPG**, **PNG** or **WebP**, one image or dozens at a time, at full size.

HEIC photos from an iPhone open without installing anything extra.

<br clear="both">

### What goes in and what comes out

| | PDF | JPG | PNG | WebP | HEIC |
|---|:-:|:-:|:-:|:-:|:-:|
| Compress | ✓ | ✓ | ✓ | ✓ | ✓, saved as JPG |
| Make PDF | | ✓ | ✓ | ✓ | ✓ |
| Convert from | | ✓ | ✓ | ✓ | ✓ |
| Convert to | | ✓ | ✓ | ✓ | |
| Merge and split | ✓ | | | | |

Location and camera data are left out of every image Dropsill makes. When you compress a photo stored as PNG, it is saved as JPG, because that is much smaller. Logos, screenshots with text and transparent images stay PNG.

## Install

1. Download **Dropsill_…_x64-setup.exe** from the [latest release](../../releases/latest) and open it.
2. Windows may show "Windows protected your PC", because the installer is not signed yet. Click **More info**, then **Run anyway**. The release page lists the SHA-256 checksum, so you can check the file first.
3. Drag a PDF or image in Explorer, and the tab appears.

| What | Details |
|---|---|
| **System** | Windows 10 or 11, 64-bit |
| **Installer** | About 6.5 MB, no administrator rights needed |
| **Also needed** | Microsoft WebView2. Windows 11 has it, and the installer downloads it if it is missing |
| **When idle** | About 120 MB of memory and no noticeable processor use |

A Mac version is planned. The part that does the work already runs on other systems, the tab at the screen edge does not.

## How to use it

1. Start dragging a PDF or image in Explorer. The tab appears at the right edge of the screen.
2. Move the file onto the tab. It opens into a panel.
3. Drop the file on a box.
4. Drag the result out of the panel to a folder, an email or a website. It is also saved next to the original.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/desktop-dark.webp"><img src="docs/images/desktop-light.webp" width="880" alt="Windows desktop with a PDF being dragged and the Dropsill tab at the right edge"></picture>

Good to know:

- Press <kbd>Esc</kbd> while dragging to send the tab away.
- Click the tray icon to open the panel without dragging, and right-click it for **Choose files**, **Start with Windows**, **Language** and **Quit**.
- The app is in English. For Indonesian, right-click the tray icon and choose **Language**, then **Bahasa Indonesia**.
- The panel follows the light or dark theme of Windows.

## Questions

<details><summary><b>Is anything sent over the internet?</b></summary><br>

Your files never are. All processing happens inside the app on your computer, and there are no accounts, no statistics and no update checks. See [Privacy](#privacy) for the one download the installer may make.

</details>
<details><summary><b>Why does Windows warn me about the installer?</b></summary><br>

Windows warns about programs without a paid or sponsored signature, and about new files that few people have downloaded. The code is public, and the installer on the release page was built from it on GitHub's machines.

</details>
<details><summary><b>How do I update or remove it?</b></summary><br>

Dropsill does not check for updates. To update, install the newer version over the old one. To remove it, open **Settings**, **Apps**, **Installed apps** in Windows and uninstall Dropsill. Your files stay where they are.

</details>
<details><summary><b>Where do the results go?</b></summary><br>

Next to the original, with a name such as `Report balanced.pdf`. If that folder is read-only, they go to Downloads. An existing file is never overwritten.

</details>
<details><summary><b>Why does a PDF hardly get smaller?</b></summary><br>

Dropsill makes the images in a PDF smaller. A PDF with only text and fonts is usually as small as it gets already, and the panel tells you so instead of making a pointless copy.

</details>
<details><summary><b>Why is my JPG or PNG larger than the HEIC photo?</b></summary><br>

HEIC stores photos more compactly than JPG, and PNG keeps every detail. Choose WebP, or use one of the compress boxes, if size matters.

</details>
<details><summary><b>Can it open a PDF with a password?</b></summary><br>

No. Remove the password in your PDF app first. Animated images are not supported either.

</details>
<details><summary><b>What happens to digital signatures?</b></summary><br>

A signature covers the exact file that was signed, so it is no longer valid in a compressed, merged or split copy. The panel warns you, and the signed original stays as it is.

</details>
<details><summary><b>The tab does not appear. What can I check?</b></summary><br>

See if the icon is in the tray, possibly behind the small arrow. The tab only appears for PDF, JPG, PNG, WebP and HEIC files. Windows keeps programs that run as administrator apart from normal ones, so dragging out of those will probably not work.

</details>

## Limits you should know about

- Tested on Windows Server 2022 and 2025, which share their core with Windows 10 and 11. The home editions have not been tested yet.
- Not tested yet with two real monitors.
- Digital signatures of PDFs become invalid in every copy.
- HEIC can be read, but not written.

## Build it yourself

You need [Rust](https://rustup.rs) with the Visual Studio C++ build tools, and [Node.js](https://nodejs.org).

```bash
git clone https://github.com/nab-tech97/dropsill
cd dropsill/app
npx @tauri-apps/cli@2 build
```

The installer ends up in `target/release/bundle/nsis/`.

### What is in this repo

| Folder | Content |
|---|---|
| [`engine/`](engine) | Everything that touches the files: compress, merge, split, images to PDF, convert. Plain Rust, also usable on other systems |
| [`app/`](app) | The Windows app (Tauri) and its interface in HTML, CSS and JavaScript |
| [`experiments/`](experiments) | Early experiments behind the design |

### How it is tested

Every change to the app is installed on ten fresh Windows machines at GitHub. A robot drags real files out of Explorer, drops them on the boxes, and checks the results on disk: page counts, sizes, colors, and that the originals did not change. Two of the machines also process 60 photos of 12 megapixels in one go. [`app/robot.py`](app/robot.py) is the script, and the [Actions page](../../actions/workflows/app.yml) has the results.

## Privacy

Dropsill does not transfer any information to other computers. It has no accounts, statistics, crash reports or update checks.

The installer downloads Microsoft WebView2 from Microsoft if your computer does not have it yet. WebView2 shows the interface of the app and is covered by [Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement).

## Code signing policy

Releases are not signed yet. Until they are, compare the SHA-256 checksum of your download with the one on the [release page](../../releases/latest).

- Every installer is built from the public code by [GitHub Actions](../../actions/workflows/app.yml), and the same file is tested there before it is released.
- Committer, reviewer and approver of releases: [@nab-tech97](https://github.com/nab-tech97). Changes from other people are reviewed before they are merged.

## Contributing

Reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to set things up and run the tests. Changes are listed in the [changelog](CHANGELOG.md).

## License and credits

[MIT](LICENSE). Dropsill builds on the projects below, and [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) has the full list:

| Project | Used for | License |
|---|---|---|
| [Tauri](https://github.com/tauri-apps/tauri) | The app window and installer | MIT / Apache-2.0 |
| [qpdf](https://github.com/qpdf/qpdf) | Reading and writing PDFs | Apache-2.0 |
| [hayro](https://github.com/LaurenzV/hayro) | Pictures of PDF pages | MIT / Apache-2.0 |
| [heifer](https://github.com/HarpeLm/Heifer) | Reading HEIC photos | MIT / Apache-2.0 |
| [libwebp](https://chromium.googlesource.com/webm/libwebp) | WebP images | BSD-3-Clause |
| [oxipng](https://github.com/oxipng/oxipng) | Smaller PNG files | MIT |
| [pdf.js](https://github.com/mozilla/pdf.js) | The formula for print colors | Apache-2.0 |

HEIC photos use HEVC compression, which may be covered by patents in some countries. The licenses above do not cover those.

The pictures on this page show Dropsill on Windows with sample files: *The Great Wave off Kanagawa* by Hokusai (public domain) and sample photos from [scikit-image](https://github.com/scikit-image/scikit-image) and [SciPy](https://github.com/scipy/dataset-face).
