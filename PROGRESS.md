# Kibo — سجل التقدم

## الحالة
المرحلة: **1 — نواة المنتج (M1) منجَزة** + **2أ — الصفحات والإيموجي وسجل الحافظة منجَزة** (ADR-0005) + **2ب — مفاتيح التحكم: Tab/Delete والأسهم الأفقية منجَزة** (ADR-0006) + **2ج — محرك الترجمة و`kibo translate` بمزوّدات خادم منجَز** (ADR-0007) + **2د — لوحة الترجمة داخل النافذة، خدمات مجانية عبر الإنترنت فقط بلا محرك محلي** (ADR-0008) + **3أ — شريط اقتراحات الكلمات المحلي (مساعد الكتابة)** (ADR-0009) | آخر تحديث: 2026-12-26
- اعتُمدت الافتراضات بعد «أكمل المشروع»: Go للمرحلة 1، الرخصة GPL-3.0-or-later، GTK4، GNOME = partial.
- `PROMPT.md` ينتهي عند VO-08 (الأقسام 8–15 غير موجودة).

## المهام

### المرحلة 1 — M1 (المنتج الأولي)
- [x] مساحة عمل Cargo في الجذر: `kibo-core`، `kibo-platform`، `kibo-app` (bin `kibo`)، `exclude = ["spikes"]`، إصدار 0.1.0، رخصة GPL-3.0-or-later
- [x] `kibo-core::keys`: `text_for_keysym` (تفكيك `UFEF5..UFEFC` → لآ/لأ/لإ/لا؛ `UFEFB` → U+0644 U+0627)، `display_label` (دائرة منقّطة للتشكيل)، الصفوف الفيزيائية AD/AC/AB
- [x] `kibo-core::layout`: تحميل XKB عبر xkbcommon، نصوص الصفوف للمستويين 0/1، `LayoutId::from_system_name` (English (US)/Arabic/…) و`short_label`
- [x] `kibo-core::config`: JSON في `$XDG_CONFIG_HOME/kibo/config.json` (هوامش، always_on_top، layout_override)، تجاهل الحقول المجهولة ورفض القيم غير الصالحة
- [x] `kibo-platform`: `vkbd` (Wayland vkbd، keymap نصي + keymap تخطيط لأزرار التحكم)، `xtest` (X11)، `keymap_text`، `Injector` موحّد (`type_text` / `tap_control`)
- [x] `kibo-platform::probe`: `Capabilities` (جلسة، Wayland globals، X11 extensions، الصينية، RemoteDesktop portal)، اختيار backend، `doctor` نص/JSON، اختبارات وحدة للقرار؛ الميزات غير المنفَّذة في M1 (الحافظة، الترجمة، الإيموجي، مساعد الكتابة، الإدخال الصوتي) تُعلن `unsupported` بسبب «not implemented in this build» (`feature_supported`)
- [x] `kibo-platform::input_source`: Sway IPC (قراءة/تبديل؛ يفضّل لوحة غير افتراضية)، X11 XKB (`XkbGetState`/`XkbLatchLockState`)
- [x] `kibo-platform::tray`: `StatusNotifierItem` عبر ksni + أيقونة ARGB 22×22 (AR/EN/DE/…)
- [x] `kibo-app`: نافذة GTK4 (layer-shell على Wayland؛ إرشادات X11 بعد map مع استعادة تركيز النافذة السابقة تلقائيًا بعد أول map)، صفوف ديناميكية من التخطيط النشط، Shift مزلاج، Backspace/Enter كأحداث مفتاح، زر تبديل اللغة (تخطيط واحد → لا تبديل وهمي ورسالة في شريط الحالة)، مقبض سحب، إخفاء/إظهار يحفظ الموضع والتركيز (X11 عبر ICCCM iconify)، i18n ar/en
- [x] CLI: `show` (افتراضي) | `hide` | `toggle` | `quit` (مثيل واحد عبر GtkApplication/D-Bus + SimpleActions) | `doctor [--json]` | `translate` (غير مدعوم صراحةً، exit 2)
- [x] `--test-io` خفي: أسطر `KIBO keys_begin/key_geom/button/keys_end` وأوامر stdin
- [x] `scripts/test-m1-sway.sh` → PASS=47 FAIL=0 (`docs/verification/wsl-sway/m1-sway.log`) — يشمل تسليم Enter (`activations`)، والصينية مع watcher وهمي (`tray=registered`)
- [x] `scripts/test-m1-x11.sh` → PASS=46 FAIL=0 (`docs/verification/xvfb/m1-x11.log`) — يشمل استعادة التركيز بعد أول map، الاحتفاظ بالموضع والتركيز بعد hide/show، عدم سرقة التركيز بعد الإظهار، تخطيط واحد → `switch_failed single layout`
- [x] `scripts/check-product.sh` + `just check` + وظيفة `product` في CI
- [x] `LICENSE` (نص GPL-3.0 الرسمي)، ADR-0003 مقبول، ADR-0004 (المعمارية ونطاق M1)، README

