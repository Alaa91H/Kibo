# دعم المنصات — Kibo (المرحلة 0)

> آخر تحديث: 2026-12-26. هذا الملف يسجّل نتائج إثبات الجدوى (S1–S8) لكل بيئة وحالة المنتج (§7).
> كل ادعاء هنا إما **مُتحقَّق (محاكاة)** (بيئة WSL2 بعرض headless) أو **غير مُتحقَّق**.
> لا توجد بعد نتيجة **مُتحقَّق (بيئة حقيقية)** لأن كل الاختبارات جرت داخل WSL2 على Windows.

## 1. البيئات التي جُرِّبت

| البيئة | المكوّنات | النوع |
|---|---|---|
| Sway headless | WSL2 Ubuntu 24.04، Linux 6.18.58.1-microsoft-standard-WSL2، Sway 1.9، wlroots 0.17.1، gtk4 4.14.5، xkbcommon 1.6.0، gtk4-layer-shell 1.3.0 (من المصدر) | مُتحقَّق (محاكاة) |
| X11 | Xvfb 21.1.12 + Openbox 3.6.1، DISPLAY عبر TCP `127.0.0.1:91`، GTK 4.14.5، PyQt5/Qt5 (xcb) | مُتحقَّق (محاكاة) |
| D-Bus | جلسة `dbus-run-session` + `StatusNotifierWatcher` وهمي من `kibo-sni --mock-watcher` | مُتحقَّق (محاكاة) |
| GNOME Wayland | غير متوفر في WSL | غير مُتحقَّق |
| KDE Wayland | غير متوفر في WSL | غير مُتحقَّق |
| Hyprland | غير متوفر في WSL | غير مُتحقَّق |
| Sway حقيقي بلوحة مفاتيح فعلية ولوحة صينية حقيقية | غير متوفر | غير مُتحقَّق |

سكربتات الاختبار لكل بيئة موجودة في `spikes/scripts/`، والسجلات في `docs/verification/{wsl-sway,xvfb}/`.
البيئات غير المتوفرة: انظر `docs/external-phase0.md` و`scripts/phase0-collect.sh`.

## 2. المصفوفة الكلية (تجربة × بيئة)

الرموز: `supported` / `partial` / `unsupported` / `غير مُتحقَّق`.

| # | التجربة | Sway headless (Wayland) | X11 (Xvfb+openbox) | GNOME Wayland | KDE Wayland | Hyprland | Sway حقيقي |
|---|---|---|---|---|---|---|---|
| S1 | الكتابة دون سرقة التركيز | supported (حقن + نقر)¹ | supported (GTK4 + Qt5)² | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق |
| S2 | Unicode خارج التخطيط | supported | supported | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق |
| S3 | العربية (لا، التشكيل) | supported | supported | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق |
| S4 | البقاء فوق النوافذ والموضع | supported | supported | غير مُتحقَّق (لا layer-shell) | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق |
| S5 | مصدر الإدخال | supported³ | supported | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق |
| S6 | الحافظة | supported | supported | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق |
| S7 | AT-SPI | غير مُتحقَّق | supported (GTK4 فقط) | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق |
| S8 | الصينية (StatusNotifierItem) | partial (مضيف وهمي فقط)⁴ | partial (مضيف وهمي فقط)⁴ | غير مُتحقَّق | غير مُتحقَّق | غير مُتحقَّق | partial⁴ |

