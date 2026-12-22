# Cetak Biru Arsitektur: Rust Native Launcher + Fabric Sodium Stack

Arsitektur ini dirancang khusus untuk karakter perangkat **Windows, AMD Ryzen 3 5300U (4C/8T, 15W), Radeon Vega 6, dan RAM 12 GB**.

Prinsip utamanya ada dua: **launcher melepas hampir seluruh resource begitu game berjalan**, dan **stack mod serta UI in-game meminimalkan *draw call* serta alokasi RAM** agar bandwidth memori DDR4 yang dibagi CPU dan Vega 6 tetap lega.

---

## 1. Gambaran Sistem & Struktur Monorepo

Sistem dibagi menjadi dua lapisan terpisah agar launcher tetap sangat ringan (tidak terikat JVM) dan mod in-game tetap fokus ke performa rendering:

* **Lapisan Launcher (Rust Workspace):** Menangani autentikasi Microsoft, sinkronisasi manifest, verifikasi hash, download paralel terbatas, injeksi preset Vega 6, dan orkestrasi proses `javaw.exe`.
* **Lapisan Runtime (Java 21 / Fabric 1.21.x):** Menjalankan **Sodium Stack** bersama satu mod inti (`client-mod`) berisi HUD ringan, preset config, dan optimasi UX tanpa Chromium/CEF.

```text
myclient/
├── Cargo.toml                  # Workspace root (Rust)
├── crates/
│   ├── launcher-core/          # Pure logic: auth, manifest, downloader, JVM builder
│   ├── launcher-platform/      # Integrasi Windows: DPAPI/Credential Manager, GPU check, process job
│   ├── launcher-ui/            # GUI native dark minimalist (iced) + mode close-on-launch
│   ├── launcher-watchdog/      # Binary opsional super kecil (~2-5 MB) pemantau crash & exit code
│   └── manifest-tool/          # CLI builder: hash SHA-1/SHA-512, pack delta, sign Ed25519
├── client-mod/                 # Proyek Gradle Fabric (Java 21)
│   ├── build.gradle
│   └── src/main/java/com/myclient/
│       ├── ClientEntry.java    # Entrypoint Fabric (lazy init)
│       ├── config/             # JSON config store + versi schema
│       ├── module/             # Interface ClientModule (ToggleSprint, Zoom, dll.)
│       ├── hud/                # Renderer native via DrawContext (ikut batching ImmediatelyFast)
│       ├── preset/             # Deteksi & apply preset awal tanpa menimpa setting user
│       └── mixin/              # Mixin minimal (hanya hook yang benar-benar dibutuhkan)
└── presets/
    └── vega6-default/          # options.txt, sodium-options.json, immediatelyfast.json
```

Pemisahan `launcher-core` dari `launcher-ui` membuat seluruh logika autentikasi dan downloader mudah diuji lewat `cargo test` atau dijalankan dari CLI sebelum menyentuh antarmuka grafis.

---

## 2. Arsitektur Rust Launcher

### Pembagian Crate & Tanggung Jawab

| Crate / Komponen | Tanggung Jawab | Pilihan Library Utama |
| :--- | :--- | :--- |
| **`launcher-core`** | OAuth MS ke Xbox ke Minecraft, parser manifest Mojang & Modrinth, downloader streaming, builder argumen JVM | `tokio`, `reqwest` (feature `rustls-tls`), `serde`, `sha1`, `sha2`, `ed25519-dalek` |
| **`launcher-platform`** | Simpan refresh token terenkripsi di Windows, cek RAM kosong & versi driver OpenGL AMD, kontrol lifecycle `javaw.exe` | `keyring` / `windows-sys` (DPAPI, Job Object, `GlobalMemoryStatusEx`) |
| **`launcher-ui`** | Tampilan dark minimalist, selector profil/preset, indikator progres download, log viewer ringan | `iced` (pure Rust, backend rendering ringan tanpa WebView2/Electron) |
| **`launcher-watchdog`** *(opsional)* | Berjalan terpisah sebagai proses *headless* saat UI ditutup untuk menangkap exit code & meringkas *crash-report* | `std` + parsing teks lokal tanpa runtime `tokio` penuh |