### المرحلة 2أ — الصفحات والإيموجي والحافظة (ADR-0005)
- [x] `kibo-core::pages`: صفحة أرقام/رموز (3×10 مفاتيح ASCII) و32 إيموجي (4×8) كبيانات ثابتة + اختبارات
- [x] `kibo-core::history`: `push_history` (آخر 8، بلا تكرار، الأحدث أولًا) و`summarize` لعنوان الزر + اختبارات
- [x] `kibo-platform::clipboard`: مراقب بلا تركيز في خيط مستقل — Wayland `zwlr_data_control_manager_v1`، X11 XFixes؛ أحداث `Text`/`Error`؛ `choose()` مصدر وحيد لقرار الـ backend (يستخدمه التطبيق و`doctor`)؛ حد 2000 حرف ورفض الأكبر برسالة؛ Wayland يقرأ حتى 8001 بايت فقط ثم يرفض ويُسقط عروض primary selection؛ X11 يكتشف `INCR` من نوع الخاصية المُسترجَعة ويرفضه برسالة، ويعيد المحاولة عند وصول نسخ أثناء الجلب
- [x] `kibo-app`: صفحات `letters`/`symbols`/`emoji`/`clipboard` وأزرار `123`/`abc` و`😀` و`📋` في شريط الأدوات؛ بناء الصفوف حسب الصفحة (`specs.rs`)؛ وحدة `clipboard.rs` لفريق الأحداث والسجل؛ أخطاء المراقبة/الفراغ في شريط الحالة؛ النصوص متعددة الأسطر تُكتب بإرسال Enter بين الأسطر وtab→مسافة؛ عرض أدنى ثابت للنافذة (768) كي لا تضيق الصفحات؛ أوامر i18n جديدة
- [x] `--test-io`: سطر `KIBO page name=<page>` وأزرار `mode`/`emoji`/`clip` في كتلة الهندسة؛ `scripts/m1-geom.py` يدعم الوضع `page`
- [x] `KIBO ready ... clipboard=<wlr-data-control|x11-xfixes|unavailable>`؛ `doctor`: `clipboard watch` و`emoji panel` صادقان حسب البيئة
- [x] `scripts/test-m1-sway.sh` → PASS=72 FAIL=0 (المرحلة D: صفحات، إيموجي، حافظة عبر `wl-copy`، متعدد الأسطر، حدّ الحجم، `⌫` واحد في صفحة الرموز)
- [x] `scripts/test-m1-x11.sh` → PASS=63 FAIL=0 (صفحات، إيموجي، حافظة عبر `xclip`، خطأ >2000 حرف، رفض INCR 1.2MB والتعافي بعده، متعدد الأسطر)

### المرحلة 2ب — مفاتيح التحكم (ADR-0006)
- [x] `kibo-platform::inject::ControlKey`: `Tab` (15)، `Left` (105)، `Right` (106)، `Delete` (111) إضافة إلى `Backspace` (14) و`Enter` (28)، مع `name()` موحّد لسجل `KIBO key control=<name>`؛ اختبارا وحدة لأكواد evdev والأسماء، واختبار keysyms لتخطيط `us` المُصرَّف (Tab/Delete/Left/Right/BackSpace/Return)
- [x] `kibo-app`: `KeyKind::Control(ControlKey)` بدل `Backspace`/`Enter` المنفصلين؛ صف رابع في صفحة الحروف فقط (`⇥` `←` `→` `⌦`)؛ رموز المفاتيح ثوابت محايدة اللغة في `specs.rs`؛ أحجام أزرار (Shift/Tab/Left/Right 52، Backspace/Delete 56، Enter 64، المسافة 200)
- [x] `spikes/harness/python/field_gtk.py`: الحقل داخل `Gtk.Box` مع زر تالٍ، وعدّاد `entry_focus_out` عبر `Gtk.EventControllerFocus` لملاحظة تسليم Tab
- [x] `scripts/test-m1-sway.sh` → PASS=80 FAIL=0 (المرحلة A: Left+Delete، Right، Tab، بقاء `focus_cycles=1`)
- [x] `scripts/test-m1-x11.sh` → PASS=72 FAIL=0 (نفس التغطية مع `getwindowfocus` و`focus_cycles` ثابت؛ توقف مالك `xclip` الكبير قبل نسخ التعافي)
- [ ] الأسهم العلوية/السفلية وتكرار الضغط (repeat) — مؤجَّلة (لا يمكن التحقق منها في حقل GTK أحادي السطر)

