<div align="center">

<img src="assets/icon.png" alt="RilsHub" width="128">

# RilsHub

**Satu komputer, banyak akun GitHub — tanpa salah akun, tanpa salah email.**

Aplikasi GitHub desktop yang ringan untuk macOS, Windows, dan Linux. RilsHub memilih akun yang benar untuk setiap repo secara otomatis, sehingga `git push` dari aplikasi, terminal, maupun agen AI selalu berhasil dan setiap commit tercatat atas nama yang tepat.

<a href="https://github.com/Rilosupriyatno/rilshub"><img alt="Rust" src="https://img.shields.io/badge/dibangun_dengan-Rust-informational?style=for-the-badge&logo=rust&logoColor=white"></a>
<a href="https://github.com/Rilosupriyatno/rilshub/releases/latest"><img alt="Download" src="https://img.shields.io/github/v/release/Rilosupriyatno/rilshub?style=for-the-badge&label=download&color=2ea44f"></a>
<a href="#instalasi"><img alt="Platform" src="https://img.shields.io/badge/platform-macOS_%7C_Windows_%7C_Linux-555555?style=for-the-badge"></a>
<a href="https://github.com/Rilosupriyatno/rilshub/actions"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Rilosupriyatno/rilshub/ci.yml?branch=main&style=for-the-badge&label=CI"></a>
<a href="#lisensi"><img alt="Lisensi" src="https://img.shields.io/badge/lisensi-MIT-blue?style=for-the-badge"></a>

