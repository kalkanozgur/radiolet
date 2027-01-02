//! The interface's texts, Turkish and English side by side; another language is one more column.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

pub type Text = [&'static str; 2];

static COLUMN: AtomicUsize = AtomicUsize::new(0);

/// 0: the language Windows shows itself in, 1: English, 2: Turkish.
pub fn set(choice: usize) {
    let english = match choice {
        1 => true,
        2 => false,
        // SAFETY: no arguments. The low ten bits name the language; 0x1F is Turkish.
        _ => (unsafe { GetUserDefaultUILanguage() } & 0x3FF) != 0x1F,
    };
    COLUMN.store(english as usize, Relaxed);
}

pub fn t(text: Text) -> &'static str {
    text[COLUMN.load(Relaxed)]
}

/// As `t`, with `value` in the place of `{}`.
pub fn with(text: Text, value: &str) -> String {
    t(text).replace("{}", value)
}

// The account.
pub const ACCOUNT: Text = ["Hesap ve eşitleme", "Account and sync"];
pub const SYNC_SONGS: Text = ["Google ile eşitle", "Sync with Google"];
pub const SIGN_IN: Text = [
    "Giriş yap: favoriler ve listeler",
    "Sign in: favorites and lists",
];
pub const SIGN_IN_HISTORY: Text = [
    "Giriş yap: dinleme geçmişi de",
    "Sign in: listening history too",
];
pub const REMOTE: Text = [
    "Bu bilgisayar ağdan yönetilebilsin",
    "Let my other devices control this one",
];
pub const DEVICES: Text = ["Ağdaki cihazlarım", "My devices on this network"];
pub const FINDING: Text = ["Aranıyor…", "Looking…"];
pub const CONTROLLED: Text = ["Uzaktan yönetiliyor", "Controlled from here"];
pub const UNREACHABLE: Text = ["Şu an ulaşılamıyor", "Not reachable now"];
pub const SILENT: Text = ["{} yanıt vermiyor", "{} does not answer"];
pub const AGAIN: Text = ["Yeniden ara", "Look again"];
pub const DEVICE_NOTE: Text = [
    "Cihaz aynı ağda, RadioLet açık ve “ağdan yönetilebilsin” ayarı açık olmalı.",
    "The device has to be on the same network, with RadioLet open and its setting for being controlled on.",
];
pub const DEVICE_SILENT: Text = ["{} yanıt vermedi.", "{} did not answer."];
pub const SYNC_NOW: Text = ["Şimdi eşitle", "Sync now"];
pub const SYNC_HISTORY: Text = [
    "Dinleme geçmişini de eşitle",
    "Sync the listening history too",
];
pub const SIGN_OUT: Text = ["Çıkış yap", "Sign out"];
pub const SIGN_OUT_TRASH: Text = [
    "Çıkış yap, Drive’daki dosyaları çöpe at",
    "Sign out, move the files in Drive to the trash",
];
pub const IN_BROWSER: Text = ["Tarayıcıda onayla", "Allow it in the browser"];
pub const BACK_TO_APP: Text = ["Radiolet’e dönebilirsin.", "You can return to Radiolet."];
pub const NOT_SIGNED_IN: Text = ["Giriş olmadı", "Not signed in"];
pub const SYNCING: Text = ["Eşitleniyor…", "Syncing…"];
pub const UP_TO_DATE_LISTS: Text = ["Güncel", "Up to date"];
pub const CONNECT_AGAIN: Text = ["Yeniden bağlan", "Connect again"];
pub const FILE_TOO_LARGE: Text = ["Dosya çok büyük", "The file is too large"];
pub const ADD_TO_ACCOUNT: Text = [
    "Bu bilgisayardaki favoriler ve listeler {} hesabına da eklensin mi?",
    "Add the favorites and lists of this computer to {} too?",
];

