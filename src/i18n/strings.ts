/**
 * Bilingual UI copy. `fa` and `en` share the exact same key shape.
 */

export interface AtlasStudioStrings {
  appName: string;
  // Tabs
  tabDictation: string;
  tabSettings: string;
  tabHistory: string;
  tabModels: string;
  tabDiagnostics: string;
  tabLongTranscription: string;
  // States
  stateIdle: string;
  stateListening: string;
  stateProcessing: string;
  stateCommitting: string;
  // Dictation screen
  holdHint: string;
  toggleHint: string;
  pressToTalk: string;
  releaseToStop: string;
  startDictation: string;
  stopDictation: string;
  cancel: string;
  undo: string;
  insertText: string;
  partialTranscript: string;
  finalTranscript: string;
  editBeforeInsert: string;
  speakNow: string;
  inputLevel: string;
  speechDetected: string;
  waitingForSpeech: string;
  // Long transcription
  longTitle: string;
  longDescription: string;
  longStart: string;
  longPause: string;
  longResume: string;
  longStop: string;
  longNew: string;
  longExportText: string;
  longExportMarkdown: string;
  longCopy: string;
  longTitlePlaceholder: string;
  longEmpty: string;
  longListening: string;
  longPaused: string;
  longFinishing: string;
  longFinished: string;
  longDuration: string;
  longSegments: string;
  longPrivacy: string;
  longCopyDone: string;
  longExported: string;
  longStartFailed: string;
  longLive: string;
  longFinal: string;
  longSpeakerHint: string;
  // Onboarding
  dismiss: string;
  privacyCardTitle: string;
  privacyCardBody: string;
  persianCardTitle: string;
  persianCardBody: string;
  freeCardTitle: string;
  freeCardBody: string;
  // Settings
  settingsTitle: string;
  theme: string;
  themeDark: string;
  themeLight: string;
  language: string;
  languageFa: string;
  languageEn: string;
  zwnjPolicy: string;
  zwnjKeep: string;
  zwnjRemove: string;
  fillerRemoval: string;
  repeatedWordCleanup: string;
  autoPunctuation: string;
  dictationVadEnabled: string;
  dictationVadHint: string;
  hotkeys: string;
  pushToTalkHotkey: string;
  toggleHotkey: string;
  snippets: string;
  snippetWord: string;
  snippetExpansion: string;
  addSnippet: string;
  removeSnippet: string;
  snippetKeyPlaceholder: string;
  snippetValuePlaceholder: string;
  saveSettings: string;
  saved: string;
  saveFailed: string;
  settingsWarning: string;
  // Microphone + gain (TODO 55)
  microphone: string;
  inputDevice: string;
  systemDefaultDevice: string;
  deviceUnavailable: string;
  inputGain: string;
  gainNeutral: string;
  gainQuiet: string;
  gainManual: string;
  gainFactor: string;
  // Endpointing presets (TODO 79)
  detectionPreset: string;
  pausePreset: string;
  presetConservative: string;
  presetBalanced: string;
  presetSensitive: string;
  presetFast: string;
  presetPatient: string;
  hotkeyHint: string;
  searchSettings: string;
  noSettingsMatch: string;
  resetDefaults: string;
  // Model manager (TODO 239)
  installedModels: string;
  availableModels: string;
  noModelsInstalledHint: string;
  downloadModel: string;
  repairModel: string;
  cancelDownload: string;
  useModel: string;
  verifyModel: string;
  removeModel: string;
  activeModel: string;
  modelInstalled: string;
  modelCancelled: string;
  modelActivated: string;
  modelVerified: string;
  modelRemoved: string;
  statusDownloading: string;
  statusIncomplete: string;
  statusCorrupted: string;
  statusIncompatible: string;
  commercialYes: string;
  commercialNo: string;
  // Settings search aliases (F-UI-045). Not shown anywhere: extra keywords that
  // should find a card even though they are not one of its visible labels — the
  // acceptance queries `hotkey` and `مدل` match no label on their own, and a
  // user types the word they know, not the word we happened to print.
  searchAliasGeneral: string;
  searchAliasMicrophone: string;
  searchAliasHotkeys: string;
  searchAliasSnippets: string;
  searchSeeModels: string;
  // Microphone test (TODO 66)
  micTestTitle: string;
  micTestHint: string;
  micTestOpen: string;
  micTestRecord: string;
  micTestRecordAgain: string;
  micTestPlay: string;
  micTestPlaying: string;
  micTestSave: string;
  micTestDelete: string;
  micTestSaved: string;
  micTestDeleted: string;
  micTestPeak: string;
  micTestClipping: string;
  micTestNoClipping: string;
  micTestSilent: string;
  micTestFellBack: string;
  close: string;
  // History
  historyTitle: string;
  clearHistory: string;
  emptyHistory: string;
  insertedBadge: string;
  // Models
  modelsTitle: string;
  license: string;
  commercialUse: string;
  yes: string;
  no: string;
  sizeMb: string;
  status: string;
  installed: string;
  notInstalled: string;
  defaultModel: string;
  // Diagnostics
  diagnosticsTitle: string;
  devices: string;
  noDevices: string;
  eventLog: string;
  noEvents: string;
  engineState: string;
  // VAD diagnostics (F-VAD-071)
  vadBackend: string;
  vadBackendLabel: string;
  vadModelRevision: string;
  vadFrameSamples: string;
  vadThreshold: string;
  vadPreRoll: string;
  vadInferenceLatency: string;
  vadFramesProcessed: string;
  vadNotMeasured: string;
  // Endpointing diagnostics (TODO 79)
  endpointPresets: string;
  endpointMinSpeech: string;
  endpointMinSilence: string;
  endpointMaxUtterance: string;
  endpointPreRoll: string;
  // Feedback
  inserted: string;
  undoDone: string;
  undoEmpty: string;
  // App status
  version: string;
  platform: string;
  privacyMode: string;
  networkLocked: string;
  defaultDevice: string;
  channels: string;
  sampleRate: string;
}