### المرحلة 2ج — الترجمة: المحرك وCLI (ADR-0007)
- [x] `kibo-core::translate`: 16 لغة بأسماء عربية/إنجليزية؛ كشف محلي عربي/لاتيني فقط (غير ذلك → `--from`)؛ `clean_input`؛ `clean_output` (سطر جديد→مسافة، حذف محارف التحكم، دمج الفراغات، حد 5000 حرف)؛ `split_chunks` بحد بايت دون قطع محارف؛ `TranslationProvider` trait؛ `TranslateError` بأسباب واضحة؛ تحقق إعدادات الترجمة في `config`
- [x] `kibo-platform::translate`: `run()` موحّد (تحقق، لغتان، موافقة، تنظيف الرد)؛ `validate_endpoint` (HTTPS دائمًا، HTTP للـ localhost فقط، بلا credentials)؛ `url_encode`؛ `provider_from_config`؛ مزوّدان: `libretranslate` (POST JSON لخادم المستخدم)، `mymemory` (GET، تقسيم ≤450 بايت، فحص `responseStatus` وتحذيرات الحصة كرفض صريح)؛ نقل `ureq 2.12` TLS (rustls) بمهلة 8 ثوانٍ وحد رد 256 KiB وبلا تتبّع تحويلات (`redirects(0)`) مع seam للاختبار
- [x] `kibo translate`: نص من الوسائط أو stdin، `--from/--to/--provider/--url/--allow-network/--json`؛ إعدادات `translation` في `config.json` (provider, libretranslate_url, source, target, network_consent)؛ رفض مزوّد الشبكة بلا موافقة قبل أي طلب؛ أخطاء برمز خروج 2
- [x] `doctor`: سطر `translation` = `partial` (CLI بمزوّدات خادم، بلا محرك محلي أو لوحة) واختبارات محدّثة
- [x] `scripts/test-translate.sh` → PASS=26 FAIL=0 مقابل خادم LibreTranslate وهمي (`scripts/mock-libretranslate.py`، بلا إنترنت): موافقة، طلب JSON صحيح، كشف تلقائي، اتجاه صريح، رفض المدخلات الخاطئة والروابط الممنوعة، عدم تتبّع التحويل 302، فشل فوري بلا انتظار stdin عند نقص المزوّد، خطأ الخادم، stdin، JSON، تدفق `config.json`، سطر doctor
- [ ] لوحة الترجمة في النافذة (TL-01..TL-08) والمحرك المحلي Bergamot وتنزيل النماذج (TL-11/TL-16) والمزوّدات الإضافية وbackoff/الكاش

### المرحلة 2د — لوحة الترجمة داخل النافذة (ADR-0008)
- [x] قرار المستخدم: **لا ترجمة محلية**؛ الاعتماد على الخدمات المجانية عبر الإنترنت فقط — أُلغي Bergamot/تنزيل النماذج نهائيًا؛ المزوّد الافتراضي `mymemory` (خدمة مجانية) مع موافقة صريحة قبل أول طلب (`network_consent=false` افتراضيًا، و`provider: null` يعطّل الترجمة برسالة واضحة)؛ `doctor` صار: online services only + panel + CLI، `partial`، ما زال يذكر «no local engine by design»
- [x] زر `🌐` في شريط الأدوات يفتح/يغلق لوحة الترجمة (TL-01): لغة الهدف من `translation.target`، سطر مخزن مقصوص بـ ellipsis، زر «ترجم»، زر إغلاق `✕`؛ إعادة بناء الصفوف وكتلة هندسة جديدة عند الفتح/الإغلاق؛ زر `tr` في `KIBO button name=tr`
- [x] أثناء فتح اللوحة تُستهلك النقرات في مخزن اللوحة بلا حقن (TL-02): نص يضيف حتى 1000 محرف، `⌫` يحذف سكالر يونيكود، `⏎`/زر «ترجم» يبدأ الطلب، `⇥/←/→/⌦` تُتجاهل مع سطر log، `⇧` يُستهلك؛ مفاتيح الصفحات الأخرى تضيف نصها
- [x] خيط خلفي + poller كل 80ms عبر نفس `translate::run` (كشف تلقائي، موافقة `translation.network_consent`، مهلة 8s، تنظيف الرد)؛ عند النجاح يُحقن النص في التطبيق المركّز بلا Enter وبلا لمس الحافظة، يُفرَّغ المخزن، ويُسجَّل `inserted=true`؛ عند الفشل يبقى النص + رسالة واضحة + `KIBO translate error=...`؛ إغلاق اللوحة يبطل الطلبات الجارية عبر `translator_seq`، وأي تعديل على المخزن أثناء طلب جارٍ يلغيه أيضًا (`cancelled=edit`)؛ أزرار اللوحة `tr_run`/`tr_close` تُعلن في الهندسة أثناء الفتح؛ زر `✕` له تلميحه الخاص
- [x] `scripts/test-m1-sway.sh` → PASS=90 FAIL=0 (المرحلة A: فتح اللوحة، الكتابة فيها دون تسريب للتطبيق، طلب واحد chars=5، نتيجة الخادم الوهمي en→ar أُدرجت، activations ثابتة، جسم الطلب، التركيز، الإغلاق، عودة الحقن)
- [x] `scripts/test-m1-x11.sh` → PASS=82 FAIL=0 (نفس التغطية بمصدر عربي مرحبا ar→en مع getwindowfocus وfocus_cycles ثابت)
- [x] `scripts/test-m1-sway.sh` → PASS=99 FAIL=0 (يضيف: زر «ترجم» يبدأ الطلب، خطأ الخادم 400 يظهر ولا يحقن ولا يرسل Return، تعديل المخزن يلغي الطلب البطيء فلا يصل رده، `inserted=true` يبقى 1، زر `✕` يغلق اللوحة والحقن يعود، والمزوّد الافتراضي MyMemory يطلب الموافقة)
- [x] اختيار لغة الهدف وتبديل الاتجاه (TL-10) و[حفظهما](config): زر `→ XX` يفتح صفحة `languages` (16 لغة 4×4 بأسماء الواجهة)؛ اختيار لغة يضبط `translation.target` ويحفظ في `config.json` ويعود لصفوف الحروف؛ `Config::save` يستبدل قسمي `keyboard` و`translation` ويُبقي الحقول العليا المجهولة؛ زر `⇄` يبدّل المصدر/الهدف (المصدر من الإعدادات أو من كشف نص اللوحة)، يفرّغ المخزن ويحفظ، ويفشل برسالة واضحة (`swap_failed source unknown|same language`) عند تعذر التبديل؛ أزرار `tr_target`/`tr_swap` في الهندسة أثناء فتح اللوحة؛ قرار التبديل دالة نقية `swap_direction` في kibo-core؛ `⇄` واختيار اللغة يلغيان أي طلب جارٍ (`cancelled=edit`) ويمسحان شريط الحالة عند النجاح؛ إغلاق اللوحة على صفحة اللغات يعيد إلى صفحة الحروف؛ الحفظ ذرّي (`config.json.tmp` ثم rename) ويرفض الكتابة فوق ملف تالف بدل محوه
- [ ] اختيار لغة المصدر يدويًا/بحث ومفضلة اللغات/معاينة/تراجع/كتابة بلوحة فعلية/صوت (TL-05..TL-10)؛ تحقق من هوية الهدف بين الطلب والإدراج؛ حماية حقول حساسة؛ backoff 429؛ إلغاء خيط الطلب عند الإغلاق (حاليًا تُهمل النتيجة فقط)