1. حقن `zwp_virtual_keyboard_v1`: 20 ضغطة `a` وصلت 20 مرة مع بقاء التركيز. النقر: 20 نقرة مؤشر حقيقية على مفتاح في overlay من نوع layer-shell وصلت 20 حرف `a` مع بقاء التركيز (`focus_cycles=1`). الحقل المستخدم تطبيق GTK4. **Qt وChromium على Wayland غير مُتحقَّقين.**
2. XTest: 20 `a` إلى حقل GTK4 و5 `a` ونص عربي إلى حقل Qt5، مع بقاء التركيز. 20 نقرة مؤشر على overlay X11 وصلت 20 `a` دون سحب التركيز. **Chromium غير مُتحقَّق.**
3. Sway headless لا يملك جهاز لوحة مفاتيح، لذلك شُغّل جهاز `wlr_virtual_keyboard_v1` وأُضيف `input type:keyboard xkb_layout us,ara` في إعداد Sway. القراءة والتبديل ومراقبة التغيير الخارجي نجحت (4/4). **سلوك Sway مع لوحة فعلية غير مُتحقَّق.**
4. `StatusNotifierWatcher` وهمي من `kibo-sni --mock-watcher` (وليس لوحة حقيقية): 12/12 نجاح، منها إعادة التسجيل بعد إعادة تشغيل المضيف. **لوحة صينية حقيقية (KDE/waybar/gnome-shell extension) غير مُتحقَّقة.**

## 3. تفاصيل التجارب والأدلة

### S1 — الكتابة دون سرقة التركيز
- **Wayland (Sway headless):** `zwp_virtual_keyboard_v1` مع اتصال واحد دائم. `docs/verification/wsl-sway/inject-sway.log` (PASS=10 FAIL=0)، و`overlay-sway.log` (PASS=15 FAIL=0).
  - overlay: `gtk4-layer-shell`، طبقة `top`، `keyboard_mode=none`، الهوامش `left=24,bottom=24`، الحجم 780×300.
  - النقر عبر `zwlr_virtual_pointer_v1` على المفتاح `a` في (502,230) داخل النافذة.
  - **درس:** إنشاء اتصال virtual-keyboard جديد لكل ضغطة يجعل Sway يبدّل قدرة اللوحة في `wl_seat` ويُربك GTK (`is-active` يتذبذب) → 19/20 فشل. الحل: اتصال واحد دائم ورفع الـ keymap مرة واحدة (`kibo-inject vkbd-serve`).
- **X11 (Xvfb+openbox):** `docs/verification/xvfb/x11-spike.log` (PASS=25 FAIL=0).
  - XTest: 20 `a` إلى حقل GTK4، 5 `a` + «مرحبا» إلى حقل Qt5.
  - overlay: `gdk4_x11::X11Surface::xid()` + `x11rb`:
    - `WM_HINTS.input = False` يُطبَّق **بعد** الإظهار (GTK يكتب WM_HINTS الخاص به أثناء map فيطمس قيمتنا).
    - **إزالة `WM_TAKE_FOCUS` من `WM_PROTOCOLS`**: GTK يعلنها، فيعتبره Openbox «globally active» ويرسل له التركيز عند النقر فيسرق التركيز من التطبيق. بعد إزالتها مع `input=False` صار النقر لا يسحب التركيز.
    - `_NET_WM_STATE_ABOVE` و`SKIP_TASKBAR` عبر ClientMessage إلى النافذة الجذرية (إضافةً إلى الخاصية)، و`_NET_WM_WINDOW_TYPE_UTILITY`، و`_MOTIF_WM_HINTS` بلا زخرفة.
    - إعادة تطبيق الإرشادات بعد 300ms لأن مدير النوافذ قد يعالج map متأخرًا.
  - **قيد معروف:** عند أول ظهور، Openbox (`focusNew=yes`) يعطي التركيز للمنصة مرة واحدة قبل أن نطبّق الإرشادات (لأن GTK يُظهرها بإرشاداته). النقرات اللاحقة لا تسحب التركيز. يلزم في المنتج إعادة التركيز للنافذة السابقة أو تجربة نوع نافذة آخر/تأجيل الإظهار.
  - **قيد معروف:** السحب في X11 أعطى إزاحة `(40,-32)` بدل `(40,-30)` (فرق بكسلين من تقريب حدث المؤشر). مقبول للمرحلة 0.
  - يعتمد نجاح X11 على دعم مدير النوافذ لـ `WM_HINTS.input` و`_NET_WM_STATE_ABOVE`. Xfce/Cinnamon الحقيقيان غير مُتحقَّقين.