export const fa: AtlasStudioStrings = {
  appName: "شنویس",
  tabDictation: "دیکته",
  tabSettings: "تنظیمات",
  tabHistory: "تاریخچه",
  tabModels: "مدل‌ها",
  tabDiagnostics: "عیب‌یابی",
  tabLongTranscription: "رونویسی طولانی",
  stateIdle: "آماده",
  stateListening: "در حال گوش دادن",
  stateProcessing: "در حال پردازش",
  stateCommitting: "در حال ثبت",
  holdHint: "برای دیکته، دکمه را نگه دارید و صحبت کنید؛ با رها کردن، متن ثبت می‌شود.",
  toggleHint: "برای شروع و توقف دیکته، روی دکمه کلیک کنید.",
  pressToTalk: "برای صحبت نگه دارید",
  releaseToStop: "برای پایان، رها کنید",
  startDictation: "شروع دیکته",
  stopDictation: "توقف دیکته",
  cancel: "انصراف",
  undo: "واگردانی آخرین دیکته",
  insertText: "درج متن",
  partialTranscript: "متن زنده",
  finalTranscript: "متن نهایی",
  editBeforeInsert: "قبل از درج، متن را ویرایش کنید.",
  speakNow: "حالا صحبت کنید…",
  inputLevel: "سطح ورودی صدا",
  speechDetected: "گفتار شناسایی شد",
  waitingForSpeech: "در انتظار گفتار",
  longTitle: "رونویسی طولانی",
  longDescription: "برای جلسه، ویزیت یا گفت‌وگوی طولانی ضبط و رونویسی کنید؛ گوینده‌ها با مدل صدای آفلاین جدا می‌شوند.",
  longStart: "شروع رونویسی",
  longPause: "مکث",
  longResume: "ادامه",
  longStop: "پایان جلسه",
  longNew: "جلسه جدید",
  longExportText: "خروجی متن",
  longExportMarkdown: "خروجی Markdown",
  longCopy: "کپی متن",
  longTitlePlaceholder: "عنوان جلسه (اختیاری)",
  longEmpty: "با شروع صحبت، متن جلسه اینجا ظاهر می‌شود.",
  longListening: "در حال گوش دادن",
  longPaused: "مکث شده",
  longFinishing: "در حال نهایی‌سازی",
  longFinished: "جلسه پایان یافت",
  longDuration: "مدت",
  longSegments: "بخش",
  longPrivacy: "رونویسی کاملاً آفلاین است و چیزی از دستگاه خارج نمی‌شود.",
  longCopyDone: "متن کپی شد",
  longExported: "فایل خروجی آماده شد",
  longStartFailed: "شروع رونویسی ناموفق بود",
  longLive: "متن زنده",
  longFinal: "متن ثبت‌شده",
  longSpeakerHint: "برچسب گوینده‌ها پس از هر بخش اضافه می‌شود",
  dismiss: "رد کردن",
  privacyCardTitle: "حریم خصوصی آفلاین",
  privacyCardBody: "همه پردازش صدا روی همین دستگاه انجام می‌شود؛ هیچ صدایی به اینترنت ارسال نمی‌شود.",
  persianCardTitle: "ورودی گفتاری چندزبانه",
  persianCardBody: "دیکته فارسی و انگلیسی با پشتیبانی کامل راست‌به‌چپ، نیم‌فاصله هوشمند و علائم نگارشی خودکار.",
  freeCardTitle: "نامحدود و رایگان",
  freeCardBody: "بدون اشتراک، بدون محدودیت و بدون نیاز به اینترنت. هرچقدر بخواهید دیکته کنید.",
  settingsTitle: "تنظیمات",
  theme: "پوسته",
  themeDark: "تیره",
  themeLight: "روشن",
  language: "زبان",
  languageFa: "فارسی",
  languageEn: "English",
  zwnjPolicy: "خط‌مشی نیم‌فاصله",
  zwnjKeep: "حفظ نیم‌فاصله",
  zwnjRemove: "حذف نیم‌فاصله",
  fillerRemoval: "حذف کلمات پرکننده (مثلاً، یعنی)",
  repeatedWordCleanup: "حذف تکرارهای ناخواسته",
  autoPunctuation: "علائم نگارشی خودکار",
  dictationVadEnabled: "تشخیص خودکار گفتار در دیکته",
  dictationVadHint:
    "در حالت خاموش (پیشنهادی)، دیکته تا زمانی که خودتان آن را متوقف کنید ادامه دارد. با روشن کردن این گزینه، شنوی می‌تواند هنگام سکوت، متن را خودکار مکث و بخش‌بندی کند؛ حساسیت‌های بالا فقط در همین حالت استفاده می‌شوند.",
  hotkeys: "میانبرها",
  pushToTalkHotkey: "میانبر فشار-و-صحبت",
  toggleHotkey: "میانبر کلید-و-توقف",
  snippets: "متن‌های آماده",
  snippetWord: "کلمه کلیدی",
  snippetExpansion: "متن جایگزین",
  addSnippet: "افزودن",
  removeSnippet: "حذف",
  snippetKeyPlaceholder: "مثلاً «سلام»",
  snippetValuePlaceholder: "متن کامل…",
  saveSettings: "ذخیره تنظیمات",
  saved: "ذخیره شد",
  saveFailed: "ذخیره نشد",
  settingsWarning: "هشدار تنظیمات",
  microphone: "میکروفون",
  inputDevice: "دستگاه ورودی",
  systemDefaultDevice: "پیش‌فرض سیستم",
  deviceUnavailable: "در دسترس نیست",
  inputGain: "بهره ورودی",
  gainNeutral: "بدون تغییر",
  gainQuiet: "تقویت خودکار برای صدای کم",
  gainManual: "دستی",
  gainFactor: "ضریب (۰.۲۵ تا ۴)",
  detectionPreset: "حساسیت تشخیص شروع گفتار",
  pausePreset: "حساسیت مکث برای پایان‌دهی",
  presetConservative: "محتاط (تشخیص آهسته، دقت بیشتر)",
  presetBalanced: "متوازن",
  presetSensitive: "حساس (تشخیص سریع، پایان‌دهی سریع‌تر)",
  presetFast: "سریع (مکث کوتاه)",
  presetPatient: "صبور (مکث طولانی)",
  hotkeyHint: "مثال: Ctrl+Shift+Space — میانبر باید حداقل یک کلید تغییردهنده داشته باشد.",
  searchSettings: "جست‌وجو در تنظیمات…",
  noSettingsMatch: "تنظیمی با این عبارت پیدا نشد.",
  resetDefaults: "بازگشت به پیش‌فرض‌ها",
  installedModels: "مدل‌های نصب‌شده",
  availableModels: "مدل‌های قابل دریافت",
  noModelsInstalledHint: "هنوز مدلی نصب نشده است. یکی از مدل‌های زیر را دریافت کنید تا دیکته فعال شود.",
  downloadModel: "دریافت",
  repairModel: "تعمیر دریافت",
  cancelDownload: "لغو دریافت",
  useModel: "استفاده از این مدل",
  verifyModel: "بررسی سلامت",
  removeModel: "حذف",
  activeModel: "فعال",
  modelInstalled: "مدل نصب و فعال شد.",
  modelCancelled: "دریافت لغو شد؛ فایل‌های ناقص برای ادامه نگه داشته شدند.",
  modelActivated: "مدل فعال شد.",
  modelVerified: "همه فایل‌ها سالم هستند.",
  modelRemoved: "مدل حذف شد.",
  statusDownloading: "در حال دریافت",
  statusIncomplete: "ناقص",
  statusCorrupted: "آسیب‌دیده",
  statusIncompatible: "ناسازگار",
  commercialYes: "استفاده تجاری: مجاز",
  commercialNo: "استفاده تجاری: غیرمجاز",
  // Aliases include the English words a bilingual user reaches for on a Persian
  // UI (hotkey, shortcut, mic) and the Persian words we never printed (مدل,
  // پوسته, صدا), so the term they know finds the card either way.
  searchAliasGeneral: "عمومی ظاهر پوسته تم زبان نیم‌فاصله املا نقطه‌گذاری theme language general appearance",
  searchAliasMicrophone: "صدا ورودی بهره میکروفن دستگاه آزمایش mic microphone audio input device gain test",
  searchAliasHotkeys: "میانبر کلید صفحه‌کلید فشار و صحبت hotkey shortcut key keyboard push to talk",
  searchAliasSnippets: "قطعه کوتاه‌نوشت جایگزینی متن snippet expansion replacement",
  // `مدل` is one of the acceptance queries but models are a separate tab, not a
  // settings card. Pointing there is honest; silently matching an unrelated card
  // would not be.
  searchSeeModels: "تنظیمات مدل در برگهٔ «مدل‌ها» است.",
  micTestTitle: "آزمایش میکروفون",
  micTestHint:
    "پس از شمارش سه‌ثانیه‌ای، پنج ثانیه با میکروفون و بهرهٔ ذخیره‌شده ضبط می‌شود. این ضبط در تاریخچه ذخیره نمی‌شود.",
  micTestOpen: "آزمایش میکروفون",
  micTestRecord: "شروع ضبط",
  micTestRecordAgain: "ضبط دوباره",
  micTestPlay: "پخش",
  micTestPlaying: "در حال پخش…",
  micTestSave: "ذخیره یک نسخه",
  micTestDelete: "حذف",
  micTestSaved: "نسخه ذخیره شد",
  micTestDeleted: "ضبط موقت حذف شد.",
  micTestPeak: "اوج",
  micTestClipping: "بریدگی",
  micTestNoClipping: "بدون بریدگی",
  micTestSilent: "سکوت کامل",
  micTestFellBack: "میکروفون ذخیره‌شده در دسترس نبود؛ از دستگاه پیش‌فرض استفاده شد و تنظیم شما تغییر نکرد.",
  close: "بستن",
  historyTitle: "تاریخچه",
  clearHistory: "پاک کردن تاریخچه",
  emptyHistory: "هنوز دیکته‌ای ثبت نشده است.",
  insertedBadge: "درج شد",
  modelsTitle: "مدل‌های زبانی",
  license: "مجوز",
  commercialUse: "استفاده تجاری",
  yes: "بله",
  no: "خیر",
  sizeMb: "حجم (MB)",
  status: "وضعیت",
  installed: "نصب‌شده",
  notInstalled: "نصب نشده",
  defaultModel: "پیش‌فرض",
  diagnosticsTitle: "عیب‌یابی",
  devices: "دستگاه‌های ورودی",
  noDevices: "دستگاهی پیدا نشد.",
  eventLog: "گزارش رویدادها",
  noEvents: "رویدادی ثبت نشده است.",
  engineState: "وضعیت موتور",
  vadBackend: "تشخیص گفتار (VAD)",
  vadBackendLabel: "موتور",
  vadModelRevision: "نسخه مدل",
  vadFrameSamples: "طول فریم",
  vadThreshold: "آستانه مثبت / منفی",
  vadPreRoll: "پیش‌ضبط",
  vadInferenceLatency: "تأخیر استنتاج",
  vadFramesProcessed: "فریم‌های پردازش‌شده",
  vadNotMeasured: "هنوز اندازه‌گیری نشده است.",
  endpointPresets: "پارامترهای پایان‌دهی (حل‌شده)",
  endpointMinSpeech: "حداقل گفتار برای تشخیص شروع",
  endpointMinSilence: "حداقل مکث برای پایان‌دهی",
  endpointMaxUtterance: "حداکثر طول هر دیکته",
  endpointPreRoll: "پیش‌ضبط",
  inserted: "متن درج شد",
  undoDone: "آخرین دیکته واگردانی شد",
  undoEmpty: "چیزی برای واگردانی وجود ندارد",
  version: "نسخه",
  platform: "پلتفرم",
  privacyMode: "حالت حریم خصوصی",
  networkLocked: "قفل شبکه",
  defaultDevice: "پیش‌فرض",
  channels: "کانال‌ها",
  sampleRate: "نرخ نمونه‌برداری",
};