*(Catatan: Untuk versi dependency `Cargo.toml`, gunakan rilis stabil terbaru yang kompatibel saat `cargo add` dijalankan; pastikan memakai `rustls` agar build Windows tidak memerlukan OpenSSL eksternal).*

### Alur Eksekusi & Lifecycle (Anti-Overhead di 5300U)

1. **Cold Start:** Launcher membaca config lokal dan memeriksa ruang penyimpanan terpisah di `%APPDATA%\MyClient\` — folder `shared/` menyimpan aset Mojang, library, dan runtime **Eclipse Temurin Java 21**, sedangkan `instances/main/` menyimpan mod, config, dan *saves*.
2. **Validasi Manifest & Integritas:** Launcher mengunduh `manifest.json`, memvalidasi tanda tangan **Ed25519** menggunakan public key yang ditanam di binary, lalu membandingkan hash lokal secara *streaming* (tanpa membaca seluruh file `.jar` ke RAM).
3. **Download Paralel Terbatas:** File yang berubah diunduh memakai `tokio::sync::Semaphore` dengan batas sekitar **8 hingga 12 koneksi paralel** supaya I/O SSD laptop dan konsumsi RAM tidak melonjak.
4. **Hardware Guardrail & Spawn JVM:** Sebelum menjalankan `javaw.exe`, `launcher-platform` membaca total dan sisa RAM Windows lalu menghitung `-Xmx` aman otomatis (untuk RAM 12 GB, dikunci di sekitar **`4G`** agar Windows dan alokasi iGPU Vega 6 sekitar 2 GB tetap aman dari *pagefile stutter*).
5. **Pelepasan Resource (Close-on-Launch):** Begitu proses `javaw.exe` terkonfirmasi aktif, window `launcher-ui` dihancurkan dan prosesnya keluar sehingga konteks GPU Vega 6 dan RAM sekitar **25–50 MB** langsung dilepas penuh. Jika butuh pencatatan *crash*, `launcher-watchdog` mengambil alih dengan footprint kecil.

### Skema `manifest.json` untuk Distribusi Client

Gunakan manifest terstruktur seperti ini agar update modpack bersifat *delta* (hanya mengunduh file yang berubah):

```json
{
  "schema_version": 1,
  "channel": "stable",
  "minecraft_version": "1.21.x",
  "loader": {
    "type": "fabric",
    "version": "<pinned-fabric-loader-version>"
  },
  "runtime": {
    "java_major": 21,
    "distribution": "temurin"
  },
  "files": [
    {
      "path": "mods/sodium.jar",
      "url": "https://cdn.example.com/mods/sodium.jar",
      "sha512": "<hex-sha512>",
      "size": 0,
      "category": "core-perf",
      "required": true
    }
  ],
  "presets_version": 1,
  "signature_ed25519": "<base64-signature-over-canonical-json>"
}
```

### Contoh Aturan Clamping RAM di `launcher-core`

```rust
pub struct MemoryPlan {
    pub xms_mb: u64,
    pub xmx_mb: u64,
}