### S2 — Unicode خارج التخطيط
- Sway: النص `مرحباً 👩🏽‍💻 ß` من `PROMPT.md` أُدرج حرفيًا (13 محرفًا، نفس نقاط الترميز)، والحافظة (حارس `CLIP-SENTINEL`) لم تتغير.
- X11: نفس النتيجة (13 محرفًا بما فيها ZWJ ومتغير لون البشرة U+1F3FD). آلية XTest: إعادة تعيين keycode احتياطي غير مستخدم (248) عبر `change_keyboard_mapping` لكل محرف.
- الآلية في Wayland: keymap مؤقت «kibo_text» يعيّن evdev 2..101 (حتى 100 محرف مميز في keymap واحد) إلى keysyms `UXXXX`.

### S3 — العربية
- **نتيجة ملزمة:** في تخطيط `ara`، مفتاح «لا» ينتج keysym `UFEFB` (0x100FEFB، XKB keycode 56، evdev 48). الحقن الخام يُسلِّم **U+FEFB** (شكل العرض) وليس U+0644 U+0627. لذلك يجب أن يحوّل Kibo نتيجة المفتاح إلى نص (U+0644 U+0627) قبل الحقن؛ وهذا مُتحقَّق في `kibo-inject` (دالتا `text_for_keysym` و`type_text`).
- Sway وX11: الحقن الخام أعطى `U+FEFB`، والمسار المُحوَّل أعطى `U+0644 U+0627`، والتشكيل `مَرْحَبًا` وصل مطابقًا.
- التشكيل مفاتيح بمستوى Shift (مثل `Arabic_fathatan` 0x5eb): أُرسل مع Shift مضغوط في Sway (`modifiers`) وX11 (`XTest` Shift_L) ووصل `U+064B` صحيحًا.
- أسماء keysyms: `UFEFB` وليس `Arabic_lam_alef`.

### S4 — البقاء فوق النوافذ والموضع
- Sway: `grim` + اكتشاف bbox من البكسل: الموضع الابتدائي (24,396) والحجم 780×300. فتح نافذة تطبيق لا يغيّر bbox ويُبقي التركيز في التطبيق. `move 60 40` → (84,356). سحب المؤشر من المقبض (grip) بمقدار (+40,−30) → (124,326) عند الإفلات.
- **درس السحب:** ربط إيماءة السحب بالنافذة كلها سبب تداخل نقرات المفاتيح (drag_begin من نقرة زر ثم drag_end لاحق بإزاحة خاطئة). الحل: منطقة سحب مخصصة (شريط سفلي 44px) وتثبيت الحركة عند `drag-end` (لأن تحريك السطح أثناء السحب يغيّر إحداثيات المؤشر المحلية).
- X11: `_NET_CLIENT_LIST_STACKING` يُظهر overlay فوق التطبيق، والهندسة (250,476) ثم (290,446) ثم (330,414) بعد السحب.

### S5 — مصدر الإدخال
- X11: `docs/verification/xvfb/inputsrc-selftest.log`: قراءة `us,ara`، التبديل عبر `XkbLatchLockState`، ومراقبة `StateNotify` لتغيير خارجي (`xdotool key ISO_Next_Group`). Xvfb يحتاج `-noreset` وإلا فُقد الـ keymap بين العملاء.
- Sway: `docs/verification/wsl-sway/inputsrc-sway-vkbd.log` (PASS=4 FAIL=0) بوجود جهاز virtual keyboard وإعداد `xkb_layout us,ara`: قراءة، تبديل 0→1 (Arabic) وتأكيد حالة النظام، ومراقبة تغييرين خارجيين.
- KDE (`org.kde.keyboard /Layouts`)، Hyprland IPC، GNOME: غير مُتحقَّق.

### S6 — الحافظة
- Sway: `zwlr_data_control_manager_v1` (v2) متاح؛ `ext-data-control` غير معروض في Sway 1.9. المراقب استقبل تغييرين من `wl-copy` دون تركيز (`docs/verification/wsl-sway/clip-selftest.log`).
- X11: XFixes استقبل تغييرين CLIPBOARD من `xclip` (`docs/verification/xvfb/clip-selftest.log`).
- إن غاب manager/data-control: الأداة تخرج بالرمز 3 وتطبع `unsupported` (لا نجاح وهمي).

### S7 — AT-SPI
- Xvfb + GTK4 فقط (`docs/verification/xvfb/atspi-selftest.log`): 3 أحداث تركيز، حقل عادي `role=text editable=true password=false`، حقل كلمة مرور `role=password text ... password=true`، ولا أسماء/نصوص مقروءة في مخرجات المراقب.
- يحتاج `GTK_A11Y=atspi` و`org.a11y.Status.IsEnabled=true`، والاتصال بـ `at-spi-bus-launcher --launch-immediately`. GTK يُصدر `object:state-changed:focused`.
- Wayland وQt وChromium: غير مُتحقَّق.

### S8 — الصينية
- `ksni` 0.4 مع `StatusNotifierItem`؛ الاختبار 12/12 مع مضيف وهمي (`docs/verification/wsl-sway/sni-selftest.log`): كشف غياب المضيف، التسجيل، قراءة الخصائص والقائمة، تغيير العنوان، إعادة التسجيل بعد إعادة تشغيل الـ watcher.
- أيقونة ARGB 22×22 نصية (AR/EN/DE/中). تظهر فقط إذا وُجد `StatusNotifierWatcher` ومضيف مسجَّل.
- لوحة حقيقية: غير مُتحقَّق. GNOME افتراضيًا بلا مضيف (يلزم امتداد AppIndicator، ولا يُثبَّت تلقائيًا).

## 4. اكتشافات تقنية ملزمة

1. **`virtual_keyboard_unstable_v1` غير موجود في `wayland-protocols` 0.32.13 ولا في حزمة النظام 1.45.** النُسخ الرسمية من wlroots 0.17.1 في `spikes/kibo-inject/protocols/virtual-keyboard-unstable-v1.xml` وتُولَّد الربوط بـ `wayland-scanner` (proc-macro) مع `wayland-backend 0.3`.
2. **`libgtk4-layer-shell-dev` غير متوفر في Ubuntu 24.04.** بُني `gtk4-layer-shell 1.3.0` من مصدر wmww (sha256 للملف المضغوط: `1ebb01ab14e98afd1727f68f64981c37bd23305b1f131f5667c02b94cf593192`) بـ meson: `-Dvapi=false -Dintrospection=true -Dtests=false -Dsmoke-tests=false`، مثبّت في `/usr/local`. التوزيعات التي توفر الحزمة (Fedora/Arch) لا تحتاج هذا.
3. **keycodes في `zwp_virtual_keyboard_v1.key` هي evdev** = XKB keycode − 8.
4. **FEFB:** انظر S3.
5. **اتصال virtual-keyboard واحد دائم** ضروري (انظر S1).
6. **GTK على X11 يكتب `WM_HINTS` و`WM_TAKE_FOCUS` بنفسه؛** يجب تعديلهما بعد map وإزالة `WM_TAKE_FOCUS` (انظر S1).
7. **إعدادات WSL:** Xvfb يحتاج `-listen tcp -noreset -ac` و`DISPLAY=127.0.0.1:91` (مجلد `/tmp/.X11-unix` غير قابل للكتابة). WSLg يوفّر Weston على `wayland-0` و`:0`، لذلك تُستخدم `XDG_RUNTIME_DIR` مؤقتة دائمًا. `/tmp` لا يضمن البقاء بين الأوامر.

## 5. خيارات S1 على GNOME Wayland (غير مُتحقَّق)

