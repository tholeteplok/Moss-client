# Moss Client

Native **Rust Launcher + Fabric Sodium Stack** yang dioptimalkan untuk **Windows, AMD Ryzen 3 5300U (4C/8T, 15W), Radeon Vega 6, dan RAM 12 GB**.

## Status Saat Ini — Fase 1, 2 & 3 Selesai

Struktur workspace saat ini:

- `crates/launcher-platform` — Layout `%APPDATA%\MossClient\`, enkripsi token Windows **DPAPI** (`CryptProtectData`), query RAM (`GlobalMemoryStatusEx`), deteksi runtime Java, deteksi driver GPU AMD via Windows Registry (`gpu.rs`), Win32 process wait (`win_wait.rs`), dan spawn proses `javaw.exe` dengan redaksi log token.
- `crates/launcher-core` — Auth Microsoft resmi wajib (**OAuth 2.0 Device Code → XBL → XSTS → Minecraft Services** + *hard entitlement gate* + silent refresh), parser manifest Mojang & Fabric Meta API (deteksi `java_major` dinamis), downloader paralel streaming **SHA-1 / SHA-512**, verifikasi tanda tangan **Ed25519** atas *canonical JSON*, delta sync `mods/` (`.moss-managed.json`), injektor preset write-once `vega6-default`, dan JVM builder **G1GC 4-core**.
- `crates/manifest-tool` — Builder & signer Ed25519 (`keygen`, `build`, `verify`) dari Modrinth API v2 (`modernfix-mvus` + auto-resolve `fabric-api` & `cloth-config` + opt-in `iris`/`c2me-fabric`).
- `crates/launcher-watchdog` — Binary pure-`std` Win32 ultra-kecil (`WaitForSingleObject`, 0% CPU polling) untuk memantau exit code `javaw.exe` dan meringkas *crash-report* terbaru.
- `crates/launcher-ui` (`moss-launcher`) — Antarmuka native dark minimalist (`iced 0.14`, default backend **`tiny-skia`**, feature opsional `gpu-wgpu`), token tema tersentralisasi (`theme.rs`), komponen reusable (`components/`), *close-on-launch* penuh, dan peringatan lembut driver AMD lawas.
- `crates/launcher-cli` (`moss-cli`) — CLI wrapper untuk `auth`, `versions`, `sync`, dan `launch`.
- `presets/vega6-default/` — Template preset awal untuk Ryzen 3 5300U / Vega 6 (`options.txt`, `sodium-options.json`, `immediatelyfast.json`).

Dokumentasi arsitektur & desain lengkap tersedia di [`docs/`](docs/).

## Menjalankan Aplikasi

```powershell
# GUI Launcher (default tiny-skia, hemat RAM & stabil di driver AMD lama)
cargo run --release -p launcher-ui

# Opsional A/B benchmark backend GPU (wgpu)
cargo run --release -p launcher-ui --features gpu-wgpu

# CLI Launcher
cargo run -p launcher-cli -- versions list
cargo run -p launcher-cli -- sync --mc-version 26.3 --manifest-dir .\manifests --public-key "<pubkey>"

# Build & Sign Manifest (simpan private key di LUAR repo Git)
cargo run -p manifest-tool -- keygen --out-dir "$env:USERPROFILE\.moss-signing"
cargo run -p manifest-tool -- build --out-dir .\manifests --private-key "$env:USERPROFILE\.moss-signing\moss-manifest.ed25519" --versions 1.21.11,26.3
cargo run -p manifest-tool -- verify --manifest-dir .\manifests --public-key "<pubkey>"
```

*(Opsional: letakkan gambar splash per versi di `%APPDATA%\MossClient\assets\splashes\<ver>.jpg` atau `assets/splashes/<ver>.jpg`. Jika tidak ada, UI memakai fallback gradient obsidian ringan. Jangan pernah menyimpan token, `.env`, `*.dpapi`, atau private key `*.ed25519` ke Git.)*

## Pengujian

```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Roadmap Berikutnya

- **Fase 4:** `client-mod` multi-versi via Stonecutter (HUD native `DrawContext`).
