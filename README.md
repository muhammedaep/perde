# Perde

macOS için küçük, kenarsız bir YouTube penceresi. Video pencerenin tamamıdır: kenarından ne kadar çekersen o kadar büyür, oranı bozulmaz, siyah kenar kalmaz. Rust ile yazıldı.

*English summary below.*

## İndir

**[Son sürümü indir](https://github.com/muhammedaep/perde/releases/latest)**: `Perde-X.Y.Z.dmg` dosyasını aç, Perde'yi `Applications` klasörüne sürükle.

- macOS 14 veya üstü ve Apple işlemcili (M serisi) bir Mac gerekir.
- Uygulama imzalı ve Apple onaylıdır.
- Günde bir kez yeni sürüm var mı diye bakar, varsa indirir ve uygulamadan çıkınca kurar. Elle bakmak için: Perde menüsü → Güncellemeleri Denetle…

## Kullanım

- **Video açmak:** Bağlantıyı kopyala, Perde'de `⌘V` yap. Bağlantıyı pencereye sürükleyebilir ya da YouTube'da gezip seçebilirsin.
- **Büyütmek:** Pencereyi kenarından ya da köşesinden çek. Oran videonundur: yatay, dikey (Shorts), 4:3, sinema.
- **Taşımak:** Görüntünün üstünden tutup sürükle.
- **Hesabın:** YouTube'a pencerenin içinde bir kez giriş yapman yeterli.

| Tuş | İş |
|---|---|
| `⌘V` | Kopyalanan videoyu aç |
| `⌘T` | Hep üstte: aç / kapat |
| `⌘B` | YouTube ana sayfasına dön |
| `⌘[` | Geri |
| `⌘R` | Yenile |
| `⌘W` | Kapat |

## Gizlilik

Perde hiçbir veri toplamaz ve kendi sunucusu yoktur; güncellemelere GitHub üzerinden bakar. Pencerenin içinde YouTube'un kendi sayfası açılır; oturumun yalnızca senin Mac'inde, uygulamanın kendi alanında durur. Perde reklam engellemez.

## Derleme

Rust ve Xcode Command Line Tools gerekir.

```bash
cargo test          # bağlantı ve pencere hesabının testleri
paket/kur.sh        # dist/Perde.app (Sparkle ilk seferde indirilir)
```

## In English

Perde is a tiny borderless YouTube window for macOS, written in Rust. The video is the whole window: drag any edge and it grows, always keeping the video's own aspect ratio (landscape, Shorts, 4:3, cinema). It floats above other windows (`⌘T` toggles this), opens a copied link with `⌘V`, and lets you sign in to YouTube inside the window. Requires macOS 14+ on Apple silicon. Updates itself through signed releases. No data collection, no ad blocking. The interface is in Turkish.

---

MIT lisansı. Güncellemeler [Sparkle](https://sparkle-project.org), macOS bağlantıları [objc2](https://github.com/madsmtm/objc2) ile.

Perde bağımsız bir projedir; YouTube veya Google ile bağlantısı yoktur. YouTube, Google LLC'nin ticari markasıdır.
