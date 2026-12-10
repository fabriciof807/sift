# Sift

[![CI](https://github.com/fabriciof807/sift/actions/workflows/ci.yml/badge.svg)](https://github.com/fabriciof807/sift/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/fabriciof807/sift?display_name=tag)](https://github.com/fabriciof807/sift/releases)

**Messy folders in. Clear names out.**

Sift is a cross-platform desktop app that reads what is actually inside a folder of
downloads — photos, PDFs, text, office documents, music and video — then proposes a
clean filename and a sensible category for every file. You review and edit the whole
plan before a single byte moves.

It runs fully offline with local models (llama.cpp, LM Studio, Ollama) or with your own
OpenAI, Gemini or Mistral key. There is no account, no sync, and no telemetry.

![Sift review workspace](docs/screenshots/review-ai.png)

## Why it feels different

- **Content, not just extensions.** Vision models describe photos. PDF and document
  text is read. Audio and video tags are parsed. A 500 MB file is never loaded whole.
- **Every suggestion is editable.** Change the filename, retype the category, or skip
  the file. Press `⌘/Ctrl + Enter` to review the final paths.
- **Safe by construction.** Collisions become `name (2)`. Path traversal is stripped.
  Hidden files, symlinks and system folders are ignored. Every batch has an undo
  journal.
- **Fast where it matters.** Scanning is parallel and bounded, thumbnails are lazy,
  results stream in as each file finishes, and the table is virtualized for thousands
  of rows.
- **Privacy is the default.** Strict offline mode refuses any non-localhost endpoint.
  API keys are optional, kept locally with owner-only permissions, and can come from
  environment variables instead.
- **It remembers your taste.** Accepted batches become local few-shot examples and
  category priors. Undoing a batch also unlearns it.

## A tour

| Welcome | Review |
| --- | --- |
| ![Welcome](docs/screenshots/welcome.png) | ![Review](docs/screenshots/review.png) |

| Settings | Apply |
| --- | --- |
| ![Settings](docs/screenshots/settings.png) | ![Apply](docs/screenshots/apply.png) |

| Done | Undo |
| --- | --- |
| ![Done](docs/screenshots/done.png) | ![Undo](docs/screenshots/undo.png) |

## Quick start

### Prerequisites

- Node.js 20.19+ (or 22+) and npm
- Rust stable (recent) with Cargo
- Platform dependencies for Tauri 2:
  - **Linux:** `webkit2gtk-4.1`, `gtk3`, `librsvg2`, `patchelf` (package names vary by distro)
  - **macOS:** Xcode Command Line Tools
  - **Windows:** WebView2 (installed on modern Windows) and the MSVC build tools
- Optional: `ffprobe` / `ffmpeg` on `PATH` for video tags and video thumbnails

### Run it

```bash
npm install
npm run app:dev
```

Build a production app and installers:

```bash
npm run app:build
# artifacts land in src-tauri/target/release/bundle/
```

### Download

The Linux x86_64 release is a single executable:

**[Sift v0.1.0 — Linux x86_64](https://github.com/fabriciof807/sift/releases/latest)**

```bash
chmod +x sift-v0.1.0-linux-x86_64
./sift-v0.1.0-linux-x86_64
```

It needs WebKitGTK 4.1 and GTK 3. On Ubuntu/Debian:
`sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0`; on Arch:
`sudo pacman -S webkit2gtk-4.1 gtk3`. CI builds installers for Linux, macOS and
Windows from the same source.

Run the built binary against a folder directly:

```bash
sift /path/to/messy-downloads
# or: SIFT_OPEN_FOLDER=/path/to/folder sift
```

### Portable / test data

Settings live in the platform config directory (`~/.config/Sift` on Linux,
`~/Library/Application Support/Sift` on macOS, `%APPDATA%\Sift` on Windows). The memory
database and undo journals live in the data directory (`~/.local/share/Sift`,
`~/Library/Application Support/Sift`, `%LOCALAPPDATA%\Sift`). The app shows both paths
under **Settings → Privacy**. Set `SIFT_DATA_DIR` to put everything under one folder:

```bash
SIFT_DATA_DIR=/media/usb/sift-data ./sift
```

## Models

Open **Settings → Model** and pick a provider. Local servers need no key.

| Provider | Endpoint | Suggested model | Notes |
| --- | --- | --- | --- |
| Offline rules | — | built in | Zero setup. Uses tags, text, EXIF and color statistics. Cannot describe a photo. |
| Ollama | `http://127.0.0.1:11434` | `llava:7b`, `qwen2.5vl:7b`, `gemma3:4b` | `ollama pull <model>` first. Vision models accept images. |
| llama.cpp / LM Studio | `http://127.0.0.1:8080/v1` | the server's model id | Any OpenAI-compatible server. LM Studio usually listens on `:1234/v1`. |
| Mistral | `https://api.mistral.ai/v1` | `mistral-small-latest`, `pixtral-12b-2409` | Your key. Pixtral can see images. |
| OpenAI | `https://api.openai.com/v1` | `gpt-4o-mini` | Your key. Set vision on for image content. |
| Gemini | `https://generativelanguage.googleapis.com/v1beta` | `gemini-2.5-flash` | Your key. Supports images and long documents. |

### llama.cpp with vision

```bash
llama-server \
  -m SmolVLM2-500M-Video-Instruct-Q8_0.gguf \
  --mmproj mmproj-SmolVLM2-500M-Video-Instruct-Q8_0.gguf \
  --host 127.0.0.1 --port 8080 -c 8192
```

Then use base URL `http://127.0.0.1:8080/v1` and the model id printed by
`GET /v1/models`. On a CPU-only machine a 500M vision model takes roughly 20 seconds per
image; Sift streams results as they finish and lets you stop at any time.

### Keys

Keys entered in the UI are written to `settings.json` with `0600` permissions. For
stronger separation, leave the field empty and use an environment variable:

```bash
OPENAI_API_KEY=...  GEMINI_API_KEY=...  MISTRAL_API_KEY=...  sift
```

### Strict offline

On by default. It rejects cloud endpoints and even blocks the model-list refresh against
non-localhost URLs. Turn it off in **Settings → Privacy** only if you intend to send
excerpts or images to a cloud provider.

## How a file becomes a name

1. **Scan.** Walk the folder (max depth 8, hidden files and system folders skipped),
   detect type by extension and magic bytes, and read only bounded regions.
2. **Extract.**
   - Images: dimensions, EXIF date/camera/GPS, a 64×64 color palette, resized preview.
   - PDFs: per-page text, page count (malformed files are caught, never fatal).
   - Text/Markdown/HTML/RTF/CSV: UTF-8 and UTF-16 aware, up to 128 KB.
   - DOCX/ODT/PPTX/EPUB/XLSX: text extracted from the ZIP parts.
   - Audio: title, artist, album, year, genre, track, duration, cover art.
   - Video: ffprobe tags, duration, dimensions, codec; a frame is used for vision.
3. **Ask.** One compact JSON contract goes to the chosen provider with metadata, a
   bounded excerpt, and recent accepted decisions as hints. Vision models also receive a
   downscaled image. Prose answers from small vision models are kept and turned into a
   title rather than discarded.
4. **Normalize.** Categories are mapped onto a closed vocabulary, names are deaccented
   and slugified, unsafe characters are stripped, and Windows reserved names are
   avoided. Categories and names can still be edited in the preview.
5. **Review.** Suggestions stream into an editable table with confidence, evidence and
   a details drawer. Nothing touches disk.
6. **Apply.** Destinations are computed under the dropped folder, collisions are resolved,
   files are moved with a cross-device fallback, and a journal + SQLite batch record are
   written first. Undo restores every file (using `(2)` if the original name is occupied)
   and removes that batch's learned examples.

### Naming rules

- Photos and documents: 2–6 descriptive words, styled as `snake_case`, `kebab-case`,
  `Title Case` or `lowercase words`.
- Music: a template, default `{year}_{artist}_{album}_{title}`. Missing tags collapse
  cleanly; tags are never invented. Spaces inside a tag follow the selected style.
- Video: `year_title` when a year is known.
- Categories: Photos, Nature, Travel, People, Screenshots, Scans, Receipts, Finance,
  Contracts, Work, Notes, Career, Education, Books, Manuals, Music, Podcasts,
  Audiobooks, Videos, Clips, Other — plus any of your own.
- Optional year subfolders use EXIF or tag years, never guesses.

## Privacy

- No telemetry, analytics, crash uploads, accounts or update pings.
- No automatic network request happens at launch or while scanning. Only **Analyze**,
  **Test connection** and **Refresh models** contact a provider; local providers never
  leave the machine.
- File excerpts and images are only sent to the endpoint you configure. Sift has no
  server of its own.
- Settings, caches, learned choices and journals live in the local SQLite database and
  JSON files. `Settings → Memory` can forget all of it, and undo removes the batch's
  examples.
- The preview thumbnails are generated locally and kept in memory.

## Keyboard

| Shortcut | Action |
| --- | --- |
| `⌘/Ctrl + O` | Choose another folder |
| `⌘/Ctrl + Enter` | Open the final move confirmation |
| `⌘/Ctrl + Z` | Undo the last applied batch |
| `⌘/Ctrl + ,` | Open settings |
| `Esc` | Close a panel or dialog |

## Testing

```bash
npm test           # frontend helpers (naming parity, paths, formatting)
npm run typecheck  # strict TypeScript
cargo test         # Rust unit + integration tests
python3 scripts/make_fixtures.py   # regenerate the demo folder
```

The optional integration test at `src-tauri/tests/fixtures_smoke.rs` scans a generated
folder and asserts that PDF text, DOCX text, EXIF, audio tags and video metadata are
actually read. It skips cleanly if the fixtures have not been generated.

## Architecture

```
src/                     React 19 + TypeScript UI (no UI framework)
  components/            drop zone, virtualized review table, details, settings
src-tauri/src/
  scan.rs                parallel walking + bounded extraction
  extract/               image, PDF/Office, text, audio, video readers
  providers/             Ollama, OpenAI-compatible, Gemini, offline heuristic
  naming.rs              slugging, templates, collision-safe paths
  apply.rs               atomic-ish moves, collisions, undo
  memory.rs              SQLite decisions, analysis cache, journals
  commands.rs            IPC + streaming progress events
  config.rs              settings, presets, privacy validation
```

Data flow: `scan_folder` → `analyze_files` (events) → editable plan → `apply_changes`
→ journal + memory → `undo_last`.

## Known limits

- Legacy binary `.doc`/`.xls` files are not parsed; DOCX/ODT/PPTX/EPUB/XLSX are.
- HEIC/AVIF images are recognized but may not preview or decode on every platform
  (the model still receives metadata; add a converter if you need pixel content).
- Video tags and thumbnails require `ffprobe`/`ffmpeg`; without them Sift falls back to
  the filename and basic metadata.
- Local models are only as good as their instruction following. Sift recovers prose
  descriptions, repairs malformed JSON and flags low-confidence results, but you remain
  the reviewer.
- The category vocabulary is intentionally closed; add your own in Settings.

## License

MIT. See [LICENSE](LICENSE).