// The panel.
pub const FIND_STATION: Text = ["Radyo istasyonu ara", "Search radio stations"];
pub const BY_ADDRESS: Text = ["Adresle ekle", "Add by address"];
pub const EDIT_LIST: Text = ["Listeyi düzenle", "Edit the list"];
pub const SETTINGS: Text = ["Ayarlar", "Settings"];
pub const SEARCH_SONG: Text = ["Şarkıyı ara: {}", "Search the song: {}"];
pub const SONG_DETAILS: Text = [
    "Kapak, şarkı, sanatçı bilgisi",
    "Cover, song and artist facts",
];
pub const COPY_LINK: Text = ["Paylaşım bağlantısını kopyala", "Copy share link"];
pub const SHARED_SONG: Text = [
    "Paylaşılan şarkı: {}\n\nŞarkıyı arayayım mı?",
    "Shared song: {}\n\nSearch for the song?",
];
pub const SHARED_STATION: Text = [
    "Paylaşılan istasyon: {}\n\nÇalayım mı?",
    "Shared station: {}\n\nPlay it?",
];
pub const SHARED_UNKNOWN: Text = [
    "Paylaşılan istasyon: {}\n\nListende yok, arayayım mı?",
    "Shared station: {}\n\nIt is not in your list. Search for it?",
];
pub const LOUDNESS: Text = ["Ses ayarı…", "Loudness…"];
pub const MOVE_TO: Text = ["Gruba taşı…", "Move to group…"];
pub const MAIN_LIST: Text = ["Ana liste", "Main list"];
pub const NEW_GROUP: Text = ["Yeni grup…", "New group…"];
pub const GROUP_NAME: Text = ["Grup adı", "Group name"];
pub const RENAME_GROUP: Text = ["Grubun adını değiştir", "Rename group"];
pub const DELETE_GROUP: Text = ["Grubu sil", "Delete group"];
pub const ADD_TO_LIST: Text = ["Listeye ekle…", "Add to list…"];
pub const NEW_LIST: Text = ["Yeni liste…", "New list…"];
pub const LIST_NAME: Text = ["Liste adı", "List name"];
pub const RENAME_LIST: Text = ["Listenin adını değiştir", "Rename list"];
pub const DELETE_LIST: Text = ["Listeyi sil", "Delete list"];
pub const SURE_DELETE: Text = ["Evet, sil: {}", "Yes, delete: {}"];
pub const MOST_LISTS: Text = ["En çok 12 liste olabilir.", "You can have up to 12 lists."];
pub const EMPTY_LIST: Text = ["Bu listede henüz şarkı yok.", "No songs in this list yet."];
/// For `loudness::TRIMS`.
pub const TRIMS: [Text; 5] = [
    ["Daha yüksek", "Louder"],
    ["Biraz yüksek", "A little louder"],
    ["Normal", "Normal"],
    ["Biraz kısık", "A little quieter"],
    ["Daha kısık", "Quieter"],
];
pub const COPY_CARD: Text = ["Kapaklı resmiyle kopyala", "Copy with the cover picture"];
pub const SEARCH_BUTTON: Text = ["Şarkıyı ara", "Search the song"];
pub const STATIONS: Text = ["İstasyonlar", "Stations"];
pub const VOLUME: Text = ["Ses", "Volume"];
pub const PREVIOUS: Text = ["Önceki istasyon", "Previous station"];
pub const PLAY: Text = ["Çal", "Play"];
pub const STOP: Text = ["Durdur", "Stop"];
pub const NEXT: Text = ["Sonraki istasyon", "Next station"];
pub const NEXT_PICK: Text = ["Sonraki öneri", "Next recommendation"];
pub const SMART_ON: Text = ["Akıllı Next açık: öneriler", "Smart Next on: suggestions"];
pub const SMART_OFF: Text = ["Akıllı Next kapalı: liste", "Smart Next off: your list"];
pub const KEEP: Text = ["Beğendim, ekle", "I like it, add"];
pub const NEVER: Text = ["Beğenmedim, geç", "Not for me, next"];
pub const DISCOVER: Text = ["İstasyon keşfet", "Discover a station"];
pub const NO_OTHER: Text = ["Başka öneri yok", "No other suggestion"];
pub const HISTORY: Text = ["Dinleme geçmişi", "Listening history"];
pub const MUTED: Text = ["Sessiz", "Muted"];

// The state of the radio.
pub const STOPPED: Text = ["Durdu", "Stopped"];
pub const LOST: Text = ["Bağlantı yok", "No connection"];
pub const CONNECTING: Text = ["Bağlanıyor", "Connecting"];
pub const PLAYING: Text = ["Çalıyor", "Playing"];
pub const NO_STATION: Text = ["İstasyon yok", "No station"];
pub const LIST_UNREADABLE: Text = [
    "İstasyon listesi okunamadı: {}",
    "The station list cannot be read: {}",
];
pub const CANNOT_START: Text = ["Radiolet başlatılamadı: {}", "Radiolet cannot start: {}"];