| الخيار | الجهد | المخاطر | ملاحظة |
|---|---|---|---|
| امتداد GNOME Shell (يعرض surface بلا تركيز + ينسّق مع Mutter) | عالٍ | عالٍ: واجهات Shell الداخلية تتغير بين الإصدارات، يلزم حزم/مراجعة، وقد يحتاج صلاحيات | يحتاج بيئة GNOME حقيقية للتحقق |
| نافذة XWayland بإرشادات `input=False` بلا `WM_TAKE_FOCUS` | منخفض | متوسط: سلوك Mutter مع نوافذ XWayland غير مُتحقَّق؛ قد يسرق التركيز أو لا يظهر فوق نوافذ Wayland | يمكن اختباره بسرعة على جهاز GNOME |
| إعلان GNOME `partial` في الإصدار الأول | صفر | لا مخاطر تقنية، فقط ميزة ناقصة | الحقن عبر RemoteDesktop portal يبقى مطلوبًا لأي حال |

الحقن على GNOME (بلا virtual-keyboard) يحتاج RemoteDesktop portal: `CreateSession` ← `SelectDevices` (لوحة مفاتيح، `persist_mode`، `restore_token`) ← `Start` ← `ConnectToEIS`/libei أو `NotifyKeyboard`. لم يُنفَّذ ولم يُختبر في المرحلة 0.

## 6. فحص القدرات (`kibo-probe`)

`cargo run -p kibo-probe -- [--json]` يفحص الجلسة والقدرات دون بيانات حساسة:
- Sway headless (`docs/verification/wsl-sway/probe.log`): vkbd/vptr/layer-shell/data-control(wlr)/im-v2/fractional-scale = true، data-control(ext) = false، الصينية غير مدعومة بلا مضيف، ثم مدعومة مع المضيف الوهمي.
- Xvfb (`docs/verification/xvfb/probe.log`): XTEST/XFIXES/XKEYBOARD = true، الباقي كما هو.
- القرار يعتمد على وجود القدرات لا على اسم سطح المكتب.

## 7. حالة المنتج M1 (بعد المرحلة 0)

المنتج `kibo` (crates/kibo-*) أُضيف في M1. التفاصيل المعمارية والنطاق في `docs/adr/ADR-0004-product-architecture-m1.md`.

| الاختبار | البيئة | النتيجة | السجل |
|---|---|---|---|
| منتج كامل (نوافذ، نقرات، حقن، Shift، Backspace/Enter مع تحقق activations، مفاتيح التحكم Tab/Left/Right/Delete مع تحقق `entry_focus_out`، لوحة الترجمة مع خدمة وهمية محلية: فتح/كتابة داخل اللوحة/طلب واحد/إدراج النتيجة/activations ثابتة/إغلاق، زر «ترجم» وخطأ الخادم 400 بلا إدراج، تعديل المخزن يلغي الطلب البطيء فلا يصل رده، زر `✕`، صفحة اللغات وحفظ الهدف و`⇄` وإلغاء الطلب الجاري به، شريط اقتراحات الكلمات (إنجليزي: hell→hello وخانة فارغة بعد نقطة وبادئة كبيرة Hel→Hello؛ عربي: فتحة ونقطة ثم مرح→مرحبا؛ suggestions=false يعطل الشريط فعليًا)، تبديل لغة النظام، لا، فتحة، سحب، hide/show/quit، doctor، translate، تسجيل الصينية مع watcher وهمي، صفحات 123/إيموجي/حافظة مع `wl-copy`، متعدد الأسطر، حدّ 2000 حرف) | Sway headless 1280×720 | PASS=121 FAIL=0 (مُتحقَّق (محاكاة)) | `docs/verification/wsl-sway/m1-sway.log` |
| منتج كامل (إرشادات X11، 20 نقرة، تركيز، استرجاع التركيز بعد أول map، تبديل XKB، لا، فتحة، سحب، hide/show مع الاحتفاظ بالموضع والتركيز، عدم سرقة التركيز بعد الإظهار، لوحة الترجمة مع خدمة وهمية محلية (مصدر عربي)، تخطيط واحد → لا تبديل وهمي، صفحات 123/إيموجي/حافظة مع `xclip`، رفض >2000 حرف وINCR 1.2MB والتعافي بعده، متعدد الأسطر، مفاتيح التحكم Tab/Left/Right/Delete مع تحقق التركيز، صفحة اللغات وحفظ الهدف وفشل `⇄`، اقتراحات الكلمات بالعربية مرح→مرحبا، تبديل اللغة بعد كتابة hel ينهي الكلمة المتتبعة فلا يحقن اقتراحًا قديمًا) | Xvfb 1280×800 + openbox | PASS=90 FAIL=0 (مُتحقَّق (محاكاة)) | `docs/verification/xvfb/m1-x11.log` |
| ترجمة CLI كاملة (المزوّد الافتراضي MyMemory يطلب الموافقة، provider=null، موافقة الشبكة، طلب JSON صحيح، كشف العربية، اتجاه صريح، رفض المدخلات والروابط الممنوعة وعدم تتبّع 302، فشل فوري بلا انتظار stdin، خطأ الخادم، stdin، JSON، config.json، سطر doctor) | بيئة WSL بلا شاشة + خادم LibreTranslate وهمي محلي | PASS=28 FAIL=0 (مُتحقَّق (محاكاة)) | `docs/verification/translate/translate.log` |

