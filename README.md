# Kibo

لوحة مفاتيح افتراضية ذكية ومترجم لسطح مكتب Linux، مكتوبة بـ Rust.
المواصفات المتاحة في `PROMPT.md` (تنتهي عند VO-08؛ الأقسام 8–15 غير موجودة).

**الحالة الحالية: المرحلة 1 — نواة المنتج (M1) + المرحلة 2أ — الصفحات والإيموجي وسجل الحافظة + المرحلة 2ب — مفاتيح التحكم (Tab/Delete/الأسهم الأفقية) + المرحلة 2ج — محرك الترجمة و`kibo translate` + المرحلة 2د — لوحة الترجمة داخل النافذة (خدمات مجانية عبر الإنترنت فقط، بلا محرك محلي) + المرحلة 3أ — شريط اقتراحات الكلمات المحلي (مساعد الكتابة).**
توجد لوحة مفاتيح عاملة بحقن نص عربي/إنجليزي وتبديل لغة النظام على Sway (Wayland wlroots) وX11، مع صينية وأوامر CLI و`doctor`، بالإضافة إلى صفحة أرقام/رموز (`123`)، ومنتقي إيموجي مدمج (`😀`)، وسجل حافظة يُراقَب بلا تركيز (`📋`)، وصف تحكم في صفحة الحروف (`⇥` `←` `→` `⌦`)، ولوحة ترجمة داخل النافذة (`🌐`)، وشريط اقتراحات إكمال الكلمات (إنجليزي وعربي) من قائمة كلمات محلية مدمجة.
الترجمة تعتمد على **خدمات مجانية عبر الإنترنت فقط** (لا محرك محلي بقرار المستخدم). الميزات الأخرى (التصحيح التلقائي والنحو والقاموس الشخصي، الإدخال الصوتي، الأسهم العلوية/السفلية، الإعدادات) **غير منفَّذة بعد** — انظر `PROGRESS.md` و`docs/adr/ADR-0004-product-architecture-m1.md` و`docs/adr/ADR-0005-m2-pages-emoji-clipboard.md` و`docs/adr/ADR-0006-m2-control-keys.md` و`docs/adr/ADR-0007-m2-translation-cli.md` و`docs/adr/ADR-0008-m2-translation-panel-online-only.md` و`docs/adr/ADR-0009-m3-word-suggestions.md`.

## البنية

| المسار | المحتوى |
|---|---|
| `crates/kibo-core` | منطق نقي: `keys` (keysym → نص + تفكيك ربطات العربية)، `layout` (صفوف XKB)، `config` (JSON)، `suggest` (اقتراحات الكلمات المحلية) |
| `crates/kibo-platform` | تكامل لينكس: حقن (`zwp_virtual_keyboard_v1` / XTest)، فحص القدرات، محوّلات مصدر الإدخال (Sway IPC / X11 XKB)، الصينية (ksni) |
| `crates/kibo-app` | التنفيذي `kibo`: نافذة GTK4 + layer-shell/X11 hints، صفحات (حروف/123/إيموجي/حافظة/لغات)، Shift، زر اللغة، لوحة الترجمة، شريط الاقتراحات، سحب، i18n ar/en |
| `spikes/` | نماذج المرحلة 0 (إثبات الجدوى) وأدلتها |
| `docs/` | `platform-support.md`، ADR-0001..0009، `verification/` (سجلات التشغيل) |

## البناء والتشغيل (Linux / WSL2 Ubuntu 24.04)

```bash
# تهيئة البيئة مرة واحدة (بصلاحيات root)
sudo bash scripts/wsl-provision.sh
sudo bash scripts/wsl-install-layer-shell.sh

# الفحص الكامل: تنسيق + clippy بلا تحذيرات + اختبارات (spikes + منتج)
just check

# بناء المنتج وتشغيله
cargo build -p kibo-app
./target/debug/kibo            # أو: cargo run -p kibo-app
```

### أوامر `kibo`

| الأمر | الوظيفة |
|---|---|
| `kibo` / `kibo show` | إظهار لوحة المفاتيح (المثيل الوحيد يُنشأ عند أول نداء) |
| `kibo hide` / `kibo toggle` / `kibo quit` | إخفاء / تبديل / إنهاء المثيل العامل عبر D-Bus |
| `kibo doctor [--json]` | فحص القدرات: كل ميزة `supported` / `partial` / `unsupported` مع السبب؛ `clipboard watch` و`emoji panel` صادقان حسب البيئة، والترجمة `partial` (خدمات إنترنت مجانية فقط بلا محرك محلي)، ومساعد الكتابة `partial` (اقتراحات كلمات محلية فقط بلا تصحيح/نحو)، والإدخال الصوتي غير المنفَّذ يُعلن `unsupported` بصراحة |
| `kibo translate ...` | ترجمة نص عبر مزوّد خادم (LibreTranslate ذاتي الاستضافة أو MyMemory)؛ انظر «الترجمة (M2ج)» أدناه |
| `kibo --test-io` | وضع الاختبارات: يطبع هندسة المفاتيح ويقرأ أوامر من stdin |