### المرحلة 3أ — مساعد الكتابة: اقتراحات الكلمات (ADR-0009)
- [x] `kibo-core::suggest`: قائمتا كلمات مدمجتان (EN 305، AR 279) مرتّبتان وفريدتان؛ `suggestions_for(prefix, max)` (بادئة ≥ حرفين، 3 اقتراحات كحد أقصى؛ لاتينية بلا حساسية لحالة الأحرف وتُعاد صغيرة؛ عربية بمطابقة تامة بعد تجاهل التشكيل والتطويل؛ الأطول أولًا ثم أبجديًا؛ غير ذلك لا شيء)؛ `WordTracker` يتتبع الكلمة من نقرات Kibo (حرف يضيف، `⌫` يحذف، مسافة/ترقيم/إيموجي/تحكم/تبديل صفحة/فتح-إغلاق اللوحة/نتيجة ترجمة تنهي الكلمة، الحركات العربية تُتجاهل، سقف 40 محرفًا)
- [x] `kibo-app::assist`: شريط اقتراحات بثلاث خانات ثابتة (210×34) دائم الحضور ولا يغير ارتفاع النافذة (تسمية فارغة وغير حساس عند لا اقتراح)؛ الاقتراحات تُحسب وتُعرض في صفحة الحروف فقط وبلا لوحة ترجمة (الخانات تبقى فارغة في غير ذلك)؛ `KIBO button name=sugg0..2` في كل كتلة هندسة؛ النقر يكتب الأحرف الناقصة فقط عبر `inject_text` ويُسجّل `KIBO suggest accept word="..." chars=<n> inserted=true|false` ويحدّث الكلمة؛ إعداد `keyboard.suggestions` (افتراضي true)؛ تبديل اللغة بزر `lang` ينهي الكلمة المتتبعة؛ `⌫` فوق حركة عربية يزيل الحركة فقط ويُبقي الحرف (النص الخام محفوظ في `WordTracker`)؛ قوائم الكلمات مضغوطة 8 كلمات/سطر (`#[rustfmt::skip]`)
- [x] `doctor`: `writing aid` = `partial` (اقتراحات كلمات محلية من قائمة مدمجة إنجليزية + عربية؛ بلا تصحيح تلقائي/نحو/قاموس شخصي) و`voice input` يبقى `unsupported`؛ تحديث الاختبارات
- [x] إحكام 3أ: `completion_suffix(typed, suggestion)` في `kibo-core::suggest` (لاحقة القبول تتبع حالة البادئة: `HEL`→`HELLO`، `Hel`→`Hello`، `hel`→`hello`، والمختلطة `hEL`→`hELlo`، والأرقام لا تكبّر؛ اختبار وحدة)؛ `WordTracker::accept_suggestion` يلحق اللاحقة بالكلمة والنص الخام معًا (`مَر` + `مرحبا` → raw `مَرحبا`) ويحترم سقف 40؛ سجل الفشل والقبول يستخدمان الكلمة المكتملة؛ فحص الحروف العربية/اللاتينية مشترك مع `kibo-core::translate` بدل تكراره؛ اختبار Sway لبادئة كبيرة (`⇧ H e l` + `sugg1` → `Hello` وسجل `word="Hello"`)؛ اختبار Sway للمرحلة B2 (`keyboard.suggestions=false` في `config.json`: الشريط فارغ والنقر على `sugg0` لا يحقن ولا يسجّل)
- [x] `scripts/test-m1-sway.sh` → PASS=121 FAIL=0 (إنجليزي: `hell` + `sugg0` → `hello` مع السجل؛ الخانة الثانية `he` + `sugg1` → `hello`؛ `⌫` يحدّث الاقتراح؛ خانة فارغة بعد نقطة لا تحقن؛ بادئة كبيرة `⇧ H e l` + `sugg1` → `Hello`؛ عربي: فتحة + نقطة + `مرح` + `sugg0` → `مرحبا` مع السجل؛ B2: `keyboard.suggestions=false` يعطل الشريط فعليًا)
- [x] `scripts/test-m1-x11.sh` → PASS=90 FAIL=0 (عربي في تخطيط `ara`: `مرح` → `مرحبا` مع السجل وبقاء التركيز؛ تبديل اللغة بعد كتابة `hel` ينهي الكلمة المتتبعة فلا يحقن `sugg0` اقتراحًا إنجليزيًا قديمًا)
- [ ] تصحيح تلقائي/نحو/ترقيم/قاموس شخصي/تعلم/فلتر ألفاظ (WA-03..WA-08)؛ Hunspell/Enchant؛ اقتراحات لما يُلصق خارج Kibo؛ اختبار تكاملي لفشل الحقن في `accept` وتوسيع كلمة مقبولة لواجهة

