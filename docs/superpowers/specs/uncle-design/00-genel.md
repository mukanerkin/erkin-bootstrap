# Erkin ve uncle — tasarım: §1 Niyet · §2 Hedefler · §3 Kısıtlar

> Onaylı tasarım belgesinin bir bölümü. Dizin: [README.md](README.md)

## 1. Niyet — neden var

Erkin **evrensel** bir programlama dilidir: bootloader'dan uzay roketine,
blockchain'den firewall'a, sunucudan betiğe kadar. Bu genişliği **dilin
çekirdeğini büyüterek değil, projeye göre genişleterek** sağlar.

Temel fikir (kullanıcı kararı):

- **Derleyici primitif ve agnostiktir.** Assembly seviyesinde, optimizasyonsuz,
  bare-metal bir çekirdek. `class`, `interface`, `string`, hatta `while` bile
  çekirdekte yoktur.
- **Hiçbir şey dayatılmaz.** Varsayılan bir standart kütüphane yoktur. Bir roket
  yazılımı ya da bootloader kullanmadığı hiçbir özelliği taşımaz.
- **Kontratlar dile karakter kazandırır.** Kontrat; dilin karakterini projeye
  göre değiştiren, yetenek ekleyen, optimize eden, primitif çekirdeği
  dallandırıp budaklandıran şeydir. Class da olabilir, struct da, spagetti kod da.
  Proje neye ihtiyaç duyuyorsa o kontratı dahil eder.
- **Optimizasyon isteğe bağlıdır.** Blockchain, firewall, sunucu hız ister; roket
  öngörülebilirlik ister. Hangisinin geçerli olduğu **profil dosyaları ve
  `config.erkin`** üzerinden seçilir.

Araç zincirinin adı **uncle** (UNiversal Computer Language Erkin). Cargo gibi
bir İsviçre çakısıdır: derleyici, test koşucusu, proje oluşturucu, belge
üretici — hepsi `uncle`'ın alt komutudur.

### 1.1 Bu bir yeniden başlangıçtır

Önceki deneme (`/projects/erkin`, derleyici adı `kam`) self-host'a ulaştı ama
kod tabanı karmakarışık bir hal aldı. Bu belge o denemeden **fikir** alır,
**kod** almaz. Oradan çıkan dersler tasarımı doğrudan şekillendiriyor:

| Eski projedeki sorun | Bu tasarımdaki karşılığı |
|---|---|
| kam tek geçişliydi, AST yoktu; bayt doğrudan yayılıyordu | Düzgün boru hattı: lexer → parser → AST → kontrat indirme → çekirdek IR → kod üretimi (§5) |
| Sabit BSS tamponları (256 KB kaynak sınırı), global durum | Rust tarafında dinamik yapılar; kapasite sınırı yok |
| Kontrat = derleyicinin içine bayt yazan eklenti (`arch.jmp_back()` çağıran kod) | Kontrat = projenin içinde duran, derleme anında koşan Erkin kodu (§4) |
| Self-host çok erken geldi; her özellik iki kez yazıldı | Self-host en sona (§8) |
| Tür sistemi hiç gelmedi | Türler kontrat olarak, ayrı bir aşamada (M4) |
| Üretilen ikili RWX tek segment (W^X ihlali) | Kod R-X, veri RW- ayrı segmentler (M1'den itibaren) |
| Belge bürokrasisi (6 belge, birbirini düzelten notlar) | Az belge: README, dil tanımı, bu tasarım, kısa CLAUDE.md |

## 2. Hedefler, hedef olmayanlar, anti-hedefler

**Hedefler**

1. `uncle` tek ikili; alt komutları: `new`, `compile`, `run`, `check`, `test`,
   `doc`, `help`.
2. Primitif bir çekirdek dil ve onu x86-64 Linux üzerinde çalışan ELF'e
   doğrudan çeviren bir derleyici — assembler, linker, libc olmadan.
3. Derleme anında koşan kontratlar: yeni sözdizimi/yetenek, tür, optimizasyon.
4. Profil + `config.erkin` ile projenin karakterini seçmek.

**Hedef olmayanlar (şimdilik)**

- Varsayılan stdlib. Örnek kontratlar (`while`, `for`, `struct`…) kurulumla
  gelir ama **hiçbir projeye kendiliğinden girmez.**
- Çekirdekte optimizasyon. Çekirdek her ifadeyi en düz biçimiyle çevirir.
- Self-host, `.e` taşınabilir ikili biçimi, Windows/PE, GPU — sırası gelince.
- C ile birlikte çalışma (FFI) — linker yokluğuyla gerilimli, ayrı karar ister.

**Anti-hedefler — teknik olarak çalışsa bile başarısızlık sayılır**

- Bir projenin istemediği bir özelliği taşıması (gizli runtime, gizli
  başlatma kodu, kendiliğinden eklenen kontrat).
- Derleyicinin kontratın işini kendi içine gömmesi ("bunu hızlı olsun diye
  çekirdeğe koyalım") — kara kutu geri gelir.
- **Sessizlik.** Çözülemeyen ad, sahipsiz sözdizimi, kontratın tanımadığı bir
  şey → adıyla teşhis, sıfırdan farklı çıkış kodu. Hiçbir şey sessizce
  uydurulmaz. (Kullanıcı kararı, eski projeden.)
- Üçüncü taraf derleyici altyapısı: LLVM, Cranelift, assembler, linker, libc.

## 3. Kısıtlar

- **Bootstrap dili Rust** (kullanıcı kararı). Kurulu sürüm: rustc 1.94.
- **Dış bağımlılık yok** (kullanıcı kararı LLVM vb. için). *Mühendis önerisi:*
  bunu tüm crate'lere genişlet — yalnız Rust `std`. CLI ayrıştırma, ELF yazımı,
  komut kodlama elle yazılır. Gerekçe: dilin felsefesiyle tutarlı ve iş küçük.
- **Dil kuralı** (kullanıcı kararı): kod tabanı (tanımlayıcılar, dosya adları)
  İngilizce; yorumlar, belgeler, açıklamalar ve testler Türkçe.
  *Mühendis önerisi:* test fonksiyonlarının adları ASCII Türkçe
  (`bos_main_sifir_ile_cikar`), çünkü Rust tanımlayıcısı; test mesajları ve
  açıklamaları tam Türkçe.
- **Kullanıcıya dönük teşhisler** — *mühendis önerisi:* Türkçe, ama tek bir
  mesaj kataloğunda (`diagnostics` modülü) toplanır, böylece ileride başka dile
  çevrilebilir. Her teşhisin sabit bir kodu olur (`E0001`).
- **İlk hedef:** x86-64, Linux, statik ELF64 (geliştirme makinesi x86-64).
- **Bellek tercihi** (kullanıcı kararı): her şey mümkün olduğunca stack'te; heap
  yalnız boyutu belirsiz veri için — ve heap bir kontrattır, çekirdek değil.
