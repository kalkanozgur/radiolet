# Öneri çeşitliliği: eski ve yeni kural

- **Soru:** Yeni kurallar önerileri ne kadar çeşitlendirir, zevke uyumdan ne kaybettirir?
- **Düzenek:** radio-browser.info'dan 2027-01-01'de alınan 1127 istasyon (48 tür; İngilizce ve Türkiye, tür başına en çok 40'ar). Dört yapay zevk, ülke Türkiye, art arda 14 gün, günde bir liste. Kod: `web/app/suggest.js`, eskisi `0f03f8b`. Veri: aynı adlı `.csv`.
- **Sınır:** Havuz 14 gün boyunca aynı; gerçekte dizin de değişir. Zevkler yapay, kimse dinleyip oy vermedi.

| Ölçü | Eski | Yeni | Hedef |
|---|---|---|---|
| 7 öneride yayın grubu (en az) | 6–7 | 7 | ≥ 6 |
| 7 öneride ülke (en az / ortalama) | 3–4 / 3,0–4,0 | 2–4 / 3,5–5,4 | ≥ 3 |
| Dünkü listeyle örtüşme (en çok) | %100 | %14 | ≤ %40 |
| 20 Keşfet basışında farklı istasyon | 10–11 | 20 | ≥ 15 |
| 14 günde gösterilen farklı istasyon | 7 | 49–63 | — |
| "Sana göre" ve "Başka ülkeden" satırlarında puan kaybı | — | %1–10 | ≤ %15 |
| Yedi satırın hepsinde puan kaybı | — | %14–23 | — |

- **Hedef tutmayan:** pop ve Türkçe pop seven biri bazı günler 2 ülke görüyor; Türkiye'den en çok 4 yerin hepsi doluyor.
- Yedi satırın kaybı, "Benzeri" ve "Günün sürprizi" bilerek zevkin dışından seçildiği için daha büyük.

## Karar
- Plandaki sayılar ölçümle değişti: benzerlik cezası 0,3 yerine **0,2**; "aynı türden en çok 3" kuralı **yok** (zevke uyumu düşürüyordu, çeşitliliği diğer bölümler sağlıyor); Türkiye'ye **iki yer** ayrıldı (yoksa yurt içi 3'ten 1,4'e iniyordu).
- Gösterildiği her gün için 0,12 puan geri; etki üç günde yarıya iner.
