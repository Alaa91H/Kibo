# ADR-0001: مسارات حقن المفاتيح واختيار الـ backend

- الحالة: **مقترح** (المرحلة 0 مكتملة؛ ينتظر قرار Go/No-Go من المستخدم)
- التاريخ: 2026-12-26
- تتعلق بـ: S1، S2، S3 (PROMPT.md §3، §4)

## السياق

Kibo لوحة مفاتيح افتراضية يجب أن تكتب في التطبيق المركّز دون أن تسحب التركيز إليه.
PROMPT.md §3 يحدد مسارات المنصات: `zwp_virtual_keyboard_v1` على wlroots، وRemoteDesktop portal على GNOME/KDE Wayland، وXTest على X11. نتائج المرحلة 0 (انظر `docs/platform-support.md`):

- Sway 1.9 headless: `zwp_virtual_keyboard_v1` حقن 20/20 ضغطة ونصًا كامل Unicode، مع بقاء التركيز.
- Xvfb + openbox: XTest حقن 20/20 في GTK4 وQt5، ونصًا عربيًا ومزخرفًا.
- حقن تخطيط `ara` الخام يُسلِّم `U+FEFB` لمفتاح «لا»، وليس U+0644 U+0627.
- إنشاء اتصال virtual-keyboard لكل ضغطة يفشل (تبديل قدرة اللوحة في المقعد).
- `wayland-protocols` 0.32 لم يعد يشحن `virtual_keyboard_unstable_v1`.

## القرار (مقترح)

1. **اختيار الـ backend بفحص القدرة وقت التشغيل (`kibo-probe`)، لا باسم سطح المكتب:**
   - **Wayland + `zwp_virtual_keyboard_manager_v1`:** المسار الافتراضي (Sway، Hyprland، والأرجح أي wlroots). يوجد manager → `supported`.
   - **Wayland بلا virtual-keyboard + RemoteDesktop portal:** `partial` حتى يُنفَّذ مسار portal: `CreateSession` ← `SelectDevices` (keyboard، `persist_mode`، `restore_token`) ← `Start` ← `ConnectToEIS` (libei أولًا) أو `NotifyKeyboard` كبديل. غير منفَّذ في المرحلة 0.
   - **Wayland بلا أي منهما:** `Unsupported` مع سبب ظاهر.
   - **X11 (جلسة X11 حقيقية، لا XWayland):** XTest.
   - XWayland ليس جلسة X11: القرار يعتمد على `XDG_SESSION_TYPE`/`WAYLAND_DISPLAY` ثم القدرات.
2. **فصل المفاتيح عن النص:**
   - المفاتيح العادية تُرسل كأحداث مفاتيح من keymap التخطيط النشط (XKB keycode، وevdev = XKB − 8 في Wayland).
   - أي keysym ينتج أكثر من محرف أو محرفًا غير مباشر يُحوَّل أولًا إلى نص عبر XKB (`text_for_keysym`): `UFEFB` → U+0644 U+0627. التشكيل يُرسل كنص.
   - الأحرف غير الموجودة في التخطيط (Emoji، ß، إلخ) تُرسل عبر keymap مؤقت «نصي»: في Wayland keymap كامل يعيّن evdev 2..101 (حتى 100 محرف مميز)؛ في X11 إعادة تعيين keycode احتياطي واحد (248) عبر `change_keyboard_mapping` ثم إرجاعه.
3. **Wayland virtual-keyboard:** اتصال واحد دائم (`kibo-inject vkbd-serve` في النموذج)، رفع keymap واحد، ثم إرسال الضغطات. إعادة تعيين المعدِّلات إلى الصفر عند الإخفاء/الخطأ/الخروج/`SIGTERM` (KB-06 لاحقًا). لتبديل التخطيط يُرفع keymap التخطيط الجديد (المبنِي من `xkb-data` عبر xkbcommon) بدل اتصال جديد.
4. **حدود صلبة:** لا `uinput`، ولا `ydotool`، ولا root، ولا udev. المسارات أعلاه فقط.
5. **لا نجاح وهمي:** أي مسار غير مُتحقَّق يظهر `partial`/`unsupported` مع السبب في `kibo-probe` وواجهة المستخدم.

## البدائل المرفوضة

- **libei مباشرة بلا portal:** لا يمنح صلاحية الإدخال في GNOME/KDE دون portal؛ لا يعمل في wlroots.
- **uinput/ydotool:** مخالف لقاعدة §2.4 ويتطلب صلاحيات نظام.
- **حقن اختصارات تبديل لغة النظام:** مخالف لـ IN-04، ويسبب حلقات صدى.
- **`wlr-virtual-pointer` لحقن النقر على المفاتيح كبديل عن virtual-keyboard:** يستخدم في النموذج فقط لمحاكاة نقر المستخدم على الـ overlay، وليس مسار إدخال النص.

## التبعات

- يلزم في Wayland إبقاء اتصال virtual-keyboard حيًا طوال عمر النافذة؛ فقدانه يجب أن يعيد الاتصال ويرفع keymap من جديد ويعيد تعيين المعدِّلات.
- X11 يفترض وجود keycode احتياطي غير مستخدم (عُثر على 248 فارغًا في Xvfb)؛ يجب البحث عنه ديناميكيًا وإظهار خطأ واضح إن لم يوجد.
- RemoteDesktop portal وlibei يبقيان عملًا مطلوبًا للمرحلة التالية (GNOME/KDE).
- اختبارات S1–S3 على Qt/Chromium في Wayland وGNOME/KDE الحقيقيين ما زالت مطلوبة خارج WSL.