// Search.
pub const FIND_TITLE: Text = ["İstasyon ara", "Find a station"];
pub const STATION_NAME: Text = ["İstasyon adı", "Station name"];
pub const RESULTS: Text = ["Sonuçlar", "Results"];
pub const BACK: Text = ["Geri", "Back"];
pub const FOR_YOU: Text = ["Sana göre", "For you"];
pub const POPULAR: Text = ["Popüler", "Popular"];
pub const POPULAR_IN: Text = ["Popüler: {}", "Popular: {}"];
pub const ALL: Text = ["Tümü", "All"];
pub const ALLOW_SUGGESTIONS: Text = ["Önerileri aç", "Turn on"];
pub const SUGGESTIONS_OFF: Text = [
    "Dinlediklerine göre öneri kapalı.",
    "Suggestions from your listening are off.",
];
pub const SEARCHING: Text = ["Aranıyor...", "Searching..."];
pub const SLOW: Text = ["Biraz uzun sürüyor...", "Taking a while..."];
pub const NO_ANSWER: Text = [
    "Yanıt yok. Enter ile yeniden dene.",
    "No answer. Press Enter to retry.",
];
pub const NOTHING_YET: Text = [
    "Henüz öneri çıkmadı; biraz dinle.",
    "Nothing to suggest yet; listen a while.",
];
pub const SEARCH_FAILED: Text = ["Arama başarısız: {}", "The search failed: {}"];
pub const NO_RESULTS: Text = ["Sonuç yok.", "No results."];
pub const FOUND: Text = [
    "{} istasyon \u{b7} tıkla: dinle, +: ekle",
    "{} stations \u{b7} click: listen, +: add",
];
pub const FOUND_NAMES: Text = [
    "{} istasyon \u{b7} Enter: tür ve sanatçı da",
    "{} stations \u{b7} Enter: genre, artist too",
];
pub const NO_NAMES: Text = [
    "Bu adda yok \u{b7} Enter: tür ve sanatçıya bak",
    "No such name \u{b7} Enter: try genre, artist",
];
pub const MOST_PLAYED: Text = ["En çok dinlenenler", "Most played"];
pub const SENDS_SONGS: Text = ["Şarkı adı var", "Sends song titles"];
pub const NO_TITLES: Text = ["Şarkı adı yok", "No song titles"];
pub const PICK_FIRST: Text = [
    "Önce listeden bir istasyon seç.",
    "Choose a station in the list first.",
];
pub const LISTED: Text = ["Listede: {}", "In the list: {}"];
pub const NOT_WRITTEN: Text = ["Listeye yazılamadı: {}", "Cannot write the list: {}"];
pub const BY_LIST: Text = ["Listendeki istasyonlara göre: {}", "From your stations: {}"];
pub const BY_HISTORY: Text = ["Sana göre: {}", "For you: {}"];
pub const BY_STYLES: Text = ["Sevdiğin tarzlara göre", "From the styles you love"];
// Before a suggestion's line, when it is not an ordinary one.
pub const SIMILAR: Text = ["Benzeri: {}", "Similar: {}"];
pub const FROM_ABROAD: Text = ["Başka ülkeden: {}", "From abroad: {}"];
pub const SURPRISE: Text = ["Günün sürprizi: {}", "Surprise of the day: {}"];

// The list editor.
pub const MOVE_UP: Text = ["Yukarı taşı", "Move up"];
pub const MOVE_DOWN: Text = ["Aşağı taşı", "Move down"];
pub const DELETE: Text = ["Sil", "Delete"];
pub const SAVE: Text = ["Kaydet", "Save"];
pub const NEW_STATION: Text = ["Yeni istasyon", "New station"];
pub const STREAM_URL: Text = ["Yayın adresi (http...)", "Stream address (http...)"];
pub const NAME: Text = ["Ad", "Name"];
pub const ADDRESS: Text = ["Adres", "Address"];
pub const SELECT_FIRST: Text = ["Önce istasyon seç.", "Choose a station first."];
pub const FAILED: Text = ["Olmadı: {}", "That failed: {}"];
pub const NEED_BOTH: Text = ["Ad ve http adresi yaz.", "Type a name and an http address."];
pub const TAKEN: Text = ["Bu adres listede var.", "That address is listed."];
pub const ADDED: Text = ["Eklendi.", "Added."];
pub const SAVED: Text = ["Kaydedildi.", "Saved."];
pub const DELETED: Text = ["Silindi. Kaydet geri ekler.", "Deleted. Save restores."];