export const en: AtlasStudioStrings = {
  appName: "AtlasStudio",
  tabDictation: "Dictation",
  tabSettings: "Settings",
  tabHistory: "History",
  tabModels: "Models",
  tabDiagnostics: "Diagnostics",
  tabLongTranscription: "Long transcription",
  stateIdle: "Idle",
  stateListening: "Listening",
  stateProcessing: "Processing",
  stateCommitting: "Committing",
  holdHint: "Hold the button while you speak; release to commit the text.",
  toggleHint: "Click the button to start and stop dictation.",
  pressToTalk: "Hold to speak",
  releaseToStop: "Release to finish",
  startDictation: "Start dictation",
  stopDictation: "Stop dictation",
  cancel: "Cancel",
  undo: "Undo last dictation",
  insertText: "Insert text",
  partialTranscript: "Live transcript",
  finalTranscript: "Final transcript",
  editBeforeInsert: "Edit the text before inserting it.",
  speakNow: "Speak now…",
  inputLevel: "Input level",
  speechDetected: "Speech detected",
  waitingForSpeech: "Waiting for speech",
  longTitle: "Long transcription",
  longDescription: "Capture a meeting, consultation, or extended conversation; local speaker embeddings label the dialog offline.",
  longStart: "Start transcription",
  longPause: "Pause",
  longResume: "Resume",
  longStop: "Finish session",
  longNew: "New session",
  longExportText: "Export text",
  longExportMarkdown: "Export Markdown",
  longCopy: "Copy text",
  longTitlePlaceholder: "Session title (optional)",
  longEmpty: "Your session transcript will appear here as you speak.",
  longListening: "Listening",
  longPaused: "Paused",
  longFinishing: "Finishing",
  longFinished: "Finished",
  longDuration: "Duration",
  longSegments: "Segments",
  longPrivacy: "Transcription stays offline; nothing leaves this device.",
  longCopyDone: "Text copied",
  longExported: "Export file ready",
  longStartFailed: "Could not start transcription",
  longLive: "Live text",
  longFinal: "Captured text",
  longSpeakerHint: "Speaker labels appear after each segment is finalized",
  dismiss: "Dismiss",
  privacyCardTitle: "Offline privacy",
  privacyCardBody: "All speech processing happens on this device; nothing is ever sent to the internet.",
  persianCardTitle: "Multilingual voice input",
  persianCardBody: "Persian and English dictation with full RTL support, smart half-space handling, and automatic punctuation.",
  freeCardTitle: "Unlimited and free",
  freeCardBody: "No subscriptions, no limits, no internet required. Dictate as much as you want.",
  settingsTitle: "Settings",
  theme: "Theme",
  themeDark: "Dark",
  themeLight: "Light",
  language: "Language",
  languageFa: "فارسی",
  languageEn: "English",
  zwnjPolicy: "ZWNJ policy",
  zwnjKeep: "Keep ZWNJ",
  zwnjRemove: "Remove ZWNJ",
  fillerRemoval: "Remove filler words (um, like)",
  repeatedWordCleanup: "Clean up unintended repeats",
  autoPunctuation: "Automatic punctuation",
  dictationVadEnabled: "Voice detection in Dictation",
  dictationVadHint:
    "When off (recommended), Dictation keeps listening until you stop it. When on, AtlasStudio can pause and split the text automatically during silence; the sensitivity options apply only then.",
  hotkeys: "Hotkeys",
  pushToTalkHotkey: "Push-to-talk hotkey",
  toggleHotkey: "Toggle hotkey",
  snippets: "Snippets",
  snippetWord: "Keyword",
  snippetExpansion: "Expansion",
  addSnippet: "Add",
  removeSnippet: "Remove",
  snippetKeyPlaceholder: "e.g. hello",
  snippetValuePlaceholder: "Full text…",
  saveSettings: "Save settings",
  saved: "Saved",
  saveFailed: "Not saved",
  settingsWarning: "Settings warning",
  microphone: "Microphone",
  inputDevice: "Input device",
  systemDefaultDevice: "System default",
  deviceUnavailable: "unavailable",
  inputGain: "Input gain",
  gainNeutral: "Neutral",
  gainQuiet: "Auto boost for quiet mics",
  gainManual: "Manual",
  gainFactor: "Factor (0.25–4)",
  detectionPreset: "Speech onset sensitivity",
  pausePreset: "Pause sensitivity",
  presetConservative: "Conservative (slower, more accurate)",
  presetBalanced: "Balanced",
  presetSensitive: "Sensitive (fast onset, quicker commit)",
  presetFast: "Fast (short pause)",
  presetPatient: "Patient (long pause)",
  hotkeyHint: "Example: Ctrl+Shift+Space — at least one modifier is required.",
  searchSettings: "Search settings…",
  noSettingsMatch: "No settings match that search.",
  resetDefaults: "Reset to defaults",
  installedModels: "Installed models",
  availableModels: "Available to download",
  noModelsInstalledHint:
    "No model installed yet. Download one below to enable dictation.",
  downloadModel: "Download",
  repairModel: "Repair download",
  cancelDownload: "Cancel download",
  useModel: "Use this model",
  verifyModel: "Verify files",
  removeModel: "Remove",
  activeModel: "Active",
  modelInstalled: "Model installed and activated.",
  modelCancelled: "Download cancelled; partial files kept for resume.",
  modelActivated: "Model activated.",
  modelVerified: "All files verified.",
  modelRemoved: "Model removed.",
  statusDownloading: "Downloading",
  statusIncomplete: "Incomplete",
  statusCorrupted: "Corrupted",
  statusIncompatible: "Incompatible",
  commercialYes: "Commercial use: allowed",
  commercialNo: "Commercial use: not allowed",
  searchAliasGeneral: "general appearance theme language zwnj spelling punctuation عمومی ظاهر پوسته زبان نیم‌فاصله",
  searchAliasMicrophone: "mic microphone audio input device gain test صدا ورودی بهره میکروفن دستگاه آزمایش",
  searchAliasHotkeys: "hotkey shortcut key keyboard push to talk میانبر کلید صفحه‌کلید",
  searchAliasSnippets: "snippet expansion replacement text قطعه کوتاه‌نوشت جایگزینی",
  searchSeeModels: "Model settings live in the Models tab.",
  micTestTitle: "Microphone test",
  micTestHint:
    "After a three-second countdown, records five seconds using your saved microphone and gain. This recording is never added to history.",
  micTestOpen: "Test microphone",
  micTestRecord: "Start recording",
  micTestRecordAgain: "Record again",
  micTestPlay: "Play",
  micTestPlaying: "Playing…",
  micTestSave: "Save a copy",
  micTestDelete: "Delete",
  micTestSaved: "Copy saved",
  micTestDeleted: "Temporary recording deleted.",
  micTestPeak: "Peak",
  micTestClipping: "Clipping",
  micTestNoClipping: "No clipping",
  micTestSilent: "Silent",
  micTestFellBack:
    "The saved microphone was unavailable, so the default device was used. Your preference was not overwritten.",
  close: "Close",
  historyTitle: "History",
  clearHistory: "Clear history",
  emptyHistory: "No dictations yet.",
  insertedBadge: "Inserted",
  modelsTitle: "Speech models",
  license: "License",
  commercialUse: "Commercial use",
  yes: "Yes",
  no: "No",
  sizeMb: "Size (MB)",
  status: "Status",
  installed: "Installed",
  notInstalled: "Not installed",
  defaultModel: "Default",
  diagnosticsTitle: "Diagnostics",
  devices: "Input devices",
  noDevices: "No devices found.",
  eventLog: "Event log",
  noEvents: "No events recorded yet.",
  engineState: "Engine state",
  vadBackend: "Voice activity detection",
  vadBackendLabel: "Backend",
  vadModelRevision: "Model revision",
  vadFrameSamples: "Frame size",
  vadThreshold: "Threshold (positive / negative)",
  vadPreRoll: "Pre-roll",
  vadInferenceLatency: "Inference latency",
  vadFramesProcessed: "Frames processed",
  vadNotMeasured: "Not measured yet.",
  endpointPresets: "Endpointing (resolved)",
  endpointMinSpeech: "Min speech to start",
  endpointMinSilence: "Min pause to commit",
  endpointMaxUtterance: "Max utterance",
  endpointPreRoll: "Pre-roll",
  inserted: "Text inserted",
  undoDone: "Last dictation undone",
  undoEmpty: "Nothing to undo",
  version: "Version",
  platform: "Platform",
  privacyMode: "Privacy mode",
  networkLocked: "Network locked",
  defaultDevice: "Default",
  channels: "Channels",
  sampleRate: "Sample rate",
};

export function getStrings(language: "fa" | "en"): AtlasStudioStrings {
  return language === "fa" ? fa : en;
}
