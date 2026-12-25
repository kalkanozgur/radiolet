# Şarkıcıdan tür: Deezer ve MusicBrainz

- **Hipotez:** Deezer'ın albüm türü, Türk şarkıcılar için istasyon önerisine yeter.
- **Düzenek:** 10 bilinen Türk şarkıcı, 2026-12-25, bu bilgisayardan. Deezer: `search?q=artist:"X"` → ilk sonucun albümü → `genres`. MusicBrainz: `ws/2/artist?query=artist:"X"` → ilk sonucun `tags` alanı (en çok 5).
- **Sonuç:** Deezer 10'da 4 tür döndürdü, doğru denebilecek 1-2 (maNga; Fazıl Say için "Pop" yanlış sayılır). MusicBrainz 10'da 6 kullanışlı tür verdi.
- **Sınır:** Küçük ve elle seçilmiş liste. MusicBrainz istekleri 503 verebiliyor; yinelemek gerekiyor, saniyede 1 istek sınırı var.
- **Karar:** Deezer ile şarkıdan tür yapılmadı (onaylanan plandan sapma); kaynak seçimi kullanıcıya soruldu.
