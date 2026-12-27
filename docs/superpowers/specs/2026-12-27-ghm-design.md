# ghm — multi-akun GitHub untuk Mac (desain)

Tanggal: 2026-12-27

## Maksud dan alasan

Pemilik punya 2 akun GitHub dengan isi berbeda (saat ini terlihat: `iomedia212000-web`
yang login di `gh`, dan `Rilosupriyatno` pemilik repo di `~/Development`). Mac hanya
terhubung ke satu akun, jadi agent AI gagal push/pull ke repo akun lain. GitHub Desktop
terlalu besar untuk storage yang kecil.

Tujuan: setiap repo otomatis memakai akun yang benar tanpa perlu switch, dan pemilik
bisa memeriksa lewat aplikasi kecil bahwa semuanya benar, termasuk riwayatnya.

## Goals

- Git (dipanggil oleh manusia atau agent AI) memakai token akun yang tepat per repo, otomatis.
- Satu biner Rust `ghm` (CLI + GUI), target ukuran ≤ 10 MB.
- GUI untuk memeriksa: status akun, status repo, **riwayat aktivitas akun (tampilan utama)**,
  dan riwayat commit per repo.
- `ghm doctor` di CLI memberi pemeriksaan yang sama dalam bentuk teks, agar agent bisa memverifikasi sendiri.

## Non-goals

- Tidak menggantikan GitHub Desktop: tidak ada staging, commit, diff, merge, atau PR dari GUI.
- Tidak mendukung GitHub Enterprise atau host selain github.com.
- Tidak ada dukungan Windows/Linux.

## Anti-goals (gagal walaupun "jalan")

- Token tersimpan di file teks biasa. Token **harus** ada di macOS Keychain.
- Diam-diam memakai akun yang salah. Kalau tidak yakin akun mana, git harus **gagal**
  dengan pesan jelas, bukan menebak.
- Proses yang berjalan terus di belakang layar.
- Ukuran besar (Electron/Tauri+webview tidak dipakai).

## Kondisi sekarang (hasil cek 2026-12-27)

- `git config --global`: `credential.https://github.com.helper = !gh auth git-credential`.
- Identitas commit global: `Rilo Supriyatno <rilobahtiar21@gmail.com>`.
- Remote repo memakai HTTPS (`https://github.com/Rilosupriyatno/...`). Tidak ada kunci SSH untuk GitHub.
- Rust/cargo 1.92 terpasang.

## Pendekatan yang dipertimbangkan

- **A. CLI saja** (`ghm doctor` sebagai pemeriksa). Paling kecil, tapi tidak ada tampilan.
- **B. CLI + ikon menu bar.** Status hijau/merah. Harus berjalan terus.
- **C. CLI + jendela aplikasi kecil (egui).** **Dipilih oleh pemilik.** Alasannya: pemilik
  ingin memeriksa sendiri, termasuk riwayat, dan itu butuh tampilan yang lebih dari ikon.

Pilihan mekanisme (keputusan Claude): credential helper git untuk HTTPS, karena remote
sudah HTTPS dan cara ini tidak perlu mengubah repo. SSH host-alias tidak dipakai.

## Desain

### Akun
- (Keputusan Claude setelah builder check) Token **tidak** dikelola sendiri oleh ghm.
  `ghm login` menjalankan `gh auth login` (gh sudah mendukung banyak akun dan menyimpan
  token di Keychain), lalu ghm mengambil token per akun lewat `gh auth token --user <akun>`.
  Alasannya: tidak perlu mendaftarkan OAuth App sendiri, dan tidak ada dialog izin Keychain
  baru setiap kali biner ghm dibangun ulang. Agent yang berjalan headless tidak bisa
  mengklik dialog seperti itu.
- Metadata akun (username, nama, email commit) disimpan di `~/.config/ghm/config.toml`.
- Email commit per akun (keputusan pemilik): email asli.
  - `Rilosupriyatno` → `rilobahtiar21@gmail.com`
  - `iomedia212000-web` → `iomedia212000@gmail.com`
  (Dikonfirmasi pemilik. Email Rilosupriyatno juga terbukti dari riwayat commit.)

