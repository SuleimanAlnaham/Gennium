# Microsoft Store listing

## Before uploading

1. Partner Center > Apps and games > New product > MSIX or PWA app. Reserve the name.
2. Open Product identity and copy these into `store/identity.json`:
   - Package/Identity/Name -> `Name`
   - Package/Identity/Publisher -> `Publisher`
   - Package/Properties/PublisherDisplayName -> `PublisherDisplayName`
   - the reserved name -> `DisplayName`
3. Run `.\build-msix.ps1` and upload `dist\Gennium-<version>.msix`.

## Fields

- Category: Utilities & tools
- Privacy policy: https://github.com/mubaroqadb/Gennium#privacy
- Website: https://github.com/mubaroqadb/Gennium
- Support: https://github.com/mubaroqadb/Gennium/issues
- Price: Free
- Screenshots: to be taken from a build of this version

## Reason for runFullTrust

Gennium is a native Win32 desktop browser written in Rust. It draws its own window, uses WebView2 to display web pages, and saves downloads where the user chooses.

## Short description

A light and safe web browser, written in Rust, with a meter for the CO₂ of your browsing.

## Description

Gennium is a free, open-source browser under a sky of its own. It opens fast, blocks ads from the first page on, and shows what your browsing costs: the memory of your computer and the CO₂ of the data you load. You do not need an account, and Gennium does not report what you do.

LIGHT
- The program itself is about 4 MB
- Tabs you leave alone go to sleep, and you decide how much memory Gennium may use
- A meter in the toolbar shows the memory in use; one click puts the other tabs to sleep

SAFE
- Ads and trackers are blocked from the start
- Sites open over HTTPS first, and without encryption only when you agree
- Microsoft Defender SmartScreen warns about dangerous sites and downloads. It sends data to Microsoft for that, and you can switch it off
- Encrypted DNS: Google, Cloudflare, Quad9, AdGuard, OpenDNS, CleanBrowsing, or a server of your own
- A Meteor tab closes itself after 5 to 60 minutes and takes its history and cookies with it

AWARE OF ITS FOOTPRINT
- See how many grams of CO₂ the data of today and of the last 30 days stands for

COMPLETE
- Extensions from the Chrome Web Store
- Reader view, a translator for pages and selected text, and video in a small window
- Downloads with real speed, time left, pause, and resume
- Tab groups, vertical tabs, and profiles
- Import of bookmarks, history, and passwords from other browsers

YOURS
- 12 themes, 6 wallpapers, and a light, dark, and black mode
- A start page whose planet glows as more memory is in use
- 23 languages, also from right to left

Web pages are displayed by Microsoft WebView2.

## Deskripsi singkat (Indonesia)

Peramban web yang ringan dan aman, ditulis dengan Rust, dengan pengukur CO₂ dari penjelajahan Anda.

## Deskripsi (Indonesia)

Gennium adalah peramban gratis bersumber terbuka dengan langitnya sendiri. Gennium cepat dibuka, memblokir iklan sejak halaman pertama, dan memperlihatkan biaya penjelajahan Anda: memori komputer dan CO₂ dari data yang dimuat. Anda tidak memerlukan akun, dan Gennium tidak melaporkan kegiatan Anda.

RINGAN
- Programnya sendiri hanya sekitar 4 MB
- Tab yang ditinggalkan akan tidur, dan Anda menentukan batas memori yang boleh dipakai
- Pengukur di bilah alat menampilkan memori terpakai; satu klik menidurkan tab lain

AMAN
- Iklan dan pelacak diblokir sejak awal
- Situs dibuka lewat HTTPS lebih dulu, dan tanpa enkripsi hanya bila Anda setuju
- DNS terenkripsi: Google, Cloudflare, Quad9, AdGuard, OpenDNS, CleanBrowsing, atau server Anda sendiri
- Tab Meteor menutup sendiri setelah 5 sampai 60 menit beserta riwayat dan cookie-nya

SADAR JEJAK KARBON
- Lihat berapa gram CO₂ dari data hari ini dan 30 hari terakhir

LENGKAP
- Ekstensi dari Chrome Web Store
- Mode baca, penerjemah halaman dan teks pilihan, serta video di jendela kecil
- Unduhan dengan kecepatan asli, sisa waktu, jeda, dan lanjutkan
- Grup tab, tab vertikal, dan profil
- Impor bookmark, riwayat, dan kata sandi dari peramban lain

SESUAI SELERA
- 12 tema, 6 wallpaper, serta mode terang, gelap, dan hitam
- Halaman awal dengan planet yang makin menyala ketika memori terpakai bertambah
- 23 bahasa, termasuk yang ditulis dari kanan ke kiri

Halaman web ditampilkan oleh Microsoft WebView2.

## Search terms

browser, web browser, light browser, private browser, ad blocker, carbon footprint, rust
