# Rincian Implementasi Tiap Fase: Rust Native Launcher + Fabric Sodium Stack

Dokumen ini menjabarkan **Roadmap 4 Fase** untuk membangun client Minecraft performa tinggi di atas arsitektur **Rust Native Launcher + Fabric Sodium Stack**, dengan target optimasi utama untuk **Windows, AMD Ryzen 3 5300U (4C/8T, 15W), Radeon Vega 6, dan RAM 12 GB**.

### Persyaratan Inti yang Dikunci Sejak Awal

1. **Dukungan Multi-Versi (`1.21.11` – `26.3`):** Seluruh versi dari `1.21.11` hingga `26.3` dapat diluncurkan secara normal dengan deteksi `java_major` dinamis sesuai kebutuhan masing-masing versi.
2. **Bundled Modlist Terpisah per Versi:** Setiap versi memiliki `manifest.json`, folder `mods/`, `config/`, dan `saves/` sendiri (bukan 1 file mod besar untuk semua versi), sementara aset Mojang, library, dan Java runtime tetap di-*share* di folder `shared/` agar hemat SSD.
3. **Wajib Akun Minecraft Resmi:** Login Microsoft resmi wajib berjalan penuh hingga verifikasi kepemilikan (*entitlement check*) tanpa mode *offline/cracked*.

---

## Fase 1 — MVP CLI Launcher (`launcher-core` + `launcher-platform`)

**Tujuan Utama:** Berhasil login menggunakan akun Microsoft resmi (dengan *hard entitlement check*), memilih versi target (`1.21.11` – `26.3`), mengunduh aset + Fabric Loader + Java runtime yang sesuai, dan meluncurkan `javaw.exe` langsung dari terminal.

### Cakupan Komponen

* **`launcher-core`:**
  * **Rantai Autentikasi Resmi Wajib:** **Microsoft OAuth 2.0 (PKCE / Device Code) → Xbox Live (`XBL`) → `XSTS` → Minecraft Services Token**.
  * **Hard Entitlement Check:** Wajib memanggil `/entitlements/mcstore` dan `/minecraft/profile`. Jika akun tidak memiliki lisensi Minecraft Java Edition / Game Pass aktif, proses launch ditolak secara tegas.
  * **Silent Token Refresh:** Memeriksa masa berlaku `access_token` sebelum launch dan memperbarui otomatis di belakang layar.
  * Parser manifest resmi Mojang (`version_manifest_v2.json` & client JSON) serta metadata **Fabric Loader** untuk parameter `--mc-version <ver>`.
  * Downloader paralel terbatas (`tokio::sync::Semaphore`, 8–12 koneksi) dengan verifikasi hash **SHA-1** secara *streaming*.
  * Builder argumen JVM (`classpath`, *natives extraction*, `mainClass`, `--uuid`, `--accessToken`, `--userType msa`).