/// Menghitung batas heap aman dengan mempertimbangkan VRAM iGPU & RAM Windows.
pub fn compute_safe_memory(total_ram_mb: u64, available_ram_mb: u64, user_override_mb: Option<u64>) -> MemoryPlan {
    let default_mb = match total_ram_mb {
        0..=8192 => 3072,       // Laptop 8 GB: sisakan ruang untuk Windows + iGPU
        8193..=13312 => 4096,   // Laptop 12 GB (5300U): target optimal dengan FerriteCore
        _ => 6144,              // 16 GB+: aman hingga 6 GB untuk modpack berat
    };

    // Jangan mengalokasikan lebih dari ~65% RAM bebas saat game diluncurkan
    let safe_ceiling = ((available_ram_mb as f64) * 0.65) as u64;
    let chosen = user_override_mb.unwrap_or(default_mb)
        .min(safe_ceiling.max(2048))
        .clamp(2048, 8192);

    // Xms disamakan dengan Xmx (atau separuhnya jika ingin startup lebih hemat)
    MemoryPlan { xms_mb: chosen, xmx_mb: chosen }
}
```

*(Catatan: Untuk sistem keamanan token Microsoft, simpan `refresh_token` lewat Windows Credential Manager / DPAPI — jangan ditulis plaintext di `profiles.json`).*

---

## 3. Arsitektur Game Runtime & `client-mod`

### Stack Mod Inti (Tuned untuk Ryzen 3 5300U / Vega 6)

| Mod | Peran Arsitektural | Alasan Dipilih di 5300U / Vega 6 |
| :--- | :--- | :--- |
| **Sodium** | Engine rendering chunk OpenGL modern | Stabil di driver AMD Adrenalin terbaru, kompatibel penuh dengan ekosistem Fabric |
| **ImmediatelyFast** | *Batching* draw call teks, HUD, entitas, dan GUI | Sangat berdampak di Vega 6 yang sensitif terhadap overhead *draw call* dan bandwidth RAM |
| **Lithium** | Optimasi fisika, AI mob, dan logika *tick* | Mengurangi beban *single-thread* CPU 15W tanpa mengubah mekanik vanilla |
| **FerriteCore + ModernFix** | Penghematan memori objek & percepatan *startup* | Menjaga heap aktual di kisaran \~1,2–2,2 GB agar alokasi `-Xmx4G` sangat lega |
| **EntityCulling + MoreCulling** | Memotong render entitas/sisi blok tak terlihat | Mengurangi *overdraw* di iGPU Vega 6 saat di lobi atau area padat |
| **Dynamic FPS** | Menurunkan FPS ke 1–5 saat *minimize* atau *alt-tab* | Menahan suhu dan *thermal throttling* TDP 15W saat multitasking |
| **Sodium Extra** | Kontrol partikel, animasi, dan detail halus | Memungkinkan pemain mematikan animasi/kabut berat lewat preset sekali klik |

**Mod yang sengaja dibuat *opt-in* (tidak aktif default):**

* **Iris Shaders:** Tetap didukung secara arsitektural, tetapi dimatikan default karena sebagian besar shaderpack berat untuk Vega 6.
* **C2ME:** Tidak diaktifkan default pada profil 4C/8T karena thread *chunk generation* yang terlalu agresif dapat mengganggu *main render thread* saat terbang cepat.

### Desain Internal `client-mod` (Zero-Bloat)

* **Rendering HUD Ter-batch (Tanpa CEF / Framebuffer Tambahan):** Gambar seluruh elemen HUD minimalis (FPS, Ping, Keystrokes, Coordinates, ArmorStatus) menggunakan **`DrawContext` / Blaze3D native Minecraft** alih-alih menanamkan Chromium (CEF) atau offscreen framebuffer. Dengan cara ini, teks dan kotak HUD otomatis ikut ter-batch oleh **ImmediatelyFast** dengan hampir nol *context switch* OpenGL tambahan.
* **Arsitektur Modul Lazy:** Setiap fitur turunan `ClientModule` (misalnya `ToggleSprintModule`, `ZoomModule`, `HudFpsModule`) hanya mendaftarkan listener event ketika statusnya `enabled = true`. Modul yang nonaktif tidak mengalokasikan buffer per frame.
* **Injektor Preset Sekali Pakai:** Launcher atau `client-mod` menuliskan preset dasar (`options.txt`, `sodium-options.json`, `immediatelyfast.json`) **hanya ketika file belum ada atau flag migrasi belum tercatat**, supaya tuning manual pemain tidak tertimpa setiap kali update.
* **IPC Opsional:** Jika suatu saat kamu butuh status real-time atau ganti akun cepat tanpa menutup launcher, gunakan **Windows Named Pipe** (`\\.\pipe\myclient-ipc`) yang bersifat *event-driven* — hindari polling HTTP/WebSocket lokal terus-menerus.

### Konfigurasi JVM Default (Ryzen 3 5300U, 4 Core / 8 Thread)

```text
-Xms4G
-Xmx4G
-XX:+UseG1GC
-XX:+ParallelRefProcEnabled
-XX:MaxGCPauseMillis=50
-XX:+UnlockExperimentalVMOptions
-XX:+DisableExplicitGC
-XX:G1NewSizePercent=20
-XX:G1ReservePercent=20
-XX:G1HeapRegionSize=16M
-Dsodium.checks.issue2561=false
```

*(Catatan: Flag `-Dsodium.checks...` bersifat opsional tergantung versi Sodium; uji dulu sebelum diaktifkan default di launcher).*

### Preset Awal `vega6-default` yang Direkomendasikan

* `options.txt`: `renderDistance:10`, `simulationDistance:8`, `graphicsMode:0` (Fast), `particles:1` (Decreased), `entityShadows:false`, `maxFps:260` (atau sesuaikan refresh rate + batas nyaman termal), `vsync:false`.
* `sodium-options.json`: aktifkan *chunk memory allocator* optimal bawaan, *use_block_face_culling: true*, *use_entity_culling: true*, *cpu_render_ahead_limit: 2* atau `3` untuk menjaga *frame pacing* di iGPU Vega 6.

---

## 4. Roadmap Implementasi & Target Benchmark

Untuk menjaga cakupan tetap fokus dan cepat terlihat hasilnya di PC ini, kerjakan dalam 4 tahap berurutan:

1. **Fase 1 — MVP CLI Launcher (`launcher-core` + `launcher-platform`):** Autentikasi Microsoft OAuth + penyimpanan DPAPI, parser manifest Mojang & Fabric, download paralel dengan verifikasi SHA-1, lalu jalankan Minecraft 1.21.x + Java 21 langsung dari terminal.
2. **Fase 2 — Pipeline Sodium Stack & Preset (`manifest-tool`):** Bangun generator manifest Ed25519 + bundel otomatis stack mod inti + injeksi `vega6-default` + fungsi `compute_safe_memory`.
3. **Fase 3 — UI Native Minimalis (`launcher-ui`):** Rakit antarmuka dark minimalist dengan `iced`, indikator progres download, mode *close-on-launch*, serta integrasi `launcher-watchdog` untuk laporan *crash* yang mudah dibaca.
4. **Fase 4 — Client Mod (`client-mod`):** Implementasi modul inti (`ToggleSprint`, `Zoom`, `FPS/Keystrokes/Coords HUD` berbasis `DrawContext`) dan layar pengaturan ringan tanpa mengorbankan performa.

### Target Metrik Evaluasi di Ryzen 3 5300U / Vega 6

| Metrik Pengujian | Target Awal | Cara Mengukur |
| :--- | :--- | :--- |
| **RAM Launcher (Saat Terbuka)** | \~25 – 55 MB | Task Manager / Process Explorer (Working Set) |
| **RAM Launcher (Saat Bermain)** | \~0 MB (exit) atau kurang dari 5 MB (watchdog) | Cek tidak ada proses UI tersisa saat `javaw.exe` aktif |
| **Waktu Cold-Start UI** | kurang dari 1 detik | Timestamp dari eksekusi binary sampai frame pertama |
| **Heap JVM In-Game (Idle World)** | \~1,2 – 2,2 GB dari alokasi 4 GB | Debug screen F3 atau mod profiler `spark` |
| **Frame Time (1080p, 10 Chunks, Fast)** | \~120 – 170 Avg / \~75 – 105 1% Low FPS | Seed world uji tetap + CapFrameX / *frame-time log* |

*(Performa FPS dan RAM di atas adalah estimasi pada kondisi driver AMD Adrenalin terbaru dan background app minimal; jadikan benchmark baseline dari perangkat ini sebelum mengubah parameter tuning).*