<div align="center">

<img src="assets/icon.png" alt="RilsHub" width="128">

# RilsHub

**Aplikasi GitHub ringan untuk macOS, Windows, dan Linux dengan banyak akun: setiap repo otomatis memakai akun dan email yang benar.**

<a href="https://github.com/Rilosupriyatno/rilshub"><img alt="Rust" src="https://img.shields.io/badge/dibangun_dengan-Rust-informational?style=for-the-badge&logo=rust&logoColor=white"></a>
<a href="https://github.com/Rilosupriyatno/rilshub#memulai"><img alt="Platform" src="https://img.shields.io/badge/platform-macOS_%7C_Windows_%7C_Linux-555555?style=for-the-badge"></a>
<a href="https://github.com/Rilosupriyatno/rilshub/releases"><img alt="Versi" src="https://img.shields.io/badge/versi-0.1.0-2f6feb?style=for-the-badge"></a>
<a href="https://github.com/Rilosupriyatno/rilshub#lisensi"><img alt="Lisensi" src="https://img.shields.io/badge/lisensi-MIT-blue?style=for-the-badge"></a>
<a href="https://github.com/Rilosupriyatno/rilshub/commits"><img alt="Commit terakhir" src="https://img.shields.io/github/last-commit/Rilosupriyatno/rilshub?style=for-the-badge"></a>

**[Memulai](#memulai)** · **[Fitur](#fitur)** · **[Penggunaan](#penggunaan)** · **[Dokumentasi](#dokumentasi)** · **[Kontribusi](#kontribusi)** · **[Lisensi](#lisensi)**

</div>

---

> **Versi saat ini: 0.1.0.**

## Fitur

| Fitur | Keterangan |
| --- | --- |
| **Multi akun** | dua akun GitHub sekaligus, akun dipilih otomatis per pemilik repo |
| **Email commit otomatis** | setiap repo memakai nama dan email akun yang benar |
| **Commit & diff** | pilih file yang masuk commit, lihat diff berwarna |
| **Push, pull, fetch** | dengan hitungan commit ↑/↓ terhadap GitHub |
| **Branch** | lihat, buat, pindah, merge — konflik dilaporkan dengan tombol batalkan |
| **Clone** | daftar repo dari akun mana pun, publik maupun privat |
| **Publish proyek baru** | pilih akun, public atau private, README dibuat otomatis |
| **Riwayat** | aktivitas setiap push/pull dan riwayat commit per branch |
| **Ramah agen AI** | git dan gh biasa langsung memakai akun yang benar |
| **Ringan** | satu program Rust ±5 MB |

## Teknologi

- **Bahasa / platform:** Rust
- **Pustaka utama:** `anyhow`, `chrono`, `clap`, `dirs`, `eframe`, `serde`, `serde_json`, `toml`

## Prasyarat

- Rust (edition 2024) — pasang lewat [rustup](https://rustup.rs)
- Git

## Memulai

```sh
git clone https://github.com/Rilosupriyatno/rilshub.git
cd rilshub
```

Pasang sesuai sistem operasi:

**macOS**

```sh
sh scripts/install-macos.sh
```

**Windows**

```sh
powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1
```

**Linux**

```sh
sh scripts/install-linux.sh
```

## Penggunaan

```sh
ghm
```

<details>
<summary>Semua perintah</summary>

| Perintah | Keterangan |
| --- | --- |
| `ghm credential` | (dipanggil git) credential helper: get \| store \| erase |
| `ghm setup` | Pasang ghm ke git (cadangkan pengaturan lama) dan impor akun dari gh |
| `ghm uninstall` | Kembalikan pengaturan git seperti sebelum ghm |
| `ghm accounts` | Daftar akun |
| `ghm login` | Tambah akun lewat `gh auth login` |
| `ghm logout` | Hapus akun |
| `ghm bind` | Ikat repo ke akun (repo di folder ini, atau owner/repo sebelum clone) |
| `ghm bind-org` | Ikat organisasi ke akun |
| `ghm fix` | Atur nama/email commit repo ini sesuai akunnya |
| `ghm gui` | Buka jendela ghm (sama dengan tanpa argumen) |
| `ghm doctor` | Periksa akun, pengaturan git, dan semua repo |
| `ghm gh` | Jalankan gh dengan akun repo ini (atau --as <akun>) |

</details>

## Pengujian

```sh
cargo test
```

## Struktur Proyek

- `assets/` — aset (gambar, ikon, berkas statis)
- `docs/` — dokumentasi
- `examples/` — contoh penggunaan
- `scripts/` — skrip pembantu
- `src/` — kode sumber

## Dokumentasi

- [ghm Implementation Plan](docs/superpowers/plans/2026-12-27-ghm.md)
- [ghm — multi-akun GitHub untuk Mac (desain)](docs/superpowers/specs/2026-12-27-ghm-design.md)

## Kontribusi

Kontribusi sangat diterima:

1. Fork repo ini
2. Buat branch fitur: `git checkout -b fitur-baru`
3. Commit perubahan: `git commit -m "Tambah fitur baru"`
4. Push branch: `git push origin fitur-baru`
5. Buka pull request

## Lisensi

Dirilis di bawah lisensi **MIT**.

© 2026 Rilosupriyatno

<div align="center">

<a href="https://star-history.com/#Rilosupriyatno/rilshub&Date"><img alt="Riwayat bintang" src="https://api.star-history.com/svg?repos=Rilosupriyatno/rilshub&type=Date" width="600"></a>

**Kontributor**

<a href="https://github.com/Rilosupriyatno/rilshub/graphs/contributors"><img alt="Kontributor" src="https://contrib.rocks/image?repo=Rilosupriyatno/rilshub"></a>

</div>
