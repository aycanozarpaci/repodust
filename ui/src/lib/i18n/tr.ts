import type { Dictionary } from './en';

export const tr: Dictionary = {
  nav: { projects: 'Projeler', caches: 'Önbellekler', history: 'Geçmiş', settings: 'Ayarlar' },
  diskFree: (mount, free) => `${mount} ${free} boş`,

  startTitle: 'Nereye bakalım?',
  startLead: 'RepoDust tarama sırasında yalnızca okur. Sen onaylamadan hiçbir şey silinmez.',
  wholeComputer: 'Tüm bilgisayar',
  chosenFolders: 'Yalnızca seçtiğim klasörler',
  addFolder: 'Klasör ekle',
  startScan: 'Taramayı başlat',
  noFolderYet: 'Henüz klasör seçmedin.',

  scanning: 'Taranıyor',
  foldersVisited: (n) => `${n} klasör gezildi`,
  foundSoFar: 'bulundu',
  stop: 'Durdur',
  rescan: 'Yeniden tara',
  changeFolders: 'Yerleri değiştir',
  scanFailed: 'Tarama başlatılamadı. Başka bir işlem sürüyorsa bitmesini bekle.',
  scanStopped: 'Tarama yarıda durduruldu, liste eksik olabilir.',
  scanSummary: (dirs, seconds) => `${dirs} klasör, ${seconds} sn`,
  denied: (n) => `${n} klasör izin olmadığı için okunamadı.`,

  today: 'Bugün',
  oldest: 'En eski',
  cutLabel: (age) => `${age} eski`,
  cutNothing: 'Hiçbiri seçili değil',
  cutHelp: 'Çizgiyi sürükle: altında kalan projeler seçilir.',
  cutAria: 'Seçim çizgisi: bundan uzun süredir dokunulmayan projeler seçilir',

  search: 'Proje ara',
  sortBy: 'Sırala',
  sort: { size: 'Boyut', age: 'Tarih', name: 'Ad' },
  selectAll: 'Hepsini seç',
  nothingFound: 'Yer kaplayan bir artık bulunamadı.',
  nothingFoundHint: 'Başka bir klasör ekleyip yeniden tarayabilirsin.',
  noMatch: 'Bu aramaya uyan proje yok.',
  copies: (n) => `+${n} klasör daha`,
  restoreWith: 'Geri getirme komutu',
  officialCommand: 'Resmi komut',
  copy: 'Kopyala',
  copied: 'Kopyalandı',
  reveal: 'Klasörü göster',
  exclude: 'Bu projeyi hep atla',
  sharedNote: (size) => `${size} başka klasörlerle ortak; silince açılmaz.`,
  files: (n) => `${n} dosya`,
  contentsOnly: 'Klasör kalır, içi boşaltılır.',

  selected: 'seçili',
  selectionProjects: (folders, projects) => `${projects} projede ${folders} klasör`,
  selectionCaches: (n) => `${n} önbellek klasörü`,
  resetSelection: 'Elle seçimi geri al',
  clearSelection: 'Seçimi temizle',
  selectSafe: 'Güvenli olanları seç',
  clean: 'Temizle',

  cachesTitle: 'Bilgisayar genelindeki önbellekler',
  cachesLead: 'Paket yöneticileri, derleme araçları ve editörler bunları paylaşır. Silinirse gerektiğinde yeniden iner.',
  cachesLoading: 'Önbellekler ölçülüyor',
  cachesEmpty: 'Bilinen bir geliştirici önbelleği bulunamadı.',
  dockerTitle: 'Docker',
  dockerLead: 'Docker verisini RepoDust silmez. Komutu kopyalayıp terminalde çalıştır.',
  dockerKind: { images: 'İmajlar', containers: 'Kapsayıcılar', volumes: 'Birimler', buildCache: 'Derleme önbelleği' },
  dockerRow: (free, total) => `${total} içinden ${free} açılabilir`,
  dockerVolumes: 'Birimlerde veritabanı olabilir, bu yüzden komut önerilmiyor.',
  dockerWindows: 'Windows\'ta Docker diski silmeden sonra kendiliğinden küçülmez.',

  dialogTitle: (size) => `${size} silinecek`,
  dialogReview: (n) => `${n} öğeye önce bakman öneriliyordu:`,
  modeTrash: 'Çöp kutusuna taşı',
  modeTrashHint: 'Geri alabilirsin. Yer, çöp kutusunu boşaltınca açılır.',
  modePermanent: 'Kalıcı olarak sil',
  modePermanentHint: 'Yer hemen açılır. Geri alınamaz.',
  cancel: 'Vazgeç',
  close: 'Kapat',
  cleaning: 'Temizleniyor',
  cleanedTrash: (size) => `${size} çöp kutusuna taşındı`,
  cleanedPermanent: (size) => `${size} yer açıldı`,
  cleanedNothing: 'Hiçbir şey silinmedi',
  cleanedSome: (n) => `${n} klasör silinemedi:`,
  cleanFailed: 'Temizlik başlatılamadı',
  historyFailed: 'Geçmiş kaydı yazılamadı',

  historyTitle: 'Geçmiş',
  historyTotal: (size) => `Bugüne kadar ${size} temizledin.`,
  historyEmpty: 'Henüz temizlik yapmadın. Yaptıkların burada listelenir.',
  historyItems: (n) => `${n} klasör`,

  settingsTitle: 'Ayarlar',
  language: 'Dil',
  theme: 'Görünüm',
  system: 'Sistemle aynı',
  light: 'Açık',
  dark: 'Koyu',
  defaultMode: 'Silme biçimi',
  excluded: 'Atlanan klasörler',
  excludedEmpty: 'Hiçbir klasör atlanmıyor.',
  remove: 'Kaldır',
  neverTitle: 'Hiçbir zaman silinmeyenler',
  neverItems: [
    'Git\'in izlediği dosyaların bulunduğu klasörler',
    'Kaynak kodu, ayar dosyaları ve kilit dosyaları',
    'Belgeler, Masaüstü gibi kişisel klasörler ve sistem klasörleri',
    'O anda bir programın kullandığı klasörler',
  ],
  saveFailed: 'Ayarlar kaydedilemedi',

  age: (days) => {
    if (days === null) return 'tarih yok';
    if (days === 0) return 'bugün';
    if (days < 60) return `${days} gün önce`;
    if (days < 730) return `${Math.floor(days / 30)} ay önce`;
    return `${Math.floor(days / 365)} yıl önce`;
  },
  olderThan: (days) => {
    if (days < 60) return `${days} günden`;
    if (days < 730) return `${Math.floor(days / 30)} aydan`;
    return `${Math.floor(days / 365)} yıldan`;
  },

  kind: {
    dependencies: 'Paketler',
    build: 'Derleme çıktısı',
    cache: 'Önbellek',
    toolchain: 'Araç sürümleri',
    dead: 'Kullanılamayan',
  },

  safety: { safe: 'Güvenli', review: 'Önce bak', protected: 'Korunuyor' },

  reason: (r) => {
    switch (r.code) {
      case 'trackedByGit': return `Git bu klasörde ${r.files} dosyayı izliyor, yani projenin parçası.`;
      case 'isRepository': return 'Bu klasör başlı başına bir git deposu.';
      case 'gitUnreadable': return 'Git bilgisi okunamadı, güvenli olduğu doğrulanamadı.';
      case 'notIgnored': return '.gitignore bu klasörü yok saymıyor. İçinde elle eklenmiş dosya olabilir.';
      case 'noGit': return 'Proje git kullanmıyor. İçine elle dosya koyduysan geri gelmez.';
      case 'noLockfile': return 'Paket listesi bulunamadı. Aynı sürümler geri gelmeyebilir.';
      case 'nestedRepo': return `İçinde ayrı bir git deposu var: ${r.path || '.git'}`;
      case 'deliverable': return `İçinde dağıtıma hazır bir paket var: ${r.path}`;
      case 'userData': return `İçinde veri dosyası var: ${r.path}`;
      case 'secret': return `İçinde anahtar ya da ortam dosyası var: ${r.path}`;
      case 'foreignFiles': return `İçinde araca ait olmayan bir şey var, senin dosyan olabilir: ${r.path}`;
      case 'mountInside': return `Altına başka bir disk ya da klasör bağlı, silmek onu da boşaltırdı: ${r.path}`;
      case 'brokenVenv': return `Çalışmıyor: dayandığı Python bu bilgisayarda yok (${r.home}).`;
      case 'missingSource': return `Kaynak klasörü artık yok: ${r.path}`;
      case 'missingWorkspace': return `Proje klasörü artık yok: ${r.path}`;
      case 'orphan': return 'Bu paketleri kullanan proje artık yok.';
      case 'openInTool': return 'Proje bir editörde açık görünüyor. Önce onu kapat.';
      case 'unreadable': return `${r.entries} öğe okunamadı, boyut eksik olabilir.`;
      case 'ruleNote': return '';
    }
  },

  status: (s, detail) => {
    switch (s) {
      case 'done': return 'Silindi';
      case 'partial': return 'Bir kısmı silindi. Kalanı kullanımda ya da silmek için iznin yok.';
      case 'inUse': return detail && !detail.includes('os error') ? `${detail} kullanıyor. Kapatıp yeniden dene.` : 'Bir program kullanıyor. Kapatıp yeniden dene.';
      case 'denied': return 'Silmek için iznin yok.';
      case 'changed': return 'Taramadan sonra değişmiş. Yeniden tara.';
      case 'refused': return 'Korunan bir klasör, dokunulmadı.';
      case 'missing': return 'Zaten silinmiş.';
      case 'noTrash': return 'Çöp kutusuna taşınamadı. Kalıcı silmeyi deneyebilirsin.';
      case 'failed': return detail ?? 'Bilinmeyen hata.';
      case 'cancelled': return 'Durdurulduğu için atlandı.';
    }
  },
};