### المرحلة 0 — إثبات الجدوى (مكتملة)
- [x] تهيئة بيئة WSL2 Ubuntu 24.04 (Rust 1.99.1، Sway 1.9 headless، Xvfb+openbox، gtk4-layer-shell 1.3.0 من المصدر)
- [x] `kibo-inject` (Wayland vkbd + X11 XTest + مؤشر وهمي)، `kibo-overlay`، `kibo-probe`، `kibo-sni`، `kibo-clip`، `kibo-inputsrc`، `kibo-atspi`
- [x] S1–S8 على Sway headless وXvfb+openbox (سجلات في `docs/verification/`): inject 10/10، overlay 15/15، inputsrc-sway 4/4، x11-spike 25/25، sni 12/12، clip، atspi، probe
- [x] `docs/platform-support.md`، ADR-0001، ADR-0002، `docs/external-phase0.md`، `scripts/phase0-collect.sh`
- [x] `just check` للمرحلة 0 (`docs/verification/check-spikes.log`)

### غير منفَّذ بعد (مراحل لاحقة — M2+)
- [ ] Tرجمة: اختيار اللغة والتبديل/المعاينة/التراجع (TL-05..TL-10)، تحقق هوية الهدف، الكتابة بلوحة فعلية، حماية الحقول الحساسة، backoff 429/كاش/إلغاء، مزوّدون إضافيون؛ **لا محرك محلي (مُلغى بقرار المستخدم)**
- [ ] مساعد الكتابة: التصحيح التلقائي، التشكيل التلقائي، النحو/تدقيق، القاموس الشخصي، فلتر الألفاظ (WA-03..WA-08) — اقتراحات الكلمات نُفّذت في 3أ (ADR-0009)
- [ ] الإدخال الصوتي (whisper/onnx)
- [ ] الأسهم العلوية/السفلية (Up/Down)، مفاتيح مكررة (repeat)، Home/End/PageUp/PageDown
- [ ] شاشة إعدادات/سمات/حجم خط/شفافية
- [ ] مراقبة تغيير التخطيط الخارجي (watch) وتحديث الصينية عند التبديل
- [ ] حقن Wayland عبر RemoteDesktop portal / libei (GNOME/KDE) — GNOME/KDE = partial
- [ ] محوّل Hyprland
- [ ] إصدار .deb/AppImage وتوقيع/حزم

### اختبارات خارج WSL (غير مُتحقَّق)
- [ ] GNOME Wayland (S1–S8، حقن portal) — يلزم جهاز حقيقي
- [ ] KDE Wayland (S1–S8، `ext-data-control`، `org.kde.keyboard`) — يلزم جهاز حقيقي
- [ ] Hyprland — يلزم جهاز حقيقي
- [ ] Sway حقيقي بلوحة مفاتيح فعلية ولوحة صينية حقيقية
- [ ] Qt وChromium على Wayland؛ شاشة لمس حقيقية
- [ ] لوحة صينية حقيقية (KDE/waybar/امتداد GNOME)