**[Mengapa RilsHub](#mengapa-rilshub)** · **[Fitur](#fitur)** · **[Download](#download)** · **[Instalasi](#instalasi)** · **[Cara kerja](#cara-kerja)** · **[Agen AI](#untuk-agen-ai-dan-terminal)** · **[CLI](#perintah-cli)** · **[FAQ](#pemecahan-masalah)**

</div>

---

## Mengapa RilsHub

Git hanya mengenal **satu** kredensial GitHub per komputer. Begitu Anda punya dua akun — misalnya akun pribadi dan akun kerja — masalahnya muncul:

- `git push` ke repo akun kedua ditolak dengan *"Permission denied"* atau *"Repository not found"*.
- Commit tercatat dengan email akun yang salah, sehingga tidak tertaut ke profil yang benar.
- Agen AI (Claude Code, Codex, dan sejenisnya) gagal push karena tidak tahu harus memakai akun mana — dan berganti akun dengan `gh auth switch` justru merusak pekerjaan yang sedang berjalan di repo lain.
- GitHub Desktop menyelesaikan sebagian masalah ini, tetapi ukurannya ratusan megabita dan tetap hanya mengenal satu akun aktif.

RilsHub menyelesaikannya di tingkat git itu sendiri: **akun ditentukan oleh pemilik repo**, bukan oleh akun yang "sedang aktif". Semua akun aktif bersamaan, setiap saat.

## Fitur

### Banyak akun, otomatis

| | |
| --- | --- |
| **Akun per pemilik repo** | Repo `akun-a/proyek` selalu memakai akun A, repo `akun-b/proyek` selalu akun B — tanpa berpindah akun. |
| **Email commit yang benar** | Nama dan email commit diatur otomatis per akun. Riwayat commit menandai ✓/✗ setiap commit yang emailnya tidak sesuai. |
| **Organisasi & pengecualian** | Ikat sebuah organisasi atau repo tertentu ke akun pilihan Anda. |
| **Login dari jendela aplikasi** | Tambah akun lewat kode perangkat GitHub; token disimpan oleh GitHub CLI di keychain sistem, bukan oleh RilsHub. |
| **Izin dipandu** | Jika GitHub menolak push karena izin kurang (misalnya `workflow` untuk GitHub Actions), RilsHub menjelaskan sebabnya dan menyediakan tombol untuk memberikannya. |

### Pekerjaan git sehari-hari

| | |
| --- | --- |
| **Perubahan & commit** | Lihat file yang berubah, diff berwarna, centang file yang masuk commit. |
| **Push, pull, fetch** | Dengan hitungan commit ↑ ke GitHub dan ↓ dari GitHub. |
| **Branch** | Lihat, buat, pindah, dan merge. Konflik dilaporkan per file, dengan tombol untuk membatalkan merge. |
| **Clone** | Pilih akun, telusuri repo publik maupun privat milik akun itu, lalu clone. |
| **Publish proyek baru** | Folder yang belum pernah di-push: pilih akun, publik atau privat, dan RilsHub membuat repo, README profesional, lalu push. |
| **Pull request** | Buat PR dari branch aktif ke branch utama, buka daftar PR, atau buka repo di GitHub untuk issue, review, dan Actions. |

### Riwayat yang bisa diperiksa

| | |
| --- | --- |
| **Aktivitas** | Tampilan utama: setiap kali git meminta kredensial — repo apa, akun mana, mengapa akun itu, dan apakah berhasil. Dari aplikasi, terminal, maupun agen AI. |
| **Riwayat commit** | Per repo dan per branch, lengkap dengan pemeriksaan email. |
| **Pemeriksaan kesehatan** | `ghm doctor` dan tab Repo memeriksa akun, pengaturan git, serta setiap repo di folder kerja Anda. |

### Pembuat README tanpa AI

Saat mem-publish proyek baru, RilsHub membaca manifes proyek (`Cargo.toml`, `package.json`, `go.mod`, `pyproject.toml`, `pubspec.yaml`) dan menyusun README lengkap — logo, badge, fitur, prasyarat, cara memasang per sistem operasi, daftar perintah, struktur proyek, dan lisensi. Sepenuhnya lokal dan deterministik; hasilnya bisa disunting sebelum di-push. Repo yang sudah ada tidak pernah diubah.

### Ringan

Satu program Rust berukuran sekitar **5 MB**, tanpa runtime, tanpa layanan latar belakang. Antarmuka memakai [egui](https://github.com/emilk/egui), sehingga tampilannya sama di ketiga sistem operasi.

## Download

Unduh versi terbaru, langsung pakai — tidak perlu Rust atau membangun dari sumber.

| Sistem | Unduh | Cara memasang |
| --- | --- | --- |
| **macOS** (Apple Silicon & Intel) | [RilsHub-macos-universal.zip](https://github.com/Rilosupriyatno/rilshub/releases/latest/download/RilsHub-macos-universal.zip) | Ekstrak, seret `RilsHub.app` ke folder **Applications**. |
| **Windows** (64-bit) | [RilsHub-windows-x86_64.zip](https://github.com/Rilosupriyatno/rilshub/releases/latest/download/RilsHub-windows-x86_64.zip) | Ekstrak, lalu klik dua kali `RilsHub.exe`. |
| **Linux** (x86_64) | [RilsHub-linux-x86_64.tar.gz](https://github.com/Rilosupriyatno/rilshub/releases/latest/download/RilsHub-linux-x86_64.tar.gz) | `tar xzf RilsHub-linux-x86_64.tar.gz && ./RilsHub/ghm` |

Semua versi ada di halaman [Releases](https://github.com/Rilosupriyatno/rilshub/releases).

> **Pertama kali dibuka di macOS:** aplikasi belum ditandatangani Apple, jadi macOS akan memblokirnya. Klik kanan `RilsHub.app` → **Open** → **Open**, atau jalankan `xattr -cr /Applications/RilsHub.app` sekali.
>
> **Windows:** jika muncul SmartScreen, klik **More info** → **Run anyway**.

Tetap butuh [Git](https://git-scm.com) dan [GitHub CLI](https://cli.github.com) (`gh`) terpasang. Setelah itu lanjut ke [Langkah pertama](#langkah-pertama).

## Instalasi

Lebih suka membangun sendiri dari sumber? Ikuti langkah di bawah.

### Prasyarat

| Kebutuhan | Keterangan |
| --- | --- |
| [Git](https://git-scm.com) | Versi 2.36 atau lebih baru (untuk `includeIf hasconfig`). |
| [GitHub CLI](https://cli.github.com) (`gh`) | Dipakai untuk login dan menyimpan token secara aman. |
| [Rust](https://rustup.rs) | Toolchain stabil terbaru (edition 2024), hanya untuk membangun dari sumber. |

### Pasang

```sh
git clone https://github.com/Rilosupriyatno/rilshub.git
cd rilshub
```

| Sistem | Perintah | Hasil |
| --- | --- | --- |
| **macOS** | `sh scripts/install-macos.sh` | `RilsHub.app` di folder Applications, lengkap dengan ikon |
| **Windows** | `powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1` | Pintasan RilsHub di Start menu |
| **Linux** | `sh scripts/install-linux.sh` | Entri RilsHub di menu aplikasi |

Di Linux, antarmuka membutuhkan pustaka `libxkbcommon-x11` dan OpenGL/Mesa yang biasanya sudah tersedia di desktop. Untuk membangun di Debian/Ubuntu: `sudo apt install build-essential pkg-config libxkbcommon-dev libgl1-mesa-dev libx11-dev libwayland-dev`.

Menjalankan ulang skrip yang sama akan memperbarui RilsHub ke versi terbaru.

### Langkah pertama

1. Buka RilsHub, masuk ke tab **Akun**, lalu klik **Tambah akun** untuk setiap akun GitHub Anda.
2. Isi email commit untuk masing-masing akun.
3. Selesai. Tab **Repo** menampilkan semua repo di folder kerja Anda beserta akunnya.

Pengaturan git lama dicadangkan otomatis dan bisa dikembalikan kapan saja dengan `ghm uninstall`.

## Cara kerja

```
git push ──▶ git meminta kredensial ──▶ ghm credential
                                           │
                     baca pemilik repo dari URL (akun-b/proyek)
                                           │
                 pilih akun: ikatan repo ▸ ikatan organisasi ▸ pemilik
                                           │
                 ambil token akun itu dari GitHub CLI (keychain)
                                           │
                        kembalikan ke git, catat di Aktivitas
```

- **Kredensial:** RilsHub mendaftarkan dirinya sebagai *credential helper* git khusus untuk `github.com`. Setiap kali git butuh kredensial, RilsHub membaca pemilik repo dari URL dan memberikan token akun yang sesuai. Token tidak pernah ditulis ke disk oleh RilsHub.
- **Identitas commit:** untuk setiap akun dibuat aturan `includeIf hasconfig:remote.*.url` sehingga git otomatis memakai nama dan email akun itu di repo-repo miliknya.
- **Data lokal:** pengaturan di `~/.config/ghm/config.toml`, catatan aktivitas di `~/.local/state/ghm/activity.jsonl`. Tidak ada telemetri dan tidak ada server pihak ketiga — RilsHub hanya berbicara dengan GitHub.

## Untuk agen AI dan terminal

Karena pemilihan akun terjadi di dalam git, **tidak ada yang perlu diubah** pada cara kerja agen AI atau skrip Anda:

```sh
git clone https://github.com/akun-b/proyek.git   # memakai akun B
git push                                          # tetap akun B
```

Untuk perintah GitHub CLI, gunakan `ghm gh` agar akunnya ikut dipilih otomatis:

```sh
ghm gh pr create --fill                         # di dalam repo: akun pemilik repo
ghm gh --as akun-b repo create proyek --private # di luar repo: sebutkan akunnya
```

Tambahkan petunjuk singkat ini ke instruksi agen Anda (misalnya `CLAUDE.md` atau `AGENTS.md`):

```md
- git push/pull/clone: pakai git biasa — ghm memilih akun per pemilik repo. Jangan `gh auth switch`.
- Perintah gh: `ghm gh …` di dalam repo, atau `ghm gh --as <akun> …` di luar repo.
- Periksa dengan `ghm doctor`.
```

## Perintah CLI

Aplikasi desktop dan CLI adalah program yang sama. `ghm` tanpa argumen membuka jendela RilsHub.

| Perintah | Fungsi |
| --- | --- |
| `ghm` / `ghm gui` | Buka jendela RilsHub |
| `ghm setup` | Pasang RilsHub ke git (pengaturan lama dicadangkan) dan impor akun dari `gh` |
| `ghm uninstall` | Kembalikan pengaturan git seperti sebelum RilsHub |
| `ghm accounts` | Daftar akun |
| `ghm login` / `ghm logout` | Tambah atau hapus akun |
| `ghm bind <akun>` | Ikat repo ini (atau `owner/repo` sebelum clone) ke akun tertentu |
| `ghm bind-org <pemilik> <akun>` | Ikat seluruh organisasi ke akun |
| `ghm fix` | Perbaiki nama/email commit repo ini sesuai akunnya |
| `ghm doctor` | Periksa akun, pengaturan git, dan semua repo |
| `ghm gh …` | Jalankan `gh` dengan akun repo ini (atau `--as <akun>`) |

## Pemecahan masalah

<details>
<summary><b>git berkata "tidak tahu akun untuk repo ini"</b></summary>

Pemilik repo bukan salah satu akun Anda (misalnya repo organisasi). Ikat repo itu ke akun yang punya akses: `ghm bind <akun>` di dalam folder repo, atau `ghm bind-org <organisasi> <akun>` untuk seluruh organisasi. Bisa juga lewat tab Repo.
</details>

<details>
<summary><b>Push ditolak: "without `workflow` scope"</b></summary>

Commit Anda mengubah file di `.github/workflows`, dan token akun belum punya izin `workflow`. Klik tombol **Beri izin workflow** yang muncul di tab Repo, lalu push lagi.
</details>

<details>
<summary><b>Riwayat commit menampilkan ✗</b></summary>

Commit itu dibuat dengan email yang bukan email akun pemilik repo. Commit berikutnya akan otomatis benar; jalankan `ghm fix` di repo itu jika pengaturannya pernah diubah manual. Commit lama tidak diubah.
</details>

<details>
<summary><b>Bagaimana cara berhenti memakai RilsHub?</b></summary>

Jalankan `ghm uninstall`. Pengaturan credential helper git dikembalikan seperti semula; akun di GitHub CLI tidak tersentuh.
</details>

## Pengembangan

```sh
cargo test             # seluruh tes, termasuk tes yang menjalankan git sungguhan
cargo run              # jalankan RilsHub dari sumber
cargo run --example readme_preview <folder>   # pratinjau README buatan mesin
```

CI menjalankan tes dan build rilis di macOS, Windows, dan Linux untuk setiap push.

| Folder | Isi |
| --- | --- |
| `src/` | Kode sumber: credential helper, pemilihan akun, operasi git, pembuat README |
| `src/gui/` | Antarmuka desktop (Aktivitas, Repo, Akun, dialog clone & publish) |
| `scripts/` | Skrip instalasi per sistem operasi |
| `assets/` | Ikon aplikasi dan skrip pembuatnya |
| `docs/` | Dokumen desain dan rencana implementasi |

Kontribusi diterima: fork repo ini, buat branch, lalu buka pull request. Untuk perubahan besar, buka diskusi lebih dulu.

## Lisensi

Dirilis di bawah [lisensi MIT](LICENSE). © 2026 Rilo Supriyatno.