- Sway: تبديل اللغة عبر زر الواجهة نجح قبل أول حقن نص (بعد الحقن يستبدل keymap جهاز kibo الافتراضي في headless؛ راجع القيود في ADR-0004). المرحلة العربية استخدمت مثيلًا جديدًا. المرحلة C سجّلت الصينية ضد `kibo-sni --mock-watcher` (`tray=registered`).
- X11: عند أول map يعطي Openbox التركيز للنافذة لحظيًا ثم يعيد Kibo التركيز تلقائيًا للنافذة السابقة (`KIBO x11 focus_restored`). الإخفاء عبر ICCCM `WM_CHANGE_STATE` (iconify) لأن تغيير `WM_HINTS` على نافذة أُعيد ربطها يسبب انهيار Openbox 3.6.1؛ الإظهار يعيد النافذة للموضع المسحوب والتركيز دون سرقة تركيز عند النقر (`focus_cycles` ثابت).
- M2أ (ADR-0005): صفحات `symbols`/`emoji`/`clipboard` تعمل على البيئتين؛ الحافظة تُراقَب بلا تركيز (`wlr-data-control` على Sway، XFixes على X11) والسجل 8 عناصر بلا تكرار؛ النص متعدد الأسطر يُكتب بإرسال Enter بين الأسطر؛ التركيز يبقى في التطبيق عبر كل النقرات. حدود: X11 يرفض نقل `INCR` برسالة صريحة (مُتحقَّق بمقاس 1.2MB)، والنص > 2000 حرف يُرفض برسالة، Wayland بلا `ext-data-control`، لا لصق مباشر ولا صور.
- M2ب (ADR-0006): مفاتيح `⇥` `←` `→` `⌦` في صف رابع بصفحة الحروف فقط، تُرسَل أحداث مفتاح عبر نفس مسار `⌫`/`⏎` (Wayland keymap `us` مُصرَّف مع اختبار keysyms، X11 XTest)؛ Left+Delete وRight وTab مُتحقَّقة على البيئتين مع بقاء تركيز التطبيق. حدود: الأسهم العلوية/السفلية وتكرار الضغط غير منفَّذة، والصف في صفحة الحروف فقط.
- M2ج (ADR-0007): `kibo translate` يعمل عبر مزوّد خادم بلا مفتاح: LibreTranslate ذاتي الاستضافة (POST JSON) وMyMemory (GET، تقسيم ≤450 بايت)؛ HTTPS دائمًا وHTTP للـ localhost فقط؛ موافقة صريحة قبل أي طلب شبكي؛ كشف محلي عربي/لاتيني فقط؛ تنظيف الرد غير الموثوق. حدود: لا لوحة واجهة ولا محرك محلي Bergamot ولا اختبار شبكة حقيقية (MyMemory/خادم منشور) بعد؛ `doctor` يعرض `translation` = `partial`.
- M2د (ADR-0008): لوحة الترجمة داخل النافذة بزر `🌐` (لغة الهدف من الإعدادات، مخزن نص/⌫/⏎، خيط خلفي، إدراج في التطبيق المركّز بلا Enter وبلا حافظة، إبطال الطلبات الجديدة عند الإغلاق وعند أي تعديل، أزرار `ترجم`/`✕`، صفحة `languages` من زر الهدف مع حفظ آخر هدف في `config.json`، وزر `⇄` للتبديل وفرغ المخزن وفشله الواضح عند جهل المصدر)؛ **بلا محرك محلي بقرار المستخدم** والخدمات المجانية عبر الإنترنت فقط: المزوّد الافتراضي MyMemory (مع موافقة صريحة أولًا) أو خادم LibreTranslate بعنوان يضبطه المستخدم؛ مُتحقَّقة على Sway وX11 مقابل خدمة وهمية محلية (بما فيها خطأ الخادم، إلغاء الطلب عند التعديل، وإلغاء الطلب الجاري عند `⇄`). حدود: لا اختيار يدوي للمصدر ولا بحث/مفضلة للغات، لا معاينة/تراجع/ترجمة أثناء الكتابة، لا تحقق من هوية النافذة الهدف، لا كتابة بلوحة فعلية/IME، لا صوت، خيط الطلب لا يُقتل عند الإغلاق (تُهمل نتيجته فقط)، الحفظ يرفض الكتابة فوق `config.json` تالف بدل محوه.
- M3أ (ADR-0009): شريط اقتراحات الكلمات المحلي (مساعد الكتابة): ثلاث خانات ثابتة أعلى المفاتيح دائمة الحضور؛ قائمتا كلمات مدمجتان (إنجليزي 305، عربي 279)، اقتراحات للبادئة ≥ حرفين (الأطول أولًا، عربية بمطابقة تامة بعد تجاهل التشكيل)؛ الكلمة تُتتبَّع من نقرات Kibo فقط (سقف 40)؛ النقر يكتب الأحرف الناقصة عبر `inject_text` ويسجّل `suggest accept`؛ `keyboard.suggestions` افتراضي true (وتعطيله مُختبر على Sway)؛ `⌫` فوق حركة عربية يزيل الحركة فقط؛ تبديل اللغة/الصفحة/اللوحة ينهي الكلمة؛ لاحقة القبول تتبع حالة البادئة (`HEL`→`HELLO`)؛ مُتحقَّقة على Sway وX11 (إنجليزي وعربي، الخانة الثانية، تحديث `⌫`، بادئة كبيرة، إنهاء الكلمة بتبديل اللغة، تعطيل الشريط) مع بقاء التركيز. حدود: إكمال كلمات فقط بلا تصحيح تلقائي/نحو/تدقيق/قاموس شخصي/فلتر ألفاظ (WA-03..WA-08)، القائمة صغيرة وليست Hunspell، لا اقتراحات لما يُلصق/يُترجم، لا اختبار تكاملي لفشل الحقن في القبول.
- `doctor`: `clipboard watch` و`emoji panel` حسب دعم البيئة، والترجمة `partial` (خدمات إنترنت مجانية فقط بلا محرك محلي، وتحتاج موافقة)، ومساعد الكتابة `partial` (اقتراحات كلمات محلية من قائمة مدمجة فقط بلا تصحيح/نحو/قاموس شخصي)؛ الإدخال الصوتي غير المنفَّذ يُعلن `unsupported` مع سبب صريح «not implemented in this build».
- GNOME/KDE/Hyprland/عتاد حقيقي/شاشات لمس/Qt وChromium على Wayland/لوحة صينية حقيقية: ما زالت **غير مُتحقَّق**.