### الصفحات (M2أ)

شريط الأدوات فيه أزرار إضافية: `123`/`abc` (صفحة الأرقام والرموز)، `😀` (32 إيموجي في 4 صفوف)، `📋` (سجل الحافظة). النقر على زر مفتوح مرة أخرى يعيد إلى صفحة الحروف.

- **الحافظة**: تُراقَب بلا تركيز عبر `wlr-data-control` على Wayland أو XFixes على X11؛ يُحفظ آخر 8 نصوص (الأحدث أولًا، بلا تكرار). النص > 2000 حرف يُرفض برسالة، ونقل X11 الكبير (`INCR`) يُرفض برسالة صريحة. النقر على عنصر يكتب نصه في التطبيق النشط؛ النصوص متعددة الأسطر تُكتب بإرسال Enter بين الأسطر و`tab` يصير مسافة. السجل في الذاكرة فقط؛ لا لصق مباشر ولا صور.
- **الإيموجي**: قائمة ثابتة مختارة (بلا بحث أو تصنيفات بعد).
- **123**: أرقام غربية ورموز ASCII مع `⌫` (في الصف الثالث فقط) ومسافة و`⏎`.
- عرض النافذة ثابت كحد أدنى عبر الصفحات؛ الارتفاع يتبع عدد الصفوف.

### مفاتيح التحكم (M2ب)

صف رابع في صفحة الحروف فقط: `⇥` (Tab)، `←` (يسار)، `→` (يمين)، `⌦` (Delete أمامي). تُرسَل أحداث مفتاح حقيقية عبر نفس مسار `⌫`/`⏎` (Wayland vkbd keymap `us`، X11 XTest) فتعمل مع تركيز النافذة في التطبيق. الأسهم العلوية/السفلية وتكرار الضغط **غير منفَّذة بعد**.

### مساعد الكتابة: اقتراحات الكلمات (M3أ)

شريط بثلاث خانات ثابتة أعلى صفوف المفاتيح (داخل النافذة دائمًا، فارغ عند لا اقتراح حتى لا يتغير الارتفاع) يعرض إكمالات الكلمة التي تكتبها بمفاتيح Kibo، من قائمة كلمات مدمجة محلية (305 إنجليزية + 279 عربية) بلا شبكة ولا سجل ضغطات ولا قراءة لحقل التطبيق. مثال: `hel` → `helpful`، `hello`، `help`؛ `مرح` → `مرحبا`. النقر على اقتراح يكتب الأحرف الناقصة فقط عبر نفس مسار الحقن (بلا حافظة وبلا Enter)، واللاحقة تتبع حالة الأحرف المكتوبة (`Hel` + `hello` → `Hello`، `HEL` + `hello` → `HELLO`). الكلمة تنتهي بالمسافة/الترقيم/مفاتيح التحكم أو تبديل الصفحة أو فتح لوحة الترجمة؛ الحركات العربية تُتجاهل في المطابقة. `keyboard.suggestions=false` يعطّل الشريط. لا تصحيح تلقائي ولا نحو ولا قاموس شخصي بعد.

### الترجمة (M2ج + M2د)

الترجمة عبر **خدمات مجانية على الإنترنت فقط** (MyMemory افتراضيًا، أو خادم LibreTranslate بعنوان يضبطه المستخدم)، بلا مفتاح API وبلا محرك محلي (قرار المستخدم، انظر ADR-0007 وADR-0008). المزوّد الافتراضي `mymemory` لكنه **لا يرسل شيئًا قبل موافقتك**: أضف `translation.network_consent=true` في الإعدادات (موافقة دائمة) أو مرّر `--allow-network` (للاستدعاء الحالي)؛ بدونها يعرض CLI/اللوحة رسالة الموافقة. `"provider": null` يعطّل الترجمة برسالة واضحة.

**لوحة الترجمة في النافذة**: زر `🌐` يفتح لوحة فيها لغة الهدف ونص ومفتاحا «ترجم» و`✕`. أثناء فتح اللوحة تُكتب النقرات في اللوحة لا في التطبيق؛ `⏎` أو «ترجم» يرسل النص للخدمة المضبوطة (في خيط خلفي) ثم يُكتب النص النظيف في التطبيق المركّز بلا ضغط Enter وبلا لمس الحافظة. تحتاج اللوحة `translation.network_consent=true` في الإعدادات، وتعرض رسالة واضحة عند أي خطأ. تعديل النص أثناء طلب جارٍ يلغي الطلب، وإغلاق اللوحة يُهمل أي رد متأخر. زر الهدف (`→ XX`) يفتح صفحة لغات (16 لغة) ويحفظ آخر اختيار في `config.json`؛ زر `⇄` يبدّل اتجاه الترجمة (المصدر من الإعدادات أو من لغة النص المكتوب) ويفرّغ اللوحة، ويفشل برسالة واضحة إن لم يُعرف المصدر. لا يوجد بعد اختيار يدوي للمصدر أو بحث للغات أو معاينة/تراجع.