### Temuan masalah nyata (2026-12-27), dijadikan kasus uji penerimaan
- Hanya `iomedia212000-web` yang login di `gh`. Kredensial `Rilosupriyatno` (id 45519950)
  ada di macOS Keychain sebagai internet-password `github.com`, bukan di gh.
  → `ghm setup` mendeteksi ini dan meminta pemilik menjalankan `gh auth login` untuk akun
  yang belum ada di gh. Login tetap dilakukan pemilik, bukan otomatis.
- Commit terbaru di repo `iomedia212000-web` memakai `rilobahtiar21@gmail.com` (karena hanya
  ada email global), sehingga di GitHub tercatat sebagai Rilosupriyatno.
  → Setelah `ghm setup`, commit baru di repo iomedia212000-web harus memakai
  `iomedia212000@gmail.com`. Tab riwayat commit dan `ghm doctor` harus menandai commit lama
  tersebut sebagai tidak cocok. Commit lama tidak ditulis ulang, karena itu non-goal:
  menulis ulang riwayat yang sudah di-push itu berisiko.

### Perintah `gh` per repo (keputusan pemilik: ya)
`ghm gh <args…>` menjalankan `gh` dengan `GH_TOKEN` milik akun repo di folder saat ini,
memakai aturan pemilihan akun yang sama. Kalau akun tidak diketahui, perintah gagal dengan
pesan jelas. Setiap pemanggilan dicatat ke riwayat aktivitas dengan jenis `gh <subcommand>`.
Di luar repo, `ghm gh --as <akun> …` memilih akun secara eksplisit, misalnya untuk `gh repo create`.
Agent diarahkan memakai `ghm gh` (catatan di CLAUDE.md global pemilik dibuat saat instalasi,
dengan izin pemilik).
- `ghm logout <akun>`, `ghm accounts`.

### Pemilihan akun per repo (inti)
`ghm` didaftarkan sebagai credential helper untuk `https://github.com` (menggantikan
helper `gh`; konfigurasi lama dicadangkan supaya `ghm uninstall` bisa mengembalikannya).
Git perlu `credential.useHttpPath=true` supaya helper tahu path repo.

Saat git meminta kredensial, urutannya:
1. Ada binding manual untuk repo ini (`ghm bind <akun>`, disimpan di config per
   `owner/repo`)? Pakai itu.
2. Owner di URL sama dengan username salah satu akun? Pakai akun itu.
3. Owner adalah organisasi: pakai akun yang terdaftar untuk organisasi itu (`ghm bind-org`).
4. Selain itu: **gagal** dengan pesan `ghm: tidak tahu akun untuk owner/repo — jalankan ghm bind <akun>`.

Operasi `store`/`erase` dari git: `erase` (token ditolak) dicatat ke riwayat sebagai gagal.
Token tidak dihapus otomatis.

### Identitas commit
(Keputusan Claude) Otomatis: `ghm setup` menambahkan aturan `includeIf "hasconfig:remote.*.url:https://github.com/<owner>/**"`
di gitconfig global yang menunjuk ke file identitas per akun. Dengan begitu, clone baru oleh agent
langsung memakai identitas yang benar. `ghm uninstall` menghapus aturan itu.
`ghm fix` tetap ada untuk repo dengan binding manual atau organisasi.
`ghm doctor` melaporkan repo yang identitasnya tidak cocok.

### Riwayat aktivitas (log)
Setiap panggilan helper menulis satu baris ke `~/.local/state/ghm/activity.jsonl`:
waktu, repo (owner/repo), akun yang dipilih, alasan pemilihan (binding/owner/org/gagal),
dan hasil (`get` lalu diterima/ditolak lewat `store`/`erase`). (Keputusan Claude) Jenis operasi
(push/fetch/clone) dibaca dari argumen proses induk git (`git-remote-https` → `git push …`).
Kalau tidak terbaca, dicatat sebagai "akses". Log hanya mencakup Mac ini. Log dirotasi kalau
lebih dari 5 MB, dan isinya tidak pernah berisi token. Kalau log gagal ditulis (mis. sandbox),
kredensial tetap diberikan dan peringatan dicetak ke stderr. Git tidak boleh gagal hanya karena log.

