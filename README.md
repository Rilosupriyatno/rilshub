<div align="center">

<img src="assets/icon.png" alt="RilsHub" width="128">

# RilsHub

**Aplikasi GitHub ringan untuk Mac dengan banyak akun: setiap repo otomatis memakai akun dan email yang benar.**

![Rust](https://img.shields.io/badge/dibangun_dengan-Rust-informational?logo=rust&color=orange) ![Lisensi](https://img.shields.io/badge/license-MIT-blue) ![Commit terakhir](https://img.shields.io/github/last-commit/Rilosupriyatno/rilshub)

</div>

---

## Daftar Isi

- [Teknologi](#teknologi)
- [Prasyarat](#prasyarat)
- [Memulai](#memulai)
- [Penggunaan](#penggunaan)
- [Pengujian](#pengujian)
- [Struktur Proyek](#struktur-proyek)
- [Kontribusi](#kontribusi)
- [Lisensi](#lisensi)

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

Pasang dependensi dan build:

```sh
cargo install --path .
```

## Penggunaan

```sh
ghm
```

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