## آخر أوامر ونتائجها
- `bash scripts/check-product.sh` → fmt OK، clippy `-D warnings` بلا تحذيرات، اختبارات الوحدة كلها ناجحة (kibo-core 43، kibo-platform 32، kibo-app 6)، بناء `kibo` ناجح (`docs/verification/check-product.log`)
- `bash scripts/test-m1-sway.sh` → PASS=121 FAIL=0 (`docs/verification/wsl-sway/m1-sway.log`)
- `bash scripts/test-m1-x11.sh` → PASS=90 FAIL=0 (`docs/verification/xvfb/m1-x11.log`)
- `bash scripts/test-translate.sh` → PASS=28 FAIL=0 (`docs/verification/translate/translate.log`)
- `bash scripts/check-spikes.sh` → fmt OK، clippy بلا تحذيرات، اختبارات النماذج ناجحة (`docs/verification/check-spikes.log`)
- اختبارات المرحلة 0 التكاملية: inject 10/10، overlay 15/15، inputsrc-sway 4/4، x11-spike 25/25، sni 12/12، clip، atspi، probe (السجلات في `docs/verification/`)

## قرارات
- ADR-0001 (مقبول): الاختيار بفحص القدرة؛ `virtual-keyboard-v1` على wlroots، XTest على X11؛ RemoteDesktop portal غير منفَّذ؛ تحويل `UFEFB` → U+0644 U+0627؛ اتصال vkbd دائم؛ لا uinput/ydotool.
- ADR-0002 (مقبول): GTK4 + gtk4-layer-shell 1.3.0 (من المصدر على Ubuntu 24.04) + gdk4-x11/x11rb؛ إزالة `WM_TAKE_FOCUS` و`WM_HINTS.input=False` بعد map.
- ADR-0003 (مقبول): GPL-3.0-or-later + `LICENSE` رسمي.
- ADR-0004 (مقبول): ثلاث crates؛ منتج M1 كما في الجدول أعلاه؛ `--test-io` للاختبارات؛ صفوف 12/11/11 + `⇧`/`⌫` + سطر سفلي (`،`/`,` مسافة `.` `⏎`).
- ADR-0008 تحديث: صفحة `languages` من زر هدف اللوحة (16 لغة 4×4) + حفظ آخر هدف في `config.json` مع إبقاء الحقول المجهولة + زر `⇄` يبدّل الاتجاه ويفرّغ المخزن ويفشل بوضوح عند جهل المصدر.
- ADR-0009 (مقبول): مساعد الكتابة 3أ — قائمتا كلمات مدمجتان (EN 305، AR 279) بلا شبكة/سجل؛ `suggestions_for` بادئة ≥ حرفين، 3 اقتراحات، الأطول أولًا، عربية بمطابقة تامة مع تجاهل التشكيل؛ `WordTracker` من نقرات Kibo فقط (سقف 40)؛ شريط بثلاث خانات ثابتة دائم الحضور؛ القبول يكتب الأحرف الناقصة عبر `inject_text` ويسجّل `suggest accept`؛ `keyboard.suggestions` افتراضي true؛ `doctor`: `writing aid` = `partial`؛ لا تصحيح/نحو/قاموس شخصي بعد.
- ADR-0008 (مقبول): **لا محرك ترجمة محلي بقرار المستخدم** — الاعتماد على الخدمات المجانية عبر الإنترنت فقط؛ المزوّد الافتراضي `mymemory` مع موافقة صريحة قبل أول طلب (وخادم LibreTranslate اختياري بعنوان يضبطه المستخدم)؛ لوحة ترجمة داخل النافذة بزر `🌐`: النقرات تكتب في مخزن اللوحة (نص/⌫/⏎؛ ⇥/الأسهم/⌦ تُتجاهل)، الطلب في خيط خلفي مع poller، النص النظيف يُحقن في التطبيق المركّز بلا Enter وبلا حافظة، إبطال الطلبات الجارية عند الإغلاق بـ `translator_seq` وعند أي تعديل أو تبديل اتجاه أو اختيار لغة (`cancelled=edit`)، أخطاء واضحة بلا نجاح وهمي؛ زر الهدف يفتح صفحة `languages` (16 لغة 4×4) والاختيار يُحفظ في `config.json`؛ `⇄` يبدّل الاتجاه ويفرّغ المخزن؛ غير منفَّذ: اختيار المصدر يدويًا/بحث اللغات/المعاينة/التراجع/لوحة فعلية/صوت.
- ADR-0007 (مقبول): طبقة ترجمة في `kibo-core::translate` + `kibo-platform::translate`؛ `TranslationProvider` trait؛ مزوّدان بلا مفتاح: LibreTranslate ذاتي الاستضافة (POST JSON) وMyMemory (GET، تقسيم ≤450 بايت، فحص responseStatus وتحذير الحصة)؛ `ureq 2.12` TLS بمهلة 8 ثوانٍ وحد رد 256 KiB؛ HTTPS دائمًا وHTTP للـ localhost فقط؛ موافقة صريحة لمزوّد الشبكة (`--allow-network` أو `translation.network_consent`)؛ كشف محلي عربي/لاتيني فقط؛ تنظيف الرد غير الموثوق؛ `kibo translate` CLI فقط الآن و`doctor` = `partial`.
- ADR-0006 (مقبول): مفاتيح التحكم Tab/Left/Right/Delete (evdev 15/105/106/111) أحداثَ مفتاح عبر نفس مسار Backspace/Enter؛ صف رابع في صفحة الحروف فقط؛ `KeyKind::Control` موحّد؛ الأسهم العلوية/السفلية والتكرار مؤجَّلة؛ اختبار Tab بملاحظة مغادرة حقل GTK (`entry_focus_out`).
- ADR-0005 (مقبول): صفحات `letters`/`symbols`/`emoji`/`clipboard`؛ إيموجي ثابت 32 (نقطة ترميز واحدة، بلا محرّفات تنويع)؛ أرقام/رموز ASCII 3×10؛ سجل حافظة في الذاكرة (8 عناصر، 2000 حرف كحد أقصى يُرفض الأكبر برسالة، الأحدث أولًا بلا تكرار)؛ النقر على عنصر يكتب نصه في التطبيق؛ Wayland wlr-data-control فقط (`ext` = partial في doctor) وX11 XFixes على CLIPBOARD فقط مع رفض INCR؛ X11 يقرأ النص الحالي عند الإقلاع؛ زر اللغة يعيد لصفحة الحروف ومغادرة الحروف تصفّر Shift.
- افتراضيات M1 (لأن §§8–15 ناقصة): لا ترجمة/إيموجي/حافظة/صوت في M1؛ لا وضع 123؛ الأسهم/التبويب مؤجلة؛ GNOME/KDE partial؛ الصينية StatusNotifierItem فقط.
- قرارات تنفيذية: Sway يقرأ ويبدّل على لوحة غير افتراضية إن وُجدت (keymap لوحة kibo يتحكم به العميل) وإلا `input type:keyboard xkb_switch_layout next`؛ اللغة الافتراضية للنظام تُقرأ من الاسم المعروض مع خريطة أسماء، والمجهول يرجع `us` مع رسالة عند التبديل؛ زر اللغة يبدّل تخطيط النظام ثم يقرأ الاسم الجديد ويعيد البناء؛ إن كان التخطيط النشط وحده (قبل == بعد) فلا يُسجَّل تبديل ويُطبع `KIBO layout switch_failed error="single layout"`.
- قرارات تصحيحية بعد مراجعة M1: 
  - `doctor` صادق: لا يدّعي دعماً لميزات غير منفَّذة.
  - X11: الإخفاء عبر ICCCM `WM_CHANGE_STATE` (iconify) بدل unmap من GTK؛ الإظهار عبر `XMapWindow`؛ يُتجاوز تغيير `WM_HINTS` عند إعادة الـ map لأن تغييره على نافذة أُعيد ربطها يسبب SIGSEGV في Openbox 3.6.1؛ النافذة تحفظ `x11_pos` الأصلي بعد السحب؛ أول map يستعيد تركيز النافذة السابقة تلقائيًا.
  - `always_on_top` يُطبَّق فعليًا على X11 (`_NET_WM_STATE_ABOVE`).