// Settings and about.
pub const ABOUT: Text = ["Hakkında", "About"];
pub const PRIVACY: Text = ["Gizlilik politikası", "Privacy policy"];
pub const FEEDBACK: Text = ["Hata bildir veya öner", "Report or suggest"];
pub const ABOUT_NEW: Text = ["Hakkında: {} çıktı", "About: {} is out"];
pub const QUIT: Text = ["Çıkış", "Quit"];
pub const START_WITH_WINDOWS: Text = ["Windows ile başlat", "Start with Windows"];
pub const AUTOPLAY: Text = ["Açılınca çal", "Play on start"];
pub const SONG_POPUP: Text = ["Şarkı değişince bildir", "Show song changes"];
pub const NEW_VERSIONS: Text = ["Yeni sürümü haber ver", "Tell about new versions"];
pub const THEME: Text = ["Tema", "Theme"];
pub const LANGUAGE: Text = ["Dil / Language", "Language / Dil"];
pub const SYSTEM: Text = ["Sistem", "System"];
pub const DARK: Text = ["Koyu", "Dark"];
pub const LIGHT: Text = ["Açık", "Light"];
pub const AMOLED: Text = ["AMOLED", "AMOLED"];
pub const LEFT_CLICK: Text = ["Simgeye sol tık", "Left click"];
pub const RIGHT_CLICK: Text = ["Simgeye sağ tık", "Right click"];
pub const OPEN_PANEL: Text = ["Paneli aç", "Open the panel"];
pub const PLAY_STOP: Text = ["Çal / durdur", "Play / stop"];
pub const MUTE: Text = ["Sesi kapat / aç", "Mute / unmute"];
pub const NOTHING: Text = ["Hiçbir şey", "Nothing"];
pub const BUFFER: Text = ["Tampon", "Buffer"];
pub const SECONDS: [Text; 5] = [
    ["0,5 sn", "0.5 s"],
    ["1 sn", "1 s"],
    ["3 sn", "3 s"],
    ["5 sn", "5 s"],
    ["8 sn", "8 s"],
];
pub const EVEN: Text = ["Ses düzeyini dengele", "Even out the loudness"];
pub const SEARCH_SERVICE: Text = ["Şarkı arama servisi", "Search songs on"];
pub const KEEP_SONGS: Text = ["Şarkı geçmişi tut", "Keep a song history"];
pub const KEEP_LISTENING: Text = ["Öneri için geçmiş tut", "Suggest from listening"];
pub const ASK_ARTISTS: Text = [
    "Şarkıcıyı MusicBrainz'e sor",
    "Ask MusicBrainz about artists",
];
pub const DISCOVERY: Text = ["Keşif", "Discovery"];
pub const SMART_NEXT: Text = ["Akıllı Next: öneri çal", "Smart Next: suggestions"];
pub const NEXT_PRIORITY: Text = ["Öneri önceliği", "Suggestions by"];
pub const BY_SMART: Text = ["Akıllı", "Smart"];
pub const BY_ARTIST: Text = ["Sanatçı", "Artist"];
pub const BY_STYLE: Text = ["Tarz", "Style"];
pub const BY_PREFERENCES: Text = ["Tercihlerim", "My preferences"];
pub const STYLES: Text = ["Sevdiğin tarzlar", "Styles you love"];
pub const CHOOSE_STYLES: Text = ["Sevdiğin tarzları seç", "Choose the styles you love"];
pub const LOVED_STYLES: Text = ["Sevdiğin tarzlar: {}", "Styles you love: {}"];
/// Of `taste::STYLES`, in the same order.
pub const STYLE_NAMES: [Text; 24] = [
    ["Indie rock", "Indie rock"],
    ["Psikedelik pop", "Psychedelic pop"],
    ["Alternatif rock", "Alternative rock"],
    ["Elektronik", "Electronic"],
    ["Klasik rock", "Classic rock"],
    ["Dream pop", "Dream pop"],
    ["Pop", "Pop"],
    ["Rock", "Rock"],
    ["Metal", "Metal"],
    ["Caz", "Jazz"],
    ["Blues", "Blues"],
    ["Klasik müzik", "Classical"],
    ["Hip hop", "Hip hop"],
    ["R&B", "R&B"],
    ["Soul", "Soul"],
    ["House", "House"],
    ["Ambient", "Ambient"],
    ["Reggae", "Reggae"],
    ["Latin", "Latin"],
    ["Folk", "Folk"],
    ["Eski şarkılar", "Oldies"],
    ["Türkçe pop", "Turkish pop"],
    ["Arabesk", "Arabesque (Turkish)"],
    ["Türkü", "Turkish folk songs"],
];
pub const UNWANTED: Text = ["Önerilmeyenler", "Not suggested"];
pub const NO_STYLES: Text = ["Seçilmedi", "None"];
pub const SOME_STYLES: Text = ["{} tarz", "{} styles"];
pub const BOOST_FAVORITES: Text = ["Favorilerim ağır bassın", "Favorites count more"];
pub const REDUCE_REPEATS: Text = ["Tekrarı azalt", "Fewer repeats"];
pub const GENERAL: Text = ["Genel", "General"];
pub const TRAY: Text = ["Tepsi simgesi", "Tray icon"];
pub const PLAYBACK: Text = ["Çalma", "Playback"];
pub const ON: Text = ["Açık", "On"];
pub const OFF: Text = ["Kapalı", "Off"];
pub const VERSION: Text = ["Sürüm {}", "Version {}"];
pub const SHARE_VERSION: Text = ["Bu sürümü paylaş", "Share this version"];
pub const COPY: Text = ["Bağlantıyı kopyala", "Copy link"];
pub const COPIED: Text = ["Kopyalandı", "Copied"];
pub const LICENSE: Text = ["Lisans", "Licence"];
pub const SOURCE: Text = ["Kaynak kod", "Source code"];
pub const STATION_DATA: Text = ["İstasyon verisi", "Station data"];