### `ghm doctor`
- Tiap akun: token ada di Keychain, valid (`GET /user`), scope mencakup `repo`.
- Tiap repo yang ditemukan (scan folder yang dikonfigurasi, default `~/Development`, sampai kedalaman 3):
  akun yang akan dipakai, punya akses push (`GET /repos/{o}/{r}` → `permissions.push`),
  identitas commit cocok.
- Konfigurasi git global: helper `ghm` aktif dan `useHttpPath` menyala.
- Exit code ≠ 0 kalau ada masalah, supaya agent bisa memakainya.

### GUI (`ghm` tanpa argumen, atau `ghm gui`)
Satu jendela egui/eframe dengan tiga tab:
1. **Aktivitas** (tampilan awal): tabel riwayat dari `activity.jsonl`, terbaru di atas,
   baris gagal berwarna merah, bisa difilter per akun/repo. Dimuat ulang tiap beberapa detik
   selama jendela terbuka.
2. **Repo**: daftar repo + akun + status doctor (✓/✗ dengan alasan). Tombol "Perbaiki identitas"
   (= `ghm fix`) dan "Ikat ke akun…" (= `ghm bind`). Klik repo untuk membuka **riwayat commit**
   (`git log` 100 terakhir), dengan setiap commit ditandai cocok/tidak cocok antara email author
   dan email akun repo.
3. **Akun**: daftar akun + status token, tombol tambah (login) dan hapus.

GUI hanya membaca/menulis lewat logika yang sama dengan CLI (satu crate, modul bersama).
Tidak ada proses yang tetap berjalan setelah jendela ditutup.

### Instalasi
`cargo install --path .` lalu `ghm setup` (memasang helper ke git global, mencadangkan konfigurasi lama).
`ghm uninstall` mengembalikan konfigurasi lama. Bundel `.app` opsional (cargo-bundle) supaya bisa dibuka dari Launchpad.

## Diserahkan ke builder

Pilihan crate (mis. `keyring`, `reqwest`/`ureq`, `eframe`, `clap`, `serde`), struktur modul,
format detail config, tata letak visual GUI, interval refresh, cara test (unit test logika
pemilihan akun dan parsing protokol credential wajib ada).

## Tahap 2: fitur pokok GitHub (disetujui pemilik 2026-12-27)

Aplikasi (nama tampilan **RilsHub**, perintah tetap `ghm`) tidak lagi hanya memeriksa, tapi juga mengerjakan.
Bagian ini: clone, perubahan + commit, push/pull/fetch, branch. Menyusul: publish proyek baru
(pilih akun + publik/privat, README mandiri tanpa AI, hanya untuk repo baru), pull request, URL handler.

- Semua operasi memanggil **git CLI** (bukan libgit2): ukuran tetap kecil, dan login otomatis lewat
  credential helper ghm yang sudah ada. `GIT_TERMINAL_PROMPT=0` supaya git tidak pernah menunggu input.
- **Clone**: pilih akun → daftar repo milik/kolaborasi akun itu (GitHub API dengan token akun) → folder tujuan
  (default `~/Development/<nama>`). Folder yang sudah ada tidak ditimpa.
- **Perubahan**: daftar file berubah (staged / belum), centang untuk ikut commit, diff per file.
  Commit memakai identitas akun repo (sudah otomatis lewat includeIf). Pesan commit kosong ditolak.
- **Push/Pull/Fetch**: satu tombol masing-masing. Push branch tanpa upstream memakai `-u origin <branch>`.
  Pull memakai `--ff-only`; kalau tidak bisa fast-forward, tampilkan pesan dan jangan merge diam-diam.
- **Branch**: daftar lokal + remote dengan ↑/↓, buat, pindah, merge ke branch aktif. Pindah ditolak kalau ada
  perubahan yang belum di-commit. Merge yang konflik: tampilkan file yang konflik + tombol "Batalkan merge"
  (`git merge --abort`); penyelesaian konflik di editor.
- Anti-goal: tidak ada operasi yang menghapus kerja user tanpa konfirmasi (tidak ada reset --hard, force push,
  hapus branch di tahap ini).
