# ghm — banyak akun GitHub di satu Mac

`ghm` membuat git dan `gh` otomatis memakai akun GitHub yang benar untuk setiap repo,
mencatat setiap akses ke GitHub, dan menampilkan statusnya di jendela kecil (≈ 4,5 MB).

## Pasang

```sh
cargo install --path .
ghm setup        # pasang ghm ke git; pengaturan lama dicadangkan
ghm login        # untuk akun yang belum login di gh (diminta oleh setup)
ghm doctor       # pastikan semuanya ✓
```

`ghm uninstall` mengembalikan pengaturan git seperti sebelum ghm.

## Cara kerjanya

- git meminta password → `ghm` melihat pemilik repo (`github.com/<pemilik>/...`) → memakai token
  akun itu dari `gh`. Kalau akunnya tidak diketahui, git **gagal** dengan pesan, bukan menebak.
- Email commit otomatis sesuai akun pemilik repo (lewat `includeIf` di gitconfig global).
- Token tidak pernah disimpan oleh ghm; semuanya ada di Keychain lewat `gh`.

## Perintah

| Perintah | Fungsi |
|---|---|
| `ghm` / `ghm gui` | buka jendela (Aktivitas, Repo, Akun) |
| `ghm doctor` | periksa akun, pengaturan git, semua repo; exit 1 kalau ada masalah |
| `ghm gh <args>` | jalankan `gh` dengan akun repo di folder ini |
| `ghm gh --as <akun> <args>` | jalankan `gh` dengan akun tertentu (mis. `gh repo create`) |
| `ghm accounts` / `ghm login` / `ghm logout <akun>` | kelola akun |
| `ghm bind <akun>` | ikat repo di folder ini ke akun (repo organisasi, dll.) |
| `ghm bind-org <org> <akun>` | ikat semua repo organisasi ke akun |
| `ghm fix` | atur nama/email commit repo ini sesuai akunnya |

## Untuk agent AI

- Pakai `git` seperti biasa — akun dipilih otomatis.
- Untuk perintah `gh`, pakai `ghm gh …` (bukan `gh …` atau `gh auth switch`).
- Jalankan `ghm doctor` untuk memastikan semuanya benar.

## Berkas

- Pengaturan: `~/.config/ghm/config.toml` (akun, email, binding, folder yang dipindai)
- Riwayat: `~/.local/state/ghm/activity.jsonl` (dirotasi pada 5 MB, tanpa token)
