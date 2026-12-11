# Erkin ve uncle — tasarım: §5 Çekirdek dil

> Onaylı tasarım belgesinin bir bölümü. Dizin: [README.md](README.md)

## 5. Çekirdek dil — mühendis önerisi

Çekirdek, assembly'nin yapabildiğini daha okunur yazmaya yeter, fazlasına değil.

**Değerler.** Tek değer türü vardır: hedefin **makine kelimesi** (x86-64'te 64
bit). Tür kavramı çekirdekte yoktur; türler kontrattır (M4).

**Yapılar.**

| Yapı | Örnek | Not |
|---|---|---|
| fonksiyon | `fn add(a, b) { return a + b }` | Parametre ve yereller stack'te |
| yerel | `let x = 5` · `x = x + 1` | Stack yuvası |
| global veri | `static buf[256]` | BSS'te bayt tamponu; ad = adres |
| dize sabiti | `"merhaba\n"` | Salt okunur veride; değeri adres. `len("...")` derleme anında |
| koşul | `if c { } else { }` | `c != 0` doğrudur |
| etiket / atlama | `label top` · `goto top` | Döngüler bunun üzerine kontrattır |
| bellek | `load8/16/32/64(adr)` · `store8/16/32/64(adr, v)` · `&x` | Genişlik açıkça yazılır |
| aritmetik | `+ - * & \| ^ << >> ~ -` | İşaretsiz/mantıksal |
| işaretli işlemler | `sdiv srem sar slt sle` + `udiv urem` | Belirsizlik yok: işaret adında yazar |
| karşılaştırma | `== != < <= > >=` | İşaretsiz, 0/1 üretir, dal yaymaz |
| sistem çağrısı | `syscall(n, a0, ..., a5)` | Hedefe özgü; hangi katmanda yasak olduğu §4.5.1 |
| ham bayt | `raw [0x0f, 0x31] clobbers [rax, rdx]` | Ne bozduğunu söylemek zorunlu |
| katman | `@metal` · `@sys` · `@app` · `@script` | Kural: `config.layer ≥ ağaçtaki en yüksek @katman` |
| giriş | `fn main()` | `main` dönerse çıkış kodu dönüş değeridir |

**Sözdizimi kuralları.** Deyimler satır sonuyla biter (noktalı virgül yok),
bloklar `{ }`, yorum `//`. Sayılar ondalık, `0x`, `0b`; kelimeye sığmayan sayı
reddedilir.

**Çağrı biçimi.** Mühendis önerisi: argümanlar soldan sağa değerlendirilir ve
x86-64'te ilk aşamada stack üzerinden geçer (basit, sınırsız argüman). Yazmaçla
argüman geçirme bir optimizasyon kontratının işidir.

**Programın başlangıcı.** Bir başlangıç taslağı hedefin parçasıdır. Linux
x86-64'te `_start` tam olarak şunları yapar:

1. Stack'teki `argc`/`argv`'yi saklar.
2. `main`'i çağırır.
3. Dönüş değeriyle `exit` sistem çağrısını yapar.

Taslak ~20 bayttır ve `docs/spec.md`'de baytı baytına yazılır. Gizli değildir,
belgelenmiş zorunluluktur. Komut satırına çekirdekten `argc()` ve `argv(i)`
ile erişilir; ikincisi NUL ile biten dizenin adresini verir. Çıplak demir
hedefinde taslak yoktur ve `argc`/`argv` reddedilir.

**Ulaşılamayan kod.** uncle ikiliye yalnız `main`'den (ve kontratların açıkça
dışa verdiği girişlerden) **ulaşılabilen** fonksiyonları yazar. Bu bir
optimizasyon sayılmaz, bağlamadır: linker'ların `--gc-sections`'ı gibi.
"Kullanılmayan kontrat bayt eklemez" garantisi buna dayanır. Kullanıcının hiç
çağrılmayan bir fonksiyonu için uyarı verilir. Kural kullanıcının kendi
koduna da uygulanır.

**Merhaba dünya, çekirdekte:**

```erkin
@metal

fn main() {
    let msg = "merhaba, dünya\n"
    syscall(1, 1, msg, len("merhaba, dünya\n"))   // write(stdout, ...)
    return 0
}
```
