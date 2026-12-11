### Görev 5: Meta API (host), tutamaç arenası ve genişletici

**Tasarım:** §6 (adım 2), §7, §8

**Dosyalar:** yeni `crates/erkin_meta/src/host.rs`, `crates/erkin_meta/src/expand.rs`

**Tüketir:**
- `FormHost`, `Cursor`, AST (Görev 1–2)
- `Vm`, `MetaHost`, `Memory`, `MetaFn`, `ContractSet` (Görev 3)

**Üretir:**

```rust
// erkin_meta::expand
pub struct Expander<'c> { .. }
impl<'c> Expander<'c> { pub fn new(set: &'c ContractSet, only_exposed: bool) -> Result<Expander<'c>, Diagnostic> }  // her kontrat için Vm::load
impl FormHost for Expander<'_> { .. }   // owns: set.keywords (only_exposed ise yalnız exposed[i] olanlar); expand: aşağıda
```

**Dalga 1'den not (PM):** `FormHost::expand` `&self` alır, çünkü iç içe biçimlerde `cur.parse_block()` aynı `Expander`'ın `expand`'ine **bu çağrı sürerken** yeniden girer. `Expander`'ın değişen durumu `RefCell`/`Cell` içinde tutulur: VM'ler, arena, `new_name` sayacı. **`cur`'u ya da `vm.call`'ı çağırırken hiçbir `RefCell` ödüncü açık kalmamalı.** Örneğin VM'i çağırmadan önce `RefCell`'den çıkar (`take`), işi bitince geri koy. Kurala uyulmazsa sonuç `BorrowMutError` paniği olur. `ic_ice_genisletme` testi bunu yakalar. `unsafe` yasak.

**Kurallar — genişletme (`expand(word, at, cur)`):**
1. Kelimeyi sahiplenen kontrat bulunur, o kontrat için **yeni bir arena** açılır, `cur` arenaya bağlanır.
2. **Okuma:**
   - `parse_hook` varsa `vm.call(parse_hook, [cur_handle], host)` çağrılır ve `form` tutamacı alınır.
   - Yoksa varsayılan biçim kullanılır: `[parse_expr, parse_block]` listesi (tasarım §3).
3. **İndirme:** `vm.call(lower_hook, [form], host)` çağrılır ve bir blok tutamacı alınır. Blok `Vec<Stmt>`'e çevrilip döndürülür.
4. **Konum:** meta ile kurulan düğümlerin `Span`'i `at`'tir, yani kelimenin konumu. `parse_*` ile okunan düğümler kendi konumlarını korur.

**Kurallar — arena ve tutamaçlar:**
- Tutamaç 1 tabanlı bir indekstir; 0 boş anlamına gelir.
- Arena girdisinin türleri:

```rust
enum Item { Cursor, Expr(Expr), Stmt(Stmt), Block(Vec<Stmt>), Name(String, Span), Label(String), List(Vec<u64>) }
```

- Her meta fonksiyonu argüman türünü denetler. Tür yanlışsa E0050: kontrat adı + `meta.<fn>` + "beklenen: blok" gibi bir açıklama.
- Liste öğeleri herhangi bir kelime olabilir; tutamaç olmaları da gerekmez.

**Kurallar — meta fonksiyonlarının anlamları (tasarım §7):**
- **Okuma:**
  - `parse_expr`, `parse_block` ve `parse_ident` ilgili `Cursor` yöntemlerini çağırır.
  - `expect_word` / `expect_symbol` 0 döndürür. Parser hatası olduğu gibi yukarı yayılır.
  - `peek_word` ve `declared` 1 ya da 0 döndürür.
  - Dize argümanları `mem.read_cstr` ile okunur.
- **Kurma:**
  - `int(v)` → `Expr::Int`; `name(ad)` → `Expr::Name`.
  - `binary("<", a, b)`: işleç dizesi `ast::BinOp`'a çevrilir. Bilinmeyen işleç E0045.
  - `call("f", liste)` → `Expr::Call`.
  - `let(ad, e)`, `assign(ad, e)` ve `expr_stmt(e)` ilgili `Stmt`'leri kurar.
  - `label(l)` / `goto(l)` → `Stmt::Label` / `Stmt::Goto`.
  - `if_not_goto(e, l)` → `If { cond: Binary(Eq, e, Int(0)), then: [Goto(l)], els: None }`.
  - `return(e)` → `Stmt::Return`.
- **Blok:** `block()` boş bir blok açar. `block_push(b, x)`'te `x` bir `Stmt` ya da `Block` olabilir; `Block` ise içi düzleştirilerek eklenir.
- **Adlar:**
  - `new_label()` → `$<kontrat>$L<n>`
  - `new_name()` → `$<kontrat>$v<n>`
  - `n` sayacı **genişletici boyunca** artar, arena başına sıfırlanmaz. Böylece iki ayrı `while` genişletmesinin etiketleri çakışmaz.
  - `$` karakterini lexer kabul etmez; bu yüzden kullanıcı adlarıyla çakışma olamaz.
- **`error(h, "mesaj")`:** E0045 verir. Mesaj kontrat adını ve verilen metni taşır, konum tutamacın konumudur.

- [ ] **Adım 1: Başarısız testleri yaz.**
  - **Host birim testleri:** `MetaHost::call` doğrudan çağrılır, oluşan AST denetlenir.
  - **Genişletici testleri:** kontrat modülü kurmanın en kolay yolu elle yazılmış IR'dır. Görev 4'ün `lower_contract`'ı bu dalgada paralel yazıldığı için ona güvenilmez. En az iki küçük modülü elle kur:
    - varsayılan biçimle `while`;
    - `parse` kancalı bir `for`.

```rust
#[test] fn int_ve_name()                     // host: Int(5) → Expr::Int(5)
#[test] fn binary_isleci()                    // "<" → BinOp::Lt; "%" → E0045
#[test] fn yanlis_tutamac_turu()             // block_push(int_tutamaci, ...) → E0050
#[test] fn block_push_duzlestirir()          // iç blok iki deyim → dış blokta iki deyim
#[test] fn if_not_goto_bicimi()
#[test] fn new_label_cakismaz()              // iki genişletmede farklı adlar, `$` içerir
#[test] fn varsayilan_bicim_while()          // elle IR'lı while: `while x < 3 { x = x + 1 }` → label/if/goto dizisi
#[test] fn parse_kancali_for()                // elle IR'lı for: `for i in 0..3 { }` → let i, etiketler
#[test] fn ic_ice_genisletme()               // for gövdesinde while → iki genişletme, etiketler farklı
#[test] fn hata_mesaji_kontrat_adiyla()      // meta.error → E0045, mesaj kontrat adını içerir
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula.
- [ ] **Adım 4:** `cargo test` → PASS, sıfır uyarı.
- [ ] **Adım 5: Commit** ("M3 Görev 5: meta API ve genişletici").
