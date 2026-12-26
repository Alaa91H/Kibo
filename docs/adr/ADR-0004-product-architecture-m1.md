# ADR-0004: معمارية المنتج ونطاق M1

- الحالة: **مقبول**
- التاريخ: 2026-12-26
- السياق: `PROMPT.md` ينتهي عند VO-08 (الأقسام 8–15 غير موجودة). بعد «أكمل المشروع» اعتُمدت الافتراضات المقترحة: Go للمرحلة 1، رخصة GPL-3.0-or-later، GTK4، وGNOME = partial.

## 1. مساحة العمل

```
Cargo.toml            workspace: crates/kibo-core, crates/kibo-platform, crates/kibo-app (exclude = spikes)
crates/kibo-core      منطق نقي بلا نظام: keys, layout, config
crates/kibo-platform  تكامل لينكس: inject (vkbd/xtest), keymap_text, protocol, probe, input_source, tray
crates/kibo-app       التطبيق: تنفيذي `kibo` (GTK4)، i18n، x11 hints، نافذة/صفوف/سحب
```

- `spikes/` تبقى مساحة عمل مستقلة لأدلة المرحلة 0 ولا تُبنى مع المنتج.
- `Cargo.toml` في الجذر يحمل `license = "GPL-3.0-or-later"` و`LICENSE` هو نص GPL-3.0 الرسمي (ADR-0003).

## 2. تدفق التشغيل

1. `clap` يحل الأمر: `show` (افتراضي) | `hide` | `toggle` | `quit` | `doctor [--json]` | `translate` (غير مدعوم: رسالة صريحة ورمز خروج 2).
2. `doctor` و`translate` لا يبدآن واجهة؛ `doctor` يستدعي `kibo_platform::probe::Capabilities::detect` ويطبع القدرات وحالة كل ميزة (`supported` / `partial` / `unsupported` مع السبب) نصًا أو JSON.
3. بقية الأوامر: `GtkApplication` بمعرّف `io.github.alaa91h.Kibo` وعلم `HANDLES_COMMAND_LINE` مع `SimpleAction` لكل أمر. المثيل الأول ينشئ النافذة كسولًا (lazy) عند أول `show`/`toggle`؛ الاستدعاءات اللاحقة تُرسَل عبر D-Bus إلى المثيل الأول (مثيل واحد).
4. `KeyboardApp::create`:
   - `Capabilities::detect()` → `backend()` يختار `wayland-vkbd` أو `x11-xtest` أو يرفض برسالة صريحة (`KIBO unsupported ...`، رمز خروج 2). على Wayland يشترط `wlr-layer-shell-v1` لعرض overlay بلا تركيز.
   - `Injector::connect` **قبل** قراءة التخطيط: على Sway headless يُنشئ virtual keyboard جهاز لوحة المفاتيح الذي يُقرأ منه التخطيط.
   - قراءة الإعداد (`$XDG_CONFIG_HOME/kibo/config.json`، الافتراضي 24/24 هوامش) واللغة (`LANG`/`LC_*`: ar أو en).
   - التخطيط: `layout_override` من الإعداد، وإلا اسم التخطيط النشط من `InputSource` (Sway IPC / X11 XKB) عبر `LayoutId::from_system_name` ثم `KeyboardLayout::load` بـ xkbcommon؛ عند الفشل `us`.
   - بناء النافذة (layer-shell على Wayland، إرشادات X11 بعد map)، الصفوف، الصينية (ksni)، ثم `KIBO ready ...` و`present()`.

## 3. الصفوف والكتابة

- الصفوف الفيزيائية: AD01..AD12 (evdev 16..=27)، AC01..AC11 (evdev 30..=40)، TLDE+AB01..AB10 (41، 44..=53) — نفس تخطيط PROMPT §6.1.
- نصوص المفاتيح تأتي من xkbcommon للمستويين 0 و1 (`Shift`). `text_for_keysym` يفكّك ربطات العربية `UFEF5..UFEFC` إلى حروفها (مثل `UFEFB` → U+0644 U+0627). التشكيل يُعرض بعد دائرة منقّطة (`◌َ`).
- الصف 3 يبدأ بـ `⇧` وينتهي بـ `⌫`؛ الصف 4: `،` (أو `,` في غير العربية) + مسافة + `.` + `⏎`.
- Shift مزلاج (latch) لجلسة ضغطة واحدة ثم يُصفَّر ويعاد بناء الصفوف.
- الحقن: كل حرف يُرسَل كنص عبر keymap مؤقت (Wayland) أو keycode احتياطي (X11)؛ Backspace/Enter أحداث مفتاح حقيقية (evdev 14/28). لا نجاح وهمي: أي فشل حقن يطبع `injected=false error=...` ويظهر في شريط الحالة.
- زر اللغة يستدعي `InputSource::next_layout` (Sway: `input <id> xkb_switch_layout next`؛ X11: `XkbLatchLockState` للمجموعة التالية)، ثم يقرأ الاسم الجديد من حالة النظام ويعيد بناء الصفوف؛ إن لم يُعرف الاسم تبقى الصفوف مع رسالة «تخطيط غير مدعوم».
- على Sway يفضّل المحوّل لوحة مفاتيح **غير افتراضية** (identifier بلا `virtual_keyboard`) لأن keymap لوحة kibo يتحكم به العميل؛ وإن لم توجد سوى الافتراضية يستخدم `input type:keyboard xkb_switch_layout next`.