* **`launcher-platform`:**
  * Penyimpanan `refresh_token` terenkripsi menggunakan **Windows Credential Manager / DPAPI** (tanpa plaintext di disk).
  * Utilitas pembaca RAM sistem (`GlobalMemoryStatusEx`) untuk perhitungan memori awal.
  * Pembuatan struktur direktori terisolasi di `%APPDATA%\MyClient\`:
    * `shared/` (`assets/`, `libraries/`, `runtimes/java-<major>/`)
    * `versions/<ver>/` (`mods/`, `config/`, `saves/`)

### Checklist Tugas

* \[ \] Inisialisasi workspace `Cargo.toml` dengan crate `launcher-core` dan `launcher-platform`.
* \[ \] Daftarkan aplikasi di Microsoft Entra ID (Azure App Registration) dan implementasikan rantai OAuth → XBL → XSTS → Minecraft Services.
* \[ \] Tambahkan *hard gate* `/entitlements/mcstore` & `/minecraft/profile` serta penyimpanan `refresh_token` via DPAPI/Credential Manager.
* \[ \] Implementasi downloader paralel + *retry* dan verifikasi SHA-1 streaming untuk aset & library.
* \[ \] Implementasi dukungan `--mc-version <ver>` dengan isolasi direktori `versions/<ver>/` dan pemilihan `java_major` otomatis.
* \[ \] Uji jalankan minimal 2 versi berbeda (misalnya `1.21.11` dan `26.3`) dari CLI hingga masuk ke menu utama dan bisa join server *online-mode*.

### Kriteria Selesai (Definition of Done)

* Akun Microsoft tanpa lisensi resmi Minecraft Java Edition ditolak dengan pesan error yang jelas.
* Token login tersimpan aman di Windows Credential Manager dan otomatis *silent refresh* saat sesi kedaluwarsa.
* Versi berbeda di rentang `1.21.11` – `26.3` dapat diluncurkan normal tanpa mencampur folder `mods/` atau `saves/`.

---

## Fase 2 — Pipeline Multi-Versi, Sodium Stack & Preset (`manifest-tool`)

**Tujuan Utama:** Mengotomatiskan perakitan *bundled modlist* terpisah untuk setiap versi (`1.21.11` – `26.3`), penandatanganan manifest kriptografis, injeksi preset **Vega 6**, serta pengamanan alokasi RAM otomatis.

### Cakupan Komponen

* **`manifest-tool` (CLI Builder):**
  * Menghasilkan **`versions-index.json`** (daftar versi tersedia dari `1.21.11` – `26.3`, `java_major`, dan URL manifest masing-masing).
  * Menghasilkan **`manifest.json` terpisah per versi** berisi daftar *bundled mod* khusus versi tersebut, hash **SHA-512**, ukuran file, dan tautan resmi (Mojang / CDN Modrinth).
  * Menandatangani `versions-index.json` dan tiap manifest versi menggunakan kunci privat **Ed25519**.
* **`launcher-core` (Sinkronisasi & Guardrail):**
  * Validasi tanda tangan **Ed25519** menggunakan *public key* yang ditanam di binary launcher.
  * *Delta sync* khusus versi yang dipilih: hanya mengunduh atau memperbarui `.jar` yang berubah di `versions/<ver>/mods/`.
  * Integrasi fungsi `compute_safe_memory` (mengunci default **4 GB** untuk RAM 12 GB agar sisa ruang Windows + VRAM iGPU \~2 GB tetap aman).
  * Injektor preset `vega6-default` per versi yang hanya menulis file ketika belum ada atau ketika flag migrasi belum tercatat.
* **Bundel Mod Inti per Versi (Tuned untuk 5300U / Vega 6):**
  * `Sodium`, `ImmediatelyFast`, `Lithium`, `FerriteCore`, `ModernFix`, `EntityCulling`, `MoreCulling`, `Dynamic FPS`, `Sodium Extra`, serta `client-mod-<ver>.jar` yang sesuai.
  * *Opt-in (nonaktif default):* `Iris Shaders` dan `C2ME`.

### Checklist Tugas

* \[ \] Buat CLI `manifest-tool` untuk generate + sign `versions-index.json` dan `manifest.json` per versi dengan Ed25519.
* \[ \] Tambahkan verifikasi signature Ed25519 dan *delta sync* per versi di `launcher-core`.
* \[ \] Siapkan preset `vega6-default/` (`options.txt`, `sodium-options.json`, `immediatelyfast.json`) yang kompatibel lintas versi.
* \[ \] Implementasikan `compute_safe_memory` dan *default JVM flags* G1GC 4-core di builder argumen JVM.
* \[ \] Uji skenario *update*: ubah satu mod di manifest versi `26.3`, pastikan launcher hanya mengunduh file yang berubah tanpa menyentuh versi `1.21.11`.

### Kriteria Selesai (Definition of Done)

* Manifest yang dimodifikasi tanpa kunci privat Ed25519 otomatis ditolak launcher.
* Setiap versi memiliki *bundled modlist* sendiri yang terisolasi bersih dan terunduh otomatis saat versi dipilih.
* Preset `vega6-default` terpasang otomatis pada instalasi baru, tetapi tidak menimpa pengaturan manual pemain pada launch berikutnya.
* World uji terbuka mulus dengan heap aktual \~1,2–2,2 GB dari alokasi `-Xmx4G`.

---

## Fase 3 — UI Native Minimalis (`launcher-ui` + `launcher-watchdog`)

**Tujuan Utama:** Menghadirkan antarmuka desktop native yang ringan, mendukung pemilihan versi `1.21.11` – `26.3`, manajemen akun resmi, dan langsung melepas seluruh resource begitu game berjalan.

### Cakupan Komponen

* **`launcher-ui` (`iced`):**
  * Tampilan *dark minimalist*: kartu akun resmi (avatar + username + tombol login/switch/logout), **version selector (`1.21.11` – `26.3`)**, tombol **Play**, indikator progres sinkronisasi per versi, dan *log viewer* ringan.
  * Alur login Microsoft via browser sistem / Device Code yang menampilkan status verifikasi lisensi secara jelas.
  * Mode **Close-on-Launch**: segera menutup window dan keluar dari proses UI setelah `javaw.exe` terkonfirmasi aktif.
* **`launcher-watchdog` (Opsional, Super Ringan):**
  * Binary *headless* kecil (\~2–5 MB RAM) tanpa runtime `tokio` penuh.
  * Memantau *exit code* `javaw.exe`; jika terjadi crash, meringkas penyebab utama dari `versions/<ver>/crash-reports/` agar mudah dibaca pengguna.
* **`launcher-platform`:**
  * Pengecekan dasar versi driver OpenGL AMD dan peringatan lembut jika terdeteksi driver lawas.

### Checklist Tugas

* \[ \] Bangun layout utama `launcher-ui` dengan `iced` (tanpa WebView2/Electron/CEF).
* \[ \] Tambahkan *version selector* terhubung ke `versions-index.json` dan panel status akun Microsoft resmi.
* \[ \] Hubungkan state UI ke *event stream* dari `launcher-core` (progres download, status auth/entitlement, error).
* \[ \] Implementasikan mekanisme *close-on-launch* (pastikan tidak ada proses UI tersisa di Task Manager).
* \[ \] Buat `launcher-watchdog` untuk menangkap exit code non-zero dan merangkum log crash terbaru.
* \[ \] Ukur *cold-start time* dan *working set RAM* saat idle.

### Kriteria Selesai (Definition of Done)

* RAM `launcher-ui` saat terbuka berada di kisaran **\~25–55 MB** dan **\~0 MB** saat game berjalan (atau `< 5 MB` bila watchdog aktif).
* Waktu *cold-start* UI hingga frame pertama `< 1 detik`.
* Pengguna dapat berpindah versi (`1.21.11` – `26.3`) dan login/logout akun resmi langsung dari UI tanpa error.

---

## Fase 4 — Client Mod Multi-Versi (`client-mod` dengan Stonecutter)

**Tujuan Utama:** Menambahkan fitur esensial client PvP/SMP (HUD & *quality of life*) menggunakan satu codebase yang menghasilkan artefak `.jar` terpisah dan ramping untuk setiap versi (`client-mod-1.21.11.jar` hingga `client-mod-26.3.jar`) tanpa mengganggu *batching* **ImmediatelyFast**.

### Cakupan Komponen

* **Build System Multi-Versi (`Stonecutter`):**
  * Satu codebase utama di `client-mod/` dengan directive preprocessor ringan hanya pada bagian API Minecraft yang berubah antar versi.
  * Output build terpisah per versi (`client-mod-<ver>.jar`) untuk langsung dibundel oleh `manifest-tool` ke manifest versi masing-masing.
* **Struktur Modul Lazy (`ClientModule`):**
  * Setiap fitur hanya mendaftarkan listener event ketika statusnya `enabled = true`.
  * Modul yang nonaktif tidak melakukan alokasi memori atau kalkulasi per frame.
* **HUD Native Berbasis `DrawContext`:**
  * Menampilkan FPS, Ping, Keystrokes, Koordinat, dan ArmorStatus langsung lewat pipeline **Blaze3D / `DrawContext`** (tanpa Chromium/CEF atau *offscreen framebuffer*).
* **Modul QoL Awal:**
  * `ToggleSprint`, `Zoom` (interpolasi halus), dan layar pengaturan ringan untuk mengaktifkan/mematikan modul serta mengatur posisi HUD.
* **Config Store:**
  * Penyimpanan JSON sederhana dengan penomoran *schema version* untuk migrasi aman lintas versi.

### Checklist Tugas

* \[ \] Siapkan proyek Gradle Fabric + **Stonecutter** di folder `client-mod/` untuk target `1.21.11` hingga `26.3`.
* \[ \] Implementasikan interface `ClientModule`, manajer modul lazy, dan `ConfigStore` berbasis JSON.
* \[ \] Bangun renderer HUD (`FPS`, `Keystrokes`, `Coords`, `Ping`, `ArmorStatus`) menggunakan `DrawContext`.
* \[ \] Implementasikan modul `ToggleSprint` dan `Zoom` dengan mixin seminimal mungkin.
* \[ \] Integrasikan hasil build `client-mod-<ver>.jar` ke pipeline `manifest-tool` Fase 2.
* \[ \] Lakukan uji *frame time* sebelum dan sesudah semua modul HUD aktif di **Ryzen 3 5300U / Vega 6**.

### Kriteria Selesai (Definition of Done)

* Perintah build menghasilkan file `.jar` terpisah dan valid untuk setiap versi target (`1.21.11` – `26.3`), bukan 1 file besar.
* Seluruh elemen HUD ikut ter-batch oleh **ImmediatelyFast** tanpa penurunan FPS yang berarti.
* Tidak ada `org.lwjgl.opengl.GL*` liar atau *offscreen framebuffer* yang membebani iGPU Vega 6.
* Pengaturan modul tersimpan persisten antar sesi dan bisa diubah langsung di dalam game.

---

## Ringkasan Target Benchmark Evaluasi (Ryzen 3 5300U / Vega 6)

| Metrik | Target Akhir | Catatan Pengukuran |
| :--- | :--- | :--- |
| **RAM Launcher (Terbuka)** | \~25 – 55 MB | Task Manager / Process Explorer (Working Set) |
| **RAM Launcher (Saat Bermain)** | \~0 MB (exit) / `< 5 MB` (watchdog) | Pastikan proses UI sudah keluar sepenuhnya |
| **Cold-Start UI** | `< 1 detik` | Timestamp eksekusi binary hingga frame pertama |
| **Heap JVM In-Game (Idle)** | \~1,2 – 2,2 GB dari `-Xmx4G` | Layar debug F3 atau profiler `spark` |
| **Frame Time (1080p, 10 Chunks, Fast)** | \~120 – 170 Avg / \~75 – 105 1% Low FPS | Seed world uji tetap + CapFrameX |