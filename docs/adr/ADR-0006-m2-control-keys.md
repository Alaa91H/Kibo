# ADR-0006: مفاتيح التحكم (Tab، Delete، الأسهم الأفقية)

- الحالة: **مقبول**
- التاريخ: 2026-12-26
- السياق: بعد M1 وM2أ بقيت الأسهم وTab وDelete ضمن «غير منفَّذ بعد» في ADR-0005.
  الأقسام 8–15 من `PROMPT.md` ما زالت غير متوفرة. أُضيفت الآن مفاتيح التحكم التي
  يمكن التحقق منها بسلوك واضح في حقل إدخال أحادي السطر (GTK Entry).

## 1. النطاق

- صف رابع جديد في **صفحة الحروف فقط** (`letters`): `⇥` (Tab)، `←` (Left)، `→` (Right)،
  `⌦` (Delete) بهذا الترتيب. صفوف الحروف الثلاثة والصف السفلي لا تتغير، لذا تبقى
  فهارس الصفوف 0–3 كما هي في الاختبارات الحالية.
- الصف لا يظهر في صفحات `symbols`/`emoji`/`clipboard`.
- **الأسهم العلوية/السفلية وتكرار الضغط (repeat) مؤجَّلة**: لا يمكن التحقق منها
  بسلوك مميز في حقل GTK أحادي السطر المستخدم في الاختبارات.
- مفاتيح التحكم تُرسَل أحداث مفتاح (ضغط + تحرير)، لا نصًا.

## 2. الحقن

- `kibo_platform::inject::ControlKey` صار: `Backspace` (14)، `Tab` (15)، `Enter` (28)،
  `Left` (105)، `Right` (106)، `Delete` (111) — أكواد evdev.
  - `name()` يعيد `backspace`/`tab`/`enter`/`left`/`right`/`delete` لسطر
    `KIBO key control=<name> injected=<bool>` ورسائل الخطأ؛ لم يعد في `rows.rs` اسم
    محلي لكل مفتاح.
- Wayland: نفس مسار `Backspace`/`Enter` (`vkbd::tap_layout_key` — keymap نصي مبني من
  تخطيط `us`، keycode = evdev + 8). اختبار وحدة جديد في `keymap_text.rs` يتحقق من أن
  keymap `us` المُصرَّف يعطي keysyms: BackSpace، Tab، Return، Left، Right، Delete
  لأكواد evdev هذه.
- X11: نفس مسار `xtest::tap_evdev` (40ms بين الضغط والتحرير).
- `KeyKind` في التطبيق صار `Text | Shift | Control(ControlKey)` بدل `Backspace | Enter`
  المنفصلين؛ معالج النقر لفرع `Control` واحد لكل المفاتيح.

## 3. الواجهة

- أحجام أزرار الصف: Shift/Tab/Left/Right 52×44، Backspace/Delete 56×44، Enter 64×44،
  المسافة 200×44 (تبقى بقية المفاتيح بحجمها الطبيعي).
- رموز i18n الجديدة في `ar` و`en`: `tab: "⇥"`، `left: "←"`، `right: "→"`،
  `delete: "⌦"`.
- وضع `--test-io`: الصف يظهر تلقائيًا في كتلة الهندسة (`KIBO key_geom row=4 ...`)
  لأنها تُبنى من نفس `key_specs_for`.

## 4. الاختبارات

- وحدات: kibo-core 20، kibo-platform 17 (اختباران جديدان: أكواد evdev والأسماء، واختبار
  keysyms لتخطيط `us`)، kibo-app 3.
- `spawn_agents/harness` (`spikes/harness/python/field_gtk.py`): الحقل صار داخل
  `Gtk.Box` مع زر `next` ثانٍ، وأُضيف `Gtk.EventControllerFocus` يعدّ `entry_focus_out`
  عند مغادرة الحقل — بهذا يصبح تسليم Tab قابلًا للملاحظة (ينتقل التركيز إلى الزر
  التالي داخل التطبيق) دون أن يتغير تركيز النافذة.
- `scripts/test-m1-sway.sh` → PASS=80 FAIL=0: المرحلة A تغطي Left+Delete (حذف الحرف
  قبل المؤشر)، Right (إلحاق حرف في النهاية)، Tab (`entry_focus_out` يزيد)، وبقاء
  تركيز النافذة (`focus_cycles=1`).
- `scripts/test-m1-x11.sh` → PASS=72 FAIL=0: نفس التغطية على X11 مع التحقق من
  `xdotool getwindowfocus` وبقاء `focus_cycles`، وعدم انهيار Openbox.
- بعد اختبار رفض `INCR` على X11 يوقف الاختبار مالك `xclip` الكبير قبل النسخ التالي:
  بدونه بقي المالك القديم يتنازع على التحديد ولم يصل النسخ متعدد الأسطر إلى المراقب.

## 5. غير منفَّذ بعد

- الأسهم العلوية/السفلية (Up/Down)، مفاتيح مكررة (repeat)، Home/End/PageUp/PageDown.
- صف التحكم في صفحات غير صفحة الحروف.
- بقية عناصر M2: الترجمة، مساعد الكتابة، الإدخال الصوتي، الإعدادات/السمات، مراقبة
  تغيير التخطيط الخارجي، GNOME/KDE/Hyprland، عتاد حقيقي.
