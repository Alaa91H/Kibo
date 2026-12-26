# Kibo

لوحة مفاتيح افتراضية ذكية ومترجم لسطح مكتب Linux، مكتوبة بـ Rust.
المواصفات المتاحة في `PROMPT.md` (تنتهي عند VO-08؛ الأقسام 8–15 غير موجودة).

**الحالة الحالية: المرحلة 1 — نواة المنتج (M1).**
توجد لوحة مفاتيح عاملة بحقن نص عربي/إنجليزي وتبديل لغة النظام على Sway (Wayland wlroots) وX11، مع صينية وأوامر CLI و`doctor`.
الميزات الأخرى (الترجمة، الإيموجي، سجل الحافظة، مساعد الكتابة، الإدخال الصوتي، الوضع الكامل 123، الإعدادات) **غير منفَّذة بعد** — انظر `PROGRESS.md` و`docs/adr/ADR-0004-product-architecture-m1.md`.

## البنية

| المسار | المحتوى |
|---|---|
| `crates/kibo-core` | منطق نقي: `keys` (keysym → نص + تفكيك ربطات العربية)، `layout` (صفوف XKB)، `config` (JSON) |
| `crates/kibo-platform` | تكامل لينكس: حقن (`zwp_virtual_keyboard_v1` / XTest)، فحص القدرات، محوّلات مصدر الإدخال (Sway IPC / X11 XKB)، الصينية (ksni) |
| `crates/kibo-app` | التنفيذي `kibo`: نافذة GTK4 + layer-shell/X11 hints، صفوف ديناميكية، Shift، زر اللغة، سحب، i18n ar/en |
| `spikes/` | نماذج المرحلة 0 (إثبات الجدوى) وأدلتها |
| `docs/` | `platform-support.md`، ADR-0001..0004، `verification/` (سجلات التشغيل) |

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
| `kibo doctor [--json]` | فحص القدرات: كل ميزة `supported` / `partial` / `unsupported` مع السبب؛ الميزات غير المنفَّذة في M1 (الحافظة، الترجمة، الإيموجي، مساعد الكتابة، الصوت) تُعلن `unsupported` بصراحة |
| `kibo translate ...` | **غير مدعوم في M1**: رسالة صريحة ورمز خروج 2 |
| `kibo --test-io` | وضع الاختبارات: يطبع هندسة المفاتيح ويقرأ أوامر من stdin |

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
bash scripts/test-m1-sway.sh   # Sway headless: 47 تأكيدًا، السجل docs/verification/wsl-sway/m1-sway.log
bash scripts/test-m1-x11.sh    # Xvfb+openbox: 46 تأكيدًا، السجل docs/verification/xvfb/m1-x11.log
```

## الدعم حسب البيئة (M1)

| البيئة | الحقن | النافذة بلا تركيز | تبديل اللغة | الصينية | الحالة |
|---|---|---|---|---|---|
| Sway / wlroots Wayland | `zwp_virtual_keyboard_v1` | layer-shell (top, keyboard_mode=none) | Sway IPC | StatusNotifierItem (اختُبر مع watcher وهمي) | **مُتحقَّق (محاكاة)** |
| X11 | XTest | WM_HINTS.input=False + ABOVE + UTILITY؛ أول map يستعيد التركيز تلقائيًا؛ الإخفاء عبر ICCCM iconify | XKB groups | StatusNotifierItem (اختُبر مع watcher وهمي) | **مُتحقَّق (محاكاة)** |
| GNOME Wayland | غير منفَّذ (يلزم RemoteDesktop portal) | — | — | — | **partial** |
| KDE Wayland / Hyprland | غير منفَّذ | — | — | — | غير مُتحقَّق |

التفاصيل الكاملة في `docs/platform-support.md`.

## الرخصة

GPL-3.0-or-later — انظر `LICENSE` و`docs/adr/ADR-0003-license-proposal.md`.