// What is new and how the program is used; `settings::GUIDE` counts the renewals.
pub const GUIDE: Text = ["Yenilikler ve kullanım", "What’s new and how to use it"];
pub const READ: Text = ["Oku", "Read"];
pub const GUIDE_NEW: Text = ["Yeni neler var", "What is new"];
pub const GUIDE_HOW: Text = ["Nasıl kullanılır", "How to use it"];
pub const GUIDE_LINES: [(Text, Text); 10] = [
    (
        ["Sevdiğin tarzlar", "Styles you love"],
        [
            "Aramada, Sana göre sekmesinde 24 tarzdan en çok altısını seç; öneriler ona göre gelir.",
            "In the search, under For you, pick up to six of 24 styles; the suggestions follow them.",
        ],
    ),
    (
        ["Beğendim / Beğenmedim", "I like it / Not for me"],
        [
            "Listende olmayan bir istasyon çalarken çıkar: biri ekler, öteki geçer ve bir daha önermez. Ayarlar geri alır.",
            "They show while a station plays that is not in your list: one adds it, the other goes on for good. The settings take it back.",
        ],
    ),
    (
        ["Hoparlöre tıkla", "Click the speaker"],
        [
            "Panelde sesi kapatır; bir daha tıklayınca açar.",
            "It mutes the radio in the panel; another click brings the sound back.",
        ],
    ),
    (
        ["Pusula", "Compass"],
        [
            "Zevkine uyan bir istasyon çalar. Akıllı Next açıksa Sonraki de önerilerde ilerler.",
            "Plays a station that fits your taste. With Smart Next on, Next goes through suggestions too.",
        ],
    ),
    (
        ["Sağ tıkla, paylaş", "Right click to share"],
        [
            "İstasyonun veya şarkının bağlantısını kopyalar, istersen kapaklı bir resimle. Sohbete yapıştır.",
            "It copies a link to the station or the song, with its cover as a picture if you like. Paste it in a chat.",
        ],
    ),
    (
        ["Tepsi simgesi", "Tray icon"],
        [
            "Sol tık paneli açar, sağ tık çalar veya durdurur. Ayarlar’dan değişir.",
            "A left click opens the panel, a right click plays or stops. Change it in the settings.",
        ],
    ),
    (
        ["İstasyona tıkla", "Click a station"],
        [
            "Çalar. Büyüteç yeni istasyon arar, kalem listeni düzenler.",
            "It plays. The magnifier finds new stations, the pencil edits your list.",
        ],
    ),
    (
        ["Şarkıya tıkla", "Click the song"],
        [
            "Ayarlarda seçtiğin müzik servisinde arar. Kalp favorilere ekler.",
            "It looks the song up on the music service of the settings. The heart keeps it in the favorites.",
        ],
    ),
    (
        ["Listen bir dosyada", "Your list is a file"],
        [
            "stations.txt elle de düzenlenir, başka bilgisayara kopyalanır.",
            "stations.txt can be edited by hand and copied to another computer.",
        ],
    ),
    (
        ["Bize yaz", "Write to us"],
        [
            "Hakkında’daki “Hata bildir veya öner” formu tarayıcıda açar.",
            "“Report or suggest” in About opens the form in the browser.",
        ],
    ),
];

