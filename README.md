# Moss Client

Native **Rust Launcher + Fabric Sodium Stack + Multi-Version Client Mod** yang dioptimalkan untuk **Windows, AMD Ryzen 3 5300U (4C/8T, 15W), Radeon Vega 6, dan RAM 12 GB**.

## Status Saat Ini — Fase 1–4

- `crates/launcher-platform` — Layout `%APPDATA%\MossClient\`, enkripsi token Windows **DPAPI**, query RAM (`GlobalMemoryStatusEx`), deteksi runtime Java, deteksi driver GPU AMD via Windows Registry (`gpu.rs`), Win32 process wait (`win_wait.rs`), dan spawn proses `javaw.exe` dengan redaksi log token.
- `crates/launcher-core` — Auth Microsoft resmi wajib (**OAuth 2.0 Device Code → XBL → XSTS → Minecraft Services** + *hard entitlement gate* + silent refresh), parser manifest Mojang & Fabric Meta API (`java_major` dinamis), downloader paralel streaming **SHA-1 / SHA-512**, verifikasi **Ed25519** atas *canonical JSON*, delta sync `mods/` (`.moss-managed.json`), injektor preset write-once `vega6-default`, dan JVM builder **G1GC 4-core**.
- `crates/manifest-tool` — Builder & signer Ed25519 (`keygen`, `build`, `verify`) dari Modrinth API v2 (`modernfix-mvus` + auto-resolve `fabric-api` & `cloth-config` + opt-in `iris`/`c2me-fabric` + opsional `--local-client-mod-dir`).
- `crates/launcher-watchdog` — Binary pure-`std` Win32 ultra-kecil (`0.18 MB`) pemantau exit code `javaw.exe` & peringkas *crash-report*.
- `crates/launcher-ui` (`moss-launcher`) — Antarmuka native dark minimalist (`iced 0.14`, default `tiny-skia`, `~28 MB` Working Set RAM, opsional `gpu-wgpu`), token tema tersentralisasi (`theme.rs`), komponen reusable (`components/`), *close-on-launch* penuh.
- `crates/launcher-cli` (`moss-cli`) — CLI wrapper untuk `auth`, `versions`, `sync`, dan `launch`.
- `presets/vega6-default/` — Template preset awal Ryzen 3 5300U / Vega 6.
- `client-mod/` — Mod Fabric multi-versi berbasis **Stonecutter `0.10.1`** (`1.21.11` Java 21 Mojmap via `net.fabricmc.fabric-loom-remap` & `26.3` Java 25 unobfuscated via `net.fabricmc.fabric-loom`), modul lazy `ClientModule`, HUD native `GuiGraphics`/`GuiGraphicsExtractor` (ter-batch **ImmediatelyFast**): `FPS`, `Ping`, `Coords`, `Keystrokes`, `ArmorStatus`, `ToggleSprint`, `Zoom` (interpolasi halus via Mixin minimal), `ConfigStore` JSON, dan menu pengaturan `Right Shift`.

## Menjalankan & Build

```powershell
# GUI Launcher (default tiny-skia)
cargo run --release -p launcher-ui

# Rust tests & lint
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build Client Mod (Gradle + Stonecutter)
cd client-mod
.\gradlew.bat :1.21.11:build :26.3:build
```

*(Jangan pernah menyimpan token, `.env`, `*.dpapi`, atau private key `*.ed25519` ke Git.)*
