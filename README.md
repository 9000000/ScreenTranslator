# Screen Translator (Rust)

Lightweight cross-platform (Windows & Linux) screen capture, OCR, and translation tool rewritten in **Rust** (`egui`/`eframe` + **Tesseract 5** + **13 native async HTTP API/LLM translators**).

## Features

- **Ultra-lightweight**: Runs quietly in the system tray (~25 MB idle Working Set, 0% idle CPU, ~8.4 MB release binary) — no Qt, no Chromium/WebView.
- **OCR**: Tesseract 5.5+ & Leptonica 1.87+ runtime via C-API FFI with pure-Rust image preprocessing (`image`/`imageproc`: grayscale, DPI upscale, Otsu dark-background auto-invert, unsharp mask, binarization) and auto-language scoring.
- **Spell Correction**: User substitutions + pure-Rust Hunspell dictionary support (`spellbook`).
- **13 Built-in API / LLM Translators**:
  - Free HTTP (no API key): `google_api`
  - Local LLM (no API key): `ollama_api`
  - Official & LLM APIs: `deepl_api`, `gemini_api`, `claude_api`, `openai_api`, `deepseek_api`, `groq_api`, `openrouter_api`, `perplexity_api`, `togetherai_api`, `xai_api`, `github_api` (Azure AI Foundry)
- **Multi-monitor Overlay**: Smooth anti-flicker capture overlay, multi-region selection (`Ctrl` + drag), saved/locked areas, and instant `Esc` / right-click cancel.
- **CLI / Wayland IPC**: `screen-translator --capture | --repeat | --locked | --settings`.

## Workspace Layout

```text
crates/
├── st-core/        # Settings (TOML), LanguageCodes, Task, Geometry, Validator
├── st-ocr/         # Pure-Rust preprocessing + Tesseract 5 C-API FFI + LRU worker
├── st-correct/     # User substitutions + spellbook (.aff/.dic)
├── st-translate/   # 5 async HTTP adapters covering all 13 API/LLM providers
├── st-updater/     # updates.json manifest parser, downloader, zip extractor
├── st-platform/    # xcap, tray-icon, global-hotkey, clipboard, autostart, IPC
└── st-app/         # egui/eframe multi-viewport UI & app orchestrator
xtask/              # Build & Windows DLL bundling helper
```

## Build & Test

### Windows (MSYS2 UCRT64 + Rust)
```powershell
# Install Tesseract 5 + Leptonica in MSYS2 UCRT64:
# pacman -S mingw-w64-ucrt-x86_64-tesseract-ocr mingw-w64-ucrt-x86_64-leptonica mingw-w64-ucrt-x86_64-tesseract-data-eng mingw-w64-ucrt-x86_64-tesseract-data-vie

cargo test --workspace
cargo xtask dist-win
```

### Linux (Ubuntu/Debian)
```bash
sudo apt install libtesseract-dev libleptonica-dev tesseract-ocr-eng \
  libgtk-3-dev libayatana-appindicator3-dev libxdo-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libfontconfig1-dev

cargo test --workspace
cargo build --release -p st-app
```