// Updates.
pub const CHECK: Text = ["Güncellemeyi denetle", "Check for updates"];
pub const CHECKING: Text = ["Denetleniyor…", "Checking…"];
pub const UP_TO_DATE: Text = ["Güncel", "Up to date"];
pub const INSTALL: Text = ["{} sürümünü yükle", "Install {}"];
pub const DOWNLOADING: Text = ["İndiriliyor…", "Downloading…"];
pub const RESTARTING: Text = ["Yeniden başlıyor…", "Restarting…"];
pub const DOWNLOAD_FAILED: Text = ["İndirilemedi", "Download failed"];
pub const BAD_FILE: Text = ["Dosya doğrulanamadı", "The file failed its check"];
pub const NOT_INSTALLED: Text = ["Klasöre yazılamadı", "Cannot write the folder"];
pub const NO_FILE: Text = ["Sürüm dosyası yok", "The release has no file"];
pub const NO_CONNECTION: Text = ["Bağlanılamadı", "Cannot connect"];
pub const IS_OUT: Text = ["Radiolet {} çıktı", "Radiolet {} is out"];
pub const CLICK_TO_INSTALL: Text = ["Yüklemek için tıkla", "Click to install"];

// History.
pub const HISTORY_TITLE: Text = ["Geçmiş", "History"];
pub const ADD_FAVORITE: Text = ["Favorilere ekle", "Add to favorites"];
pub const DROP_FAVORITE: Text = ["Favorilerden çıkar", "Remove from favorites"];
pub const ALL_SONGS: Text = ["Tümü", "All"];
pub const FAVORITES: Text = ["Favoriler", "Favorites"];
pub const ON_AIR: Text = ["Radyoda", "On the radio"];
pub const PLAYED_BY: Text = ["{}: son çaldıkları", "{}: last played"];
pub const HEARD_HERE: Text = ["{}: burada duydukların", "{}: heard here"];
pub const NO_STATION_LIST: Text = [
    "Liste alınamadı; burada duydukların",
    "No answer; heard here",
];
pub const NO_FAVORITES: Text = ["Henüz favori yok.", "No favorites yet."];
pub const TO_SPOTIFY: Text = ["Spotify’a aktar", "Copy to Spotify"];
pub const CLEAR: Text = ["Şarkı geçmişini sil", "Delete the song history"];
pub const SURE_CLEAR_HERE: Text = [
    "Evet, bu bilgisayardan sil",
    "Yes, delete it from this computer",
];
pub const SURE_CLEAR_ALL: Text = [
    "Evet, eşitlenen bütün cihazlardan sil",
    "Yes, delete it from all synced devices",
];
pub const CLICK_TO_SEARCH: Text = ["Tıkla: ara · ♥: favori", "Click: search · ♥: favorite"];
pub const NO_SONGS: Text = ["Henüz şarkı yok.", "No songs yet."];
pub const HISTORY_OFF: Text = ["Şarkı geçmişi kapalı.", "The song history is off."];