**سطر الأوامر**:

```bash
# الخدمة المجانية الافتراضية MyMemory (بلا مفتاح؛ تقسيم تلقائي ≤ 450 بايت؛ تحتاج موافقة صريحة)
kibo translate --allow-network --to ar "Hello world"
# خادم LibreTranslate بعنوان تحدده (HTTPS للبعيد؛ HTTP مسموح فقط لـ localhost)
kibo translate --provider libretranslate --url https://translate.example --allow-network --to en "مرحبا بالعالم"
# النص من stdin، وخرج JSON بالمصدر والهدف والمزوّد
printf 'نص من لوحة' | kibo translate --provider mymemory --allow-network --to en --json
```

- المصدر `auto` يكتشف العربية مقابل اللاتينية محليًا فقط؛ أي نص آخر يحتاج `--from`.
- أي مزوّد شبكي يحتاج موافقة صريحة: `--allow-network` للاستدعاء الحالي، أو `translation.network_consent=true` في الإعدادات، وإلا يرفض الأمر قبل إرسال أي طلب.
- الرد يُعامل كبيانات غير موثوقة: سطر جديد→مسافة، حذف محارف التحكم، دمج الفراغات، حد 5000 حرف، مهلة 8 ثوانٍ، ولا تُتبع تحويلات HTTP (`302` خطأ صريح). لا سجل ترجمات.
- `doctor` يعرض `translation` = `partial` (خدمات إنترنت فقط + لوحة + CLI، بلا محرك محلي).

### الإعداد

`$XDG_CONFIG_HOME/kibo/config.json` (أو `~/.config/kibo/config.json`) — كل الحقول اختيارية:

```json
{
  "keyboard": {
    "side_margin": 24,
    "bottom_margin": 24,
    "always_on_top": true,
    "layout_override": null,
    "suggestions": true
  },
  "translation": {
    "provider": "mymemory",
    "libretranslate_url": null,
    "source": "auto",
    "target": "en",
    "network_consent": false
  }
}
```

- `side_margin` / `bottom_margin`: الموضع الابتدائي (على Wayland هامش layer-shell؛ على X11 موضع البداية).
- `always_on_top`: يُطبَّق على X11 (`_NET_WM_STATE_ABOVE`)؛ على Wayland النافذة في الطبقة `top` دائمًا.
- `layout_override`: اسم XKB مثبّت بدل تخطيط النظام (مثل `"ara"`).
- `suggestions`: إظهار شريط اقتراحات الكلمات (الافتراضي `true`؛ `false` يعطّل الشريط).
- `translation`: إعدادات الترجمة (CLI واللوحة) — `provider` (`mymemory` افتراضيًا أو `libretranslate`، و`null` للتعطيل) و`libretranslate_url` و`source` (`auto` أو رمز لغة) و`target` و`network_consent` (موافقة دائمة لمزوّدات الشبكة، الافتراضي `false`).

### الاختبارات التكاملية (WSL مع Sway/grim/xdotool/Xvfb/openbox)

```bash
bash scripts/test-m1-sway.sh   # Sway headless: 121 تأكيدًا، السجل docs/verification/wsl-sway/m1-sway.log
bash scripts/test-m1-x11.sh    # Xvfb+openbox: 90 تأكيدًا، السجل docs/verification/xvfb/m1-x11.log
bash scripts/test-translate.sh # CLI الترجمة مع خادم وهمي محلي: 28 تأكيدًا، السجل docs/verification/translate/translate.log
```

## الدعم حسب البيئة (M1)

| البيئة | الحقن | النافذة بلا تركيز | تبديل اللغة | الصينية | الحافظة | الحالة |
|---|---|---|---|---|---|---|
| Sway / wlroots Wayland | `zwp_virtual_keyboard_v1` | layer-shell (top, keyboard_mode=none) | Sway IPC | StatusNotifierItem (اختُبر مع watcher وهمي) | `wlr-data-control` (آخر 8 نصوص) | **مُتحقَّق (محاكاة)** |
| X11 | XTest | WM_HINTS.input=False + ABOVE + UTILITY؛ أول map يستعيد التركيز تلقائيًا؛ الإخفاء عبر ICCCM iconify | XKB groups | StatusNotifierItem (اختُبر مع watcher وهمي) | XFixes CLIPBOARD (INCR يُرفض برسالة) | **مُتحقَّق (محاكاة)** |
| GNOME Wayland | غير منفَّذ (يلزم RemoteDesktop portal) | — | — | — | **partial** |
| KDE Wayland / Hyprland | غير منفَّذ | — | — | — | غير مُتحقَّق |

التفاصيل الكاملة في `docs/platform-support.md`.

## الرخصة

GPL-3.0-or-later — انظر `LICENSE` و`docs/adr/ADR-0003-license-proposal.md`.