## قيود وأعطال مفتوحة
- X11: أول map على Openbox (`focusNew=yes`) قد يأخذ التركيز للنافذة لحظيًا ثم يعيد Kibo التركيز للنافذة السابقة تلقائيًا (`KIBO x11 focus_restored`)؛ النقرات اللاحقة (وحتى بعد hide/show) لا تسحب التركيز.
- X11/Openbox 3.6.1: تغيير `WM_HINTS` على نافذة أُعيد ربطها (بعد unmap) يسبب انهيار Openbox (SIGSEGV)؛ لذلك الإخفاء عبر iconify (نفس النافذة تُعاد) ولا يُغيَّر `WM_HINTS` عند إعادة الـ map. الإظهار/الإخفاء يعتمدان دعم مدير النوافذ لـ `WM_CHANGE_STATE` (مُتحقَّق على Openbox فقط).
- X11: `hide` ثم `show` مع تغيّر حجم النافذة (مثل ظهور شريط الحالة) يُبقي الموضع المطلق للنافذة؛ الهندسة تُعاد قراءتها من `KIBO keys_*` عند تغيّر التخطيط فقط.
- مفاتيح التحكم (M2ب): الأسهم العلوية/السفلية غير منفَّذة، ولا تكرار للضغط عند الاستمرار على الزر؛ صف التحكم في صفحة الحروف فقط؛ الحقن يستخدم keymap `us` الثابت لأحداث المفاتيح (يعمل مع أي تخطيط نظام لأن أسماء المفاتيح قياسية).
- الترجمة (M2ج + M2د): اللوحة: زر الهدف يفتح صفحة `languages` واختيار اللغة يُحفظ في `config.json` (يستبدل `keyboard`/`translation` ويُبقي الحقول العليا المجهولة؛ ذرّي عبر tmp+rename؛ يرفض الكتابة فوق ملف تالف)؛ `⇄` يفرّغ المخزن ويلغي الطلب الجاري؛ لا صفحة لاختيار المصدر ولا بحث/مفضلة لغات؛ **بلا محرك محلي بقرار المستخدم**؛ الخدمات المجانية عبر الإنترنت فقط (MyMemory، أو خادم LibreTranslate)؛ لا اختبار شبكة حقيقية في المجموعة (MyMemory/خادم منشور) بل محاكاة محلية؛ الكشف المحلي يميز العربية عن اللاتينية فقط؛ لا معاينة/تراجع/ترجمة أثناء الكتابة، لا تحقق من هوية النافذة الهدف، لا كتابة بلوحة فعلية/IME، لا صوت، لا حماية حقول حساسة، لا backoff عند 429/كاش؛ الموافقة الدائمة مطلوبة للوحة (`translation.network_consent=true`)؛ إغلاق اللوحة يُهمل الرد لكنه لا يقتل خيط الطلب؛ إعادة الفتح تُبقي النص غير المُرسل؛ لا سجل ترجمات.
- مساعد الكتابة (3أ): اقتراحات إكمال فقط من قائمة مدمجة صغيرة (ليست Hunspell ولا تدقيقًا)؛ الكلمة تُعرف من نقرات Kibo فقط (لا قراءة حقل/AT-SPI) وما يُلصق أو يُترجم ينهيها؛ لاحقة القبول تتبع حالة البادئة (`HEL`→`HELLO`، `Hel`→`Hello`، والحالة المختلطة `hEL`→`hELlo`)؛ `WordTracker::accept_suggestion` يلحق اللاحقة بالكلمة والنص الخام معًا فتبقى الحركات متزامنة بعد القبول؛ بلا تصحيح تلقائي/نحو/قاموس شخصي/فلتر ألفاظ؛ الشريط بثلاث خانات دائمًا (فارغ عند لا اقتراح) كي لا يتحرك الارتفاع؛ تعطيل `keyboard.suggestions=false` مُختبر على Sway؛ فشل الحقن في `accept` بلا اختبار تكاملي؛ توسيع كلمة مقبولة والحالة الكلية `HELL` وتزامن `مَر` بعد القبول مغطاة باختبار وحدة فقط.
- الحافظة (M2أ): السجل في الذاكرة فقط (8 عناصر، يزول مع إغلاق التطبيق)؛ لا لصق مباشر (النقر يكتب النص)؛ لا صور/ملفات ولا `PRIMARY`؛ X11: نقل `INCR` (نصوص كبيرة) يُرفض برسالة خطأ صريحة (يُكتشف من نوع الخاصية)، والنص > 2000 حرف يُرفض برسالة؛ النصوص متعددة الأسطر تُكتب بإرسال Enter بين الأسطر وtab→مسافة؛ `ext-data-control` غير منفَّذ؛ Wayland لا يعرض النص الموجود قبل تشغيل Kibo.
- النافذة: عرض أدنى ثابت (768 + الهوامش) كي لا تضيق صفحات الإيموجي/الحافظة؛ الارتفاع يتبع المحتوى (على Sway المثبّت من الأسفل يتحرك الحد العلوي).
- Sway: بعد حقن نص يستبدل keymap جهاز kibo الافتراضي؛ في بيئة بلا لوحة حقيقية (headless) لا يمكن تبديل التخطيط بعد أول حقن (الاختبار يستخدم مثيلًا جديدًا للمرحلة العربية). على سطح مكتب بلوحة حقيقية يستهدف المحوّل اللوحة الفعلية.
- تبديل تخطيط غير معروف الاسم (خارج خريطة `from_system_name`) يبقي الصفوف الحالية مع رسالة «تخطيط غير مدعوم».
- الصينية تتطلب `StatusNotifierWatcher` + مضيف؛ وإلا `tray=unavailable` (لا تعطيل). تسجيل المنتج اختُبر مع watcher وهمي (`kibo-sni --mock-watcher`) فقط، وليس مع لوحة حقيقية.
- `libgtk4-layer-shell-dev` غير متوفرة في Ubuntu 24.04 → بناء من المصدر.
- `PROMPT.md` §§8–15 غير متوفرة؛ `cargo-deny` غير مثبّت ولم يُضف `deny.toml`.
- اختبارات M1 التكاملية تحتاج بيئة WSL المجهزة (Sway/grim/xdotool/Xvfb/openbox)؛ CI يشغّل فحص الوحدة والبناء فقط.

## الخطوة التالية
استكمال M2/M3 بلا محرك ترجمة محلي (قرار المستخدم): اختيار مصدر الترجمة يدويًا/بحث اللغات والمعاينة/التراجع، ثم مساعد الكتابة (تصحيح تلقائي، قاموس شخصي، Hunspell)، والأسهم العلوية/السفلية وتكرار الضغط، والإعدادات/السمات، والإدخال الصوتي، ومراقبة تغيير التخطيط الخارجي، ثم GNOME/KDE/لوحة حقيقية. إرسال الأقسام 8–15 من `PROMPT.md` قد يعدّل الترتيب.