## 4. الصينية والإعداد

- الصينية عبر `ksni` (StatusNotifierItem) في خيط مستقل؛ القائمة: إظهار/إخفاء، خروج؛ والأوامر تُرسَل عبر قناة mpsc تُقرأ من حلقة GLib. غياب المضيف/الـ watcher يظهر في `KIBO ready tray=unavailable` ولا يعطّل التطبيق.
- الإعداد JSON مع حقول غير معروفة متجاهلة وقيم غير صالحة مرفوضة (يرجع للافتراضي مع رسالة).

## 5. الاختبارات

- اختبارات وحدة: kibo-core (صفوف ara/us، ربطات، تشكيل، أسماء تخطيطات، إعداد)، kibo-platform (keymap نصي، اختيار backend، أيقونة الصينية، ثوابت أزرار التحكم)، kibo-app (i18n، رموز الأوامر).
- وضع خفي `--test-io`: يطبع `KIBO keys_begin ... key_geom ... button ... keys_end` (إحداثيات نسبية للنافذة عبر `compute_bounds`) ويقبل أوامر stdin (`quit`, `hide`, `show`, `toggle`, `switch-layout`, `press r c`).
- `scripts/test-m1-sway.sh` (Sway headless 1280×720 + مؤشر وهمي + grim + field_gtk): 44 تأكيدًا.
- `scripts/test-m1-x11.sh` (Xvfb 1280×800 + openbox + xdotool + field_gtk): 38 تأكيدًا.

## 6. نطاق M1 (منجَز) وغير المنفَّذ

| منجَز في M1 | مؤجَّل (M2+) |
|---|---|
| نافذة مفاتيح عربية/إنجليزية ديناميكية من XKB | الترجمة (محرك + واجهة) |
| حقن نص Unicode + Backspace/Enter | الإيموجي |
| Shift (حرف واحد) | سجل الحافظة ومراقبتها |
| تبديل لغة النظام (Sway IPC، X11 XKB) | مساعد الكتابة/التشكيل/اقتراحات الكلمات |
| سحب النافذة، إخفاء/إظهار/خروج بمثيل واحد | الإدخال الصوتي |
| صينية StatusNotifierItem | الوضع الكامل (123) والأسهم/التبويب |
| `doctor` نص/JSON + رسائل unsupported صريحة | شاشة إعدادات/سمات/حجم |
| i18n ar/en للنصوص الأساسية | مراقبة تغيير التخطيط الخارجي + تحديث أيقونة الصينية |
| إعداد JSON (هوامش، تخطيط مثبّت) | Hyprland KDE GNOME adapters |
| اختبارات وحدة + تكامل Sway/X11 | حقن عبر RemoteDesktop portal/libei |

## 7. قيود معروفة

- X11: عند أول map قد يعطي Openbox (`focusNew=yes`) التركيز للنافذة مرة واحدة قبل تطبيق الإرشادات؛ النقرات اللاحقة لا تسحب التركيز. الحل المقترح لاحقًا: إعادة التركيز للنافذة السابقة.
- Sway: بعد حقن نص يستبدل keymap جهاز kibo الافتراضي؛ على سطح مكتب حقيقي يستهدف المحوّل اللوحة الفعلية، أما في بيئة بلا لوحة حقيقية (headless) فيلزم جهاز بلا حقن سابق لتبديل التخطيط.
- GNOME/KDE/Hyprland/عتاد حقيقي/شاشات لمس/لوحة صينية حقيقية/Qt وChromium على Wayland: غير مُتحقَّق.
- `PROMPT.md` §§8–15 غير متوفرة؛ قد تتطلب تعديلات على المعمارية عند وصولها.
