# Kibo

لوحة مفاتيح افتراضية ذكية ومترجم لسطح مكتب Linux، مكتوبة بـ Rust.
المواصفات المتاحة في `PROMPT.md` (تنتهي عند VO-08؛ الأقسام 8–15 غير موجودة).

**الحالة الحالية: المرحلة 1 — نواة المنتج (M1) + المرحلة 2أ — الصفحات والإيموجي وسجل الحافظة + المرحلة 2ب — مفاتيح التحكم (Tab/Delete/الأسهم الأفقية).**
توجد لوحة مفاتيح عاملة بحقن نص عربي/إنجليزي وتبديل لغة النظام على Sway (Wayland wlroots) وX11، مع صينية وأوامر CLI و`doctor`، بالإضافة إلى صفحة أرقام/رموز (`123`)، ومنتقي إيموجي مدمج (`😀`)، وسجل حافظة يُراقَب بلا تركيز (`📋`)، وصف تحكم في صفحة الحروف (`⇥` `←` `→` `⌦`).
الميزات الأخرى (الترجمة، مساعد الكتابة، الإدخال الصوتي، الأسهم العلوية/السفلية، الإعدادات) **غير منفَّذة بعد** — انظر `PROGRESS.md` و`docs/adr/ADR-0004-product-architecture-m1.md` و`docs/adr/ADR-0005-m2-pages-emoji-clipboard.md` و`docs/adr/ADR-0006-m2-control-keys.md`.

## البنية

| المسار | المحتوى |
|---|---|
| `crates/kibo-core` | منطق نقي: `keys` (keysym → نص + تفكيك ربطات العربية)، `layout` (صفوف XKB)، `config` (JSON) |
| `crates/kibo-platform` | تكامل لينكس: حقن (`zwp_virtual_keyboard_v1` / XTest)، فحص القدرات، محوّلات مصدر الإدخال (Sway IPC / X11 XKB)، الصينية (ksni) |
| `crates/kibo-app` | التنفيذي `kibo`: نافذة GTK4 + layer-shell/X11 hints، صفحات (حروف/123/إيموجي/حافظة)، Shift، زر اللغة، سحب، i18n ar/en |
| `spikes/` | نماذج المرحلة 0 (إثبات الجدوى) وأدلتها |
| `docs/` | `platform-support.md`، ADR-0001..0006، `verification/` (سجلات التشغيل) |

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
| `kibo doctor [--json]` | فحص القدرات: كل ميزة `supported` / `partial` / `unsupported` مع السبب؛ `clipboard watch` و`emoji panel` صادقان حسب البيئة، وغير المنفَّذ (الترجمة، مساعد الكتابة، الصوت) يُعلن `unsupported` بصراحة |
| `kibo translate ...` | **غير مدعوم في M1**: رسالة صريحة ورمز خروج 2 |
| `kibo --test-io` | وضع الاختبارات: يطبع هندسة المفاتيح ويقرأ أوامر من stdin |

### الصفحات (M2أ)

شريط الأدوات فيه أزرار إضافية: `123`/`abc` (صفحة الأرقام والرموز)، `😀` (32 إيموجي في 4 صفوف)، `📋` (سجل الحافظة). النقر على زر مفتوح مرة أخرى يعيد إلى صفحة الحروف.

- **الحافظة**: تُراقَب بلا تركيز عبر `wlr-data-control` على Wayland أو XFixes على X11؛ يُحفظ آخر 8 نصوص (الأحدث أولًا، بلا تكرار). النص > 2000 حرف يُرفض برسالة، ونقل X11 الكبير (`INCR`) يُرفض برسالة صريحة. النقر على عنصر يكتب نصه في التطبيق النشط؛ النصوص متعددة الأسطر تُكتب بإرسال Enter بين الأسطر و`tab` يصير مسافة. السجل في الذاكرة فقط؛ لا لصق مباشر ولا صور.
- **الإيموجي**: قائمة ثابتة مختارة (بلا بحث أو تصنيفات بعد).
- **123**: أرقام غربية ورموز ASCII مع `⌫` (في الصف الثالث فقط) ومسافة و`⏎`.
- عرض النافذة ثابت كحد أدنى عبر الصفحات؛ الارتفاع يتبع عدد الصفوف.

### مفاتيح التحكم (M2ب)

صف رابع في صفحة الحروف فقط: `⇥` (Tab)، `←` (يسار)، `→` (يمين)، `⌦` (Delete أمامي). تُرسَل أحداث مفتاح حقيقية عبر نفس مسار `⌫`/`⏎` (Wayland vkbd keymap `us`، X11 XTest) فتعمل مع تركيز النافذة في التطبيق. الأسهم العلوية/السفلية وتكرار الضغط **غير منفَّذة بعد**.

### الإعداد

`$XDG_CONFIG_HOME/kibo/config.json` (أو `~/.config/kibo/config.json`) — كل الحقول اختيارية:

```json
{
  "keyboard": {
    "side_margin": 24,
    "bottom_margin": 24,
    "always_on_top": true,
    "layout_override": null
  }
}
```

- `side_margin` / `bottom_margin`: الموضع الابتدائي (على Wayland هامش layer-shell؛ على X11 موضع البداية).
- `always_on_top`: يُطبَّق على X11 (`_NET_WM_STATE_ABOVE`)؛ على Wayland النافذة في الطبقة `top` دائمًا.
- `layout_override`: اسم XKB مثبّت بدل تخطيط النظام (مثل `"ara"`).

### الاختبارات التكاملية (WSL مع Sway/grim/xdotool/Xvfb/openbox)

```bash
bash scripts/test-m1-sway.sh   # Sway headless: 80 تأكيدًا، السجل docs/verification/wsl-sway/m1-sway.log
bash scripts/test-m1-x11.sh    # Xvfb+openbox: 72 تأكيدًا، السجل docs/verification/xvfb/m1-x11.log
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
