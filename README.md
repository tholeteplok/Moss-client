# Moss Client

Native **Rust Launcher + Fabric Sodium Stack** yang dioptimalkan untuk **Windows, AMD Ryzen 3 5300U (4C/8T, 15W), Radeon Vega 6, dan RAM 12 GB**.

## Status Saat Ini — Fase 1 & Fase 2 Selesai

Struktur workspace saat ini:

- `crates/launcher-platform` — Layout `%APPDATA%\MossClient\`, enkripsi token Windows **DPAPI** (`CryptProtectData`), query RAM (`GlobalMemoryStatusEx`), deteksi runtime Java, dan spawn proses `javaw.exe` dengan redaksi log token.
- `crates/launcher-core` — Auth Microsoft resmi wajib (**OAuth 2.0 Device Code → XBL → XSTS → Minecraft Services** + *hard entitlement gate* + silent refresh), parser manifest Mojang & Fabric Meta API (deteksi `java_major` dinamis), downloader paralel streaming **SHA-1 / SHA-512**, verifikasi tanda tangan **Ed25519** atas *canonical JSON*, delta sync `mods/` (`.moss-managed.json`), injektor preset write-once `vega6-default`, dan JVM builder **G1GC 4-core**.
- `crates/manifest-tool` — Builder & signer Ed25519 (`keygen`, `build`, `verify`) yang mengambil **Sodium Stack** + *required transitive dependencies* (`fabric-api`, `cloth-config`) langsung dari Modrinth API v2 untuk `1.21.11` – `26.3` (memakai fork Fabric aktif **`modernfix-mvus`**).
- `crates/launcher-cli` — CLI wrapper (`moss-cli`) untuk `auth`, `versions`, `sync`, dan `launch`.
- `presets/vega6-default/` — Template preset awal untuk Ryzen 3 5300U / Vega 6 (`options.txt`, `sodium-options.json`, `immediatelyfast.json`).

Dokumentasi arsitektur & desain lengkap tersedia di [`docs/`](docs/).

## Penggunaan

### 1. Build & Sign Manifest (`manifest-tool`)

```powershell
# Buat keypair Ed25519 di LUAR repo Git
cargo run -p manifest-tool -- keygen --out-dir "$env:USERPROFILE\.moss-signing"

# Build & sign manifest terpisah per versi (default: 1.21.11 – 26.3)
cargo run -p manifest-tool -- build `
  --out-dir .\manifests `
  --private-key "$env:USERPROFILE\.moss-signing\moss-manifest.ed25519" `
  --versions 1.21.11,26.3

# Verifikasi tanda tangan Ed25519
cargo run -p manifest-tool -- verify `
  --manifest-dir .\manifests `
  --public-key "<base64-atau-hex-public-key>"
```

### 2. CLI Launcher (`moss-cli`)

```powershell
# Lihat daftar versi rilis didukung (1.21.11 – 26.3)
cargo run -p launcher-cli -- versions list

# Sync modpack & preset tanpa launch (uji Ed25519 + delta sync SHA-512)
cargo run -p launcher-cli -- sync `
  --mc-version 26.3 `
  --manifest-dir .\manifests `
  --public-key "<base64-atau-hex-public-key>"

# Konfigurasi Entra ID Client ID resmi untuk login & launch
$env:MOSS_MSA_CLIENT_ID = "<your-entra-client-id>"
cargo run -p launcher-cli -- auth login
cargo run -p launcher-cli -- launch --mc-version 26.3 --manifest-dir .\manifests --public-key "<public-key>"
```

*(Flag opsional: `--opt-in iris`, `--opt-in c2me-fabric`, `--use-system-java`, `--disable-sodium-check`, `--compact-object-headers`. Jangan pernah menyimpan token, `.env`, `*.dpapi`, atau private key `*.ed25519` ke Git.)*

## Pengujian

```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Roadmap Berikutnya

- **Fase 3:** `launcher-ui` (`iced` dark minimalist, close-on-launch) + `launcher-watchdog`.
- **Fase 4:** `client-mod` multi-versi via Stonecutter (HUD native `DrawContext`).
