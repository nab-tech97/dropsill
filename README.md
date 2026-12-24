# Widget File

Drag a PDF or image to the right edge of the screen, choose a level, take the result. Everything is processed on your own computer, without internet.

> Still in development. What works so far on Windows: compressing PDFs, compressing images, merging PDFs, splitting PDFs, turning images into a PDF and changing the image format. Images can be JPG, PNG, WebP or HEIC (iPhone photos).

## How to use it

1. Start dragging a PDF or image. A small tab appears at the right edge of the screen.
2. Move the file to the tab and drop it on one of the boxes:
   - **Smallest**, **Balanced** or **Sharpest**
   - **Size limit**, when the result has to stay under a certain size, for example 1 MB
3. Drag the result anywhere you like. The copy is also saved next to the original.

The original file is never changed. In a PDF only the images are made smaller, so text stays sharp and can still be copied.

To merge, drop your PDFs on the Merge box, drag the rows into the right order and click Merge. Links, bookmarks and form fields keep working. Digital signatures are no longer valid in the merged PDF.

To split, drop one PDF on the Split box, then click the pages you want or type them, for example 1-3, 8. You get one PDF with those pages, or one file per page in a new folder. The text and images of the other pages are left out of the copy, so it is safe to share.

To turn images into a PDF, drop them on the Make PDF box, drag them into the right order and click Make PDF. Pages are A4, or as large as the image when you switch A4 off. JPG and PNG images go in without losing quality.

To change the format, drop images on the Convert box and choose JPG, PNG or WebP. The new file has the full size of the original. HEIC photos can be read without installing anything, but not written.

For images, location and camera data stay out of the copy. When you compress them, photos stored as PNG or HEIC are saved as JPG. Logos, screenshots with text and transparent images stay PNG.

The app is in English. To use it in Indonesian, right-click the tray icon and choose Language, then Bahasa Indonesia.

## What is in this repo

| Folder | Content |
|---|---|
| `engine/` | The compression, merge, split, image to PDF and format engine (Rust), also usable on other systems |
| `app/` | The Windows app (Tauri) and its test robot |
| `experiments/` | Early experiments behind the design |

To build it yourself, install Rust and run `npx @tauri-apps/cli@2 build` in the `app` folder.

## License

MIT. Uses [qpdf](https://github.com/qpdf/qpdf) (Apache-2.0), the print color formula from [pdf.js](https://github.com/mozilla/pdf.js) (Apache-2.0), [Tauri](https://github.com/tauri-apps/tauri) (MIT/Apache-2.0), [libwebp](https://chromium.googlesource.com/webm/libwebp) (BSD-3-Clause), [hayro](https://github.com/LaurenzV/hayro) (MIT/Apache-2.0), [heifer](https://github.com/HarpeLm/Heifer) (MIT/Apache-2.0) and [oxipng](https://github.com/oxipng/oxipng) (MIT).

HEIC photos use HEVC compression, which may be covered by patents in some countries. The licenses above do not cover those.
