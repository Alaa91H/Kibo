# اختبارات المرحلة 0 على بيئات حقيقية (خارج WSL)

كل ما في `docs/platform-support.md` جرى داخل WSL2 (Sway headless، Xvfb+openbox، مضيف صيني وهمي).
البيئات التالية **غير مُتحقَّقة** ويلزم تشغيل هذه الخطوات عليها وإرسال النتائج:

- GNOME Wayland (Ubuntu/Fedora الحديثة)
- KDE Plasma Wayland (Plasma 6.4+ لـ `ext-data-control`)
- Sway أو Hyprland حقيقي بلوحة مفاتيح فعلية ولوحة صينية حقيقية
- X11 حقيقي: Xfce أو Cinnamon (وGTK/Qt/Chromium)
- شاشة لمس حقيقية (S1: «النقر واللمس»)

## 1. المتطلبات

- Rust stable (rustup) + `clang` + `pkg-config`.
- حزم GTK4/libadwaita كما في PROMPT.md §5. إن لم تتوفر `gtk4-layer-shell`:
  `bash scripts/wsl-install-layer-shell.sh` (مكتوب لـ Ubuntu 24.04؛ يبني 1.3.0 من المصدر؛ يتطلب صلاحيات root).
- أدوات مساعدة: `python3-gi gir1.2-gtk-4.0` (حقل GTK)، `python3-pyqt5` (حقل Qt)، `chromium` (أو متصفح Chromium آخر)، `xdotool`/`xprop`/`xclip` على X11، `wl-clipboard`/`grim` على Wayland، `xdotool`، `at-spi2-core`.
- على Wayland: `gtk4-layer-shell` مثبّتة (`pkg-config --modversion gtk4-layer-shell-0`).

## 2. جمع الأدلة تلقائيًا

```bash
bash scripts/phase0-collect.sh
```

يبني النماذج في `~/kibo-phase0-target`، يشغّل `kibo-probe` (نص + JSON)، ويفحص ما ينطبق على جلستك
(Sway IPC، حالة الصينية، XKB، مراقبة الحافظة XFixes، AT-SPI، `kibo-inject info`)،
ويكتب `phase0-report/<host>-<date>/` وملف `.tar.gz` أرسله لي.

السكربت **لا** يقرأ محتوى الحافظة ولا يحقن أي إدخال.

## 3. اختبارات تفاعلية يدوية

لكل اختبار: شغّل النموذج، نفّذ الخطوات، سجّل النتيجة (نجاح/فشل + لقطة شاشة/سجل) في مجلد التقرير.

### S1 — الكتابة دون سرقة التركيز (GTK، Qt، Chromium، لمس)

1. على Sway/Hyprland (Wayland):
   ```bash
   # من جذر المستودع (Wayland أصلي، ليس XWayland)
   export BIN=~/kibo-phase0-target
   GTK_USE_PORTAL=0 python3 spikes/harness/python/field_gtk.py --out /tmp/kibo-field.json --title KiboField &
   # امنح الحقل التركيز، ثم شغّل المنصة:
   GDK_BACKEND=wayland $BIN/overlay/debug/kibo-overlay --backend wayland &
   ```
   انقر مفتاح `a` في المنصة 20 مرة. المتوقع: `text` في `/tmp/kibo-field.json` = 20 حرف `a`، و`active=true`، و`focus_cycles=1`.
2. أعِد مع حقل Qt: `QT_QPA_PLATFORM=wayland python3 spikes/harness/python/field_qt.py --out /tmp/kibo-qt.json --title KiboFieldQt` (أو `QT_QPA_PLATFORM=xcb`).
3. أعِد مع Chromium: افتح صفحة فيها `<textarea>` (مثل `data:text/html,<textarea autofocus style="width:100%%;height:100%%"></textarea>`) وانقر داخله. المتوقع: 20 `a` وتركيز باقٍ.
4. على X11 (Xfce/Cinnamon):
   ```bash
   $BIN/overlay/debug/kibo-overlay --backend x11 &
   xprop -id <XID من سطر OVERLAY ready> WM_HINTS _NET_WM_STATE _NET_WM_WINDOW_TYPE WM_PROTOCOLS
   ```
   المتوقع: `Client accepts input or input focus: False`، `_NET_WM_STATE_ABOVE`، `_NET_WM_WINDOW_TYPE_UTILITY`، ولا `WM_TAKE_FOCUS` في `WM_PROTOCOLS`. ثم كرر النقر 20 مرة على GTK وQt وChromium.
