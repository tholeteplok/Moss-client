# Moss Client

Native **Rust Launcher + Fabric Sodium Stack** yang dioptimalkan untuk **Windows, AMD Ryzen 3 5300U (4C/8T, 15W), Radeon Vega 6, dan RAM 12 GB**.

## Status Saat Ini — Fase 1 (MVP CLI Launcher)

Struktur workspace saat ini:

- `crates/launcher-platform` — Layout `%APPDATA%\MossClient\`, enkripsi token Windows **DPAPI** (`CryptProtectData`), query RAM (`GlobalMemoryStatusEx`), deteksi runtime Java, dan spawn proses `javaw.exe` dengan redaksi log token.
- `crates/launcher-core` — Rantai autentikasi Microsoft resmi wajib (**OAuth 2.0 Device Code → Xbox Live → XSTS → Minecraft Services** + *hard entitlement gate* `/entitlements/mcstore` & `/minecraft/profile` + silent refresh), parser manifest Mojang & Fabric Meta API (merge & dedup Maven, deteksi `java_major` dinamis), downloader paralel streaming SHA-1 (`Semaphore`), auto-install Eclipse Temurin JRE dari Adoptium API v3, ekstraksi natives terisolasi, dan JVM arg builder.
- `crates/launcher-cli` — CLI wrapper (`moss-cli`) untuk pengujian Fase 1.

Dokumentasi arsitektur & desain lengkap tersedia di [`docs/`](docs/).

## Penggunaan CLI (`moss-cli`)

### 1. Konfigurasi Microsoft Entra ID Client ID

Autentikasi resmi mewajibkan `client_id` Microsoft Entra ID (public native client) yang sudah di-whitelist untuk mengakses `api.minecraftservices.com`:

```powershell
$env:MOSS_MSA_CLIENT_ID = "<your-entra-client-id>"
```

*(Jangan pernah menyimpan token, `.env`, atau file `*.dpapi` ke Git.)*

### 2. Perintah Utama

```powershell
# Lihat daftar versi rilis didukung (1.21.11 – 26.3)
cargo run -p launcher-cli -- versions list

# Login akun Microsoft resmi (Device Code)
cargo run -p launcher-cli -- auth login

# Cek status akun tersimpan
cargo run -p launcher-cli -- auth status

# Luncurkan versi dengan Fabric Loader (auto-detect java_major: 21 untuk 1.21.11, 25 untuk 26.x)
cargo run -p launcher-cli -- launch --mc-version 1.21.11
cargo run -p launcher-cli -- launch --mc-version 26.3

# Opsional dev: fallback ke JDK lokal (C:\Program Files\Eclipse Adoptium\...)
cargo run -p launcher-cli -- launch --mc-version 26.3 --use-system-java
```

## Pengujian

```powershell
cargo test --workspace
```

## Roadmap Berikutnya

- **Fase 2:** `manifest-tool` (Ed25519 signing, `versions-index.json`, bundled Sodium stack per versi) + preset `vega6-default`.
- **Fase 3:** `launcher-ui` (`iced` dark minimalist, close-on-launch) + `launcher-watchdog`.
- **Fase 4:** `client-mod` multi-versi via Stonecutter (HUD native `DrawContext`).
