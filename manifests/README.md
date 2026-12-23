# Manifests Output Directory

Folder ini diperuntukkan bagi artefak manifest **publik** yang dihasilkan oleh `manifest-tool`:

- `versions-index.json` (daftar versi `1.21.11` – `26.3`, `java_major`, URL/path manifest masing-masing, signature Ed25519)
- `<mc_version>/manifest.json` (bundled Sodium stack per versi + hash SHA-512, signature Ed25519)

> **PENTING:** Jangan pernah menyimpan private key Ed25519 (`*.ed25519`, `signing-key*`, `keys/`) di dalam repository ini.

Contoh penggunaan:

```powershell
# 1. Buat keypair di LUAR repo
cargo run -p manifest-tool -- keygen --out-dir "$env:USERPROFILE\.moss-signing"

# 2. Generate & sign manifest untuk 1.21.11 dan 26.3
cargo run -p manifest-tool -- build `
  --out-dir .\manifests `
  --private-key "$env:USERPROFILE\.moss-signing\moss-manifest.ed25519" `
  --versions 1.21.11,26.3

# 3. Verifikasi integritas & signature Ed25519
cargo run -p manifest-tool -- verify `
  --manifest-dir .\manifests `
  --public-key "<base64-public-key>"
```
