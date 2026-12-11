# M0 + M1 — İskelet ve Merhaba Dünya — Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** `uncle` CLI'ı kurmak ve tasarımdaki merhaba dünya programını LLVM, assembler, linker ya da libc kullanmadan, doğrudan x86-64 Linux ELF64'e derleyip çalıştırmak.

**Mimari:** Cargo workspace, dört crate:
- `erkin_syntax`: konum, teşhis, lexer, AST, parser
- `erkin_core`: config, yığın tabanlı çekirdek IR, AST→IR indirme
- `erkin_x86_64`: komut kodlayıcı, ELF yazıcı, IR→makine kodu
- `uncle`: CLI

Bağımlılık yönü tek yönlüdür: `uncle → erkin_x86_64 → erkin_core → erkin_syntax`.

**Teknoloji:** Rust 2021 (rustc 1.94), yalnız `std`, sıfır dış crate.

**Tasarım belgesi:** [docs/superpowers/specs/uncle-design/](../../specs/uncle-design/README.md). Bu plan oradan türetilir. § numaraları bölüm dosyalarına şöyle düşer: §1–3 `00-genel.md`, §4 `04-kontrat-modeli.md`, §5 `05-cekirdek-dil.md`, §6–7 `06-uncle.md`, §8–10 `08-yol-haritasi.md`. Yalnız gereken bölümü oku.

## Genel Kısıtlar

- Hiçbir dış crate yok: `Cargo.toml`'larda `[dependencies]` yalnız workspace içi yollar.
- Tanımlayıcılar, dosya adları, crate adları **İngilizce**. Yorumlar, belge yorumları (`///`, `//!`), commit mesajları, teşhis metinleri **Türkçe**.
- Test fonksiyonlarının adları ASCII Türkçe (`bos_main_sifir_ile_cikar`); assert mesajları tam Türkçe.
- Teşhis biçimi: `hata[E0001]: <mesaj>` ardından `  --> <yol>:<satır>:<sütun>` (konum varsa). Teşhis olursa çıkış kodu **2**, stdout boş, çıktı dosyası **yazılmaz**.
- Tüm teşhis metinleri `erkin_syntax/src/diag.rs` içindeki kurucu fonksiyonlarda durur. Başka hiçbir yerde metin yazılmaz. **Güncel kod listesinin tek kaynağı o dosyadır** (Görev 2 tablosuna sonradan E0032 `invalid_project_name`, E0033 `path_exists` eklendi). Yeni kod gerekiyorsa oraya eklenir.
- Üretilen ELF'te hiçbir segment hem yazılabilir hem çalıştırılabilir olamaz (W^X).
- Sessizlik yasağı: tanınmayan her şey adıyla reddedilir.
- Commit mesajları Türkçe, gerekçeli, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Kapsam: M1'in çekirdek alt kümesi

M1 tasarım §5 tablosunun yalnız şu kısmını uygular. Geri kalanı M2'de gelir.

- `@metal|@sys|@app|@script` satırı
- `fn ad(p1, p2) { ... }`
- `let x = ifade`
- `x = ifade`
- `return ifade`
- ifade deyimi
- ifadeler: tamsayı (ondalık, `0x`, `0b`), dize, ad, çağrı
- yerleşikler: `syscall(n, a0..a5)` ve `len("...")`
- kullanıcı fonksiyonuna çağrı

Bu alt kümenin dışında kalan her şey (`if`, operatörler, `load*` vb.) parser'da **teşhisle** reddedilir. Sessizce yok sayılmaz.

## İnceleme Odağı

Hiçbir görevin ana akışının kendiliğinden sınamadığı, kullanıcıyı en çok ısıracak beş durum. Her birinin testi ilgili göreve eklendi.

1. **UTF-8 dize:** `len("merhaba, dünya\n")` **16** olmalı (karakter değil bayt sayısı). Test Görev 4'te.
2. **Kaçış dizileri:** `\n \t \\ \" \0` çözülür. Bilinmeyen kaçış (`\q`) teşhis verir, olduğu gibi bırakılmaz. Test Görev 4'te.
3. **Taşan sayı:** `18446744073709551616` (u64::MAX+1) teşhis verir. `0xFFFFFFFFFFFFFFFF` kabul edilir. Test Görev 4'te.
4. **Proje yolu `.` veya sonda `/`:** proje adı kanonik dizin adından alınır. Test Görev 10'da.
5. **Hatalı kaynakta çıktı kalmaz:** kapanmamış dize ya da eksik `}` için satır:sütun teşhisi, çıkış 2, ve `target/` altında **dosya oluşmaz**. Önceki derlemeden kalan dosya da silinmez, ama üzerine yazılmaz. Test Görev 10'da.

## Görev dizini

Her görev kendi dosyasındadır. Bir oturum **bu dosyayı + yalnız kendi görev
dosyalarını** okur. Bir görevin "Arayüzler → Tüketir" bloğu, önceki görevlerden
ihtiyaç duyduğu her şeyi zaten yazar; o görevlerin dosyasını açmak gerekmez.

| # | Dosya | Konu | Bağlı olduğu | Durum |
|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | workspace, `uncle help` | — | ✅ ana dalda |
| 2 | [gorev-02.md](gorev-02.md) | span, teşhis kataloğu, config | 1 | ✅ ana dalda |
| 3 | [gorev-03.md](gorev-03.md) | `uncle new` | 2 | ✅ ana dalda |
| 4 | [gorev-04.md](gorev-04.md) | lexer | 2 | ✅ ana dalda |
| 5 | [gorev-05.md](gorev-05.md) | AST, parser | 4 | ✅ ana dalda |
| 6 | [gorev-06.md](gorev-06.md) | çekirdek IR, indirme | 2, 5 | ✅ ana dalda |
| 7 | [gorev-07.md](gorev-07.md) | x86-64 kodlayıcı | 1 | ✅ ana dalda |
| 8 | [gorev-08.md](gorev-08.md) | ELF64 yazıcı | 1 | ✅ ana dalda |
| 9 | [gorev-09.md](gorev-09.md) | kod üretici, `_start` | 6, 7, 8 | ✅ M1 son oturumu |
| 10 | [gorev-10.md](gorev-10.md) | `uncle compile` | 2, 6, 9 | ✅ M1 son oturumu |
| 11 | [gorev-11.md](gorev-11.md) | `uncle run` | 10 | ✅ M1 son oturumu |
| 12 | [gorev-12.md](gorev-12.md) | `uncle test`, e2e, `docs/spec.md` | 10 | ✅ M1 son oturumu |