5. اللمس: إن وُجدت شاشة لمس، المس مفتاح `a` 20 مرة وتحقق من نفس الشرط.
6. **GNOME Wayland:** سجّل `kibo-probe` (المتوقع: `key injection partial` بسبب RemoteDesktop portal، و`no focus steal unsupported` بسبب غياب layer-shell). هذا يحدد خيار GNOME في ADR-0002.

### S2 — Unicode خارج التخطيط

مع تخطيط إنجليزي وحقل مركّز:
```bash
$BIN/inject/debug/kibo-inject vkbd-text --text $'مرحباً 👩🏽‍💻 ß'   # Wayland (Sway/Hyprland)
$BIN/inject/debug/kibo-inject xtest-text --text $'مرحباً 👩🏽‍💻 ß'  # X11
```
المتوقع: النص يظهر مطابقًا (13 محرفًا)، والحافظة لم تتغير. كرّر على GTK وQt وChromium.

### S3 — العربية

```bash
# تخطيط عربي مفعّل في الجلسة (أو setxkbmap -layout ara على X11)
$BIN/inject/debug/kibo-inject info --layout ara --keysym UFEFB   # يعرض produced_text=«لا»
$BIN/inject/debug/kibo-inject xtest-text --text "مَرْحَبًا"      # X11
$BIN/inject/debug/kibo-inject vkbd-text --text "مَرْحَبًا"       # Wayland
```
المتوقع: «لا» = U+0644 U+0627 (وليس U+FEFB)، والتشكيل ملتصق صحيحًا في GTK وQt وChromium.

### S4 — البقاء فوق النوافذ والموضع

- افتح نوافذ فوق المنصة، حرّك المنصة من المقبض السفلي، وتأكد أنها تبقى ظاهرة وأن النقر على مفاتيحها لا يسحب التركيز.
- على Wayland مع compositor آخر (Hyprland): تأكد أن `zwlr_layer_shell_v1` يعمل بنفس السلوك.

### S5 — مصدر الإدخال

- Sway حقيقي: `$BIN/inputsrc/debug/kibo-inputsrc sway --check` ثم `--next` ثم `--watch --seconds 5` مع تغيير التخطيط من النظام.
- KDE: سجّل وجود `org.kde.keyboard` و`/Layouts` (غير منفَّذ في المرحلة 0).
- GNOME: لا API عام (غير متاح).
- Hyprland: سجّل وجود `hyprctl` وسلوك التخطيط (غير منفَّذ).

### S6 — الحافظة

- Sway/Hyprland: `$BIN/clip/debug/kibo-clip watch --seconds 6` ثم انسخ نصًا من تطبيق آخر (المتوقع حدث انتخاب).
- KDE Plasma 6.4+: تحقق أن الـ compositor يعرض `ext_data_control_manager_v1` (probe يطبع `data-control(wlr/ext)`).
- X11: `$BIN/clip/debug/kibo-clip x11-watch --seconds 6` مع `printf hi | xclip -selection clipboard`.

### S7 — AT-SPI

- على Wayland: `GTK_A11Y=atspi $BIN/atspi/debug/kibo-atspi --watch --seconds 8` مع تركيز حقل عادي ثم حقل كلمة مرور في تطبيق GTK4. المتوقع: أحداث تركيز مع `password=true` لحقل كلمة المرور، ودون أسماء/نصوص.
- على X11: `gtk4` حقل AT-SPI غالبًا يعمل؛ اختبر أيضًا Qt/Chromium إن أمكن (غير مُتحقَّق).

### S8 — الصينية

- على KDE (أو Sway مع waybar): شغّل `$BIN/sni/debug/kibo-sni --wait`، تحقق من ظهور الأيقونة `AR`، انقر عليها (قائمة: إظهار/إخفاء، الوضع، المصدر الحالي، التالي، الإعدادات، خروج) وتغيّر العنوان عند النقر، ثم أعِد تشغيل المضيف/اللوحة وتحقق من إعادة التسجيل.
- على GNOME بلا امتداد AppIndicator: المتوقع `tray: unsupported (no StatusNotifierWatcher)` مع بديل واضح.

## 4. ما أرسله لي

- `phase0-report/<host>-<date>.tar.gz` من السكربت.
- سجلات/لقطات الاختبارات التفاعلية التي نفّذتها (S1 على GTK/Qt/Chromium/اللمس، S2، S3، S4، S5، S7، S8).
