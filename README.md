# Kibo

لوحة مفاتيح افتراضية ذكية ومترجم لسطح مكتب Linux، مكتوبة بـ Rust.
المواصفات الكاملة في `PROMPT.md`.

**الحالة الحالية: المرحلة 0 (إثبات الجدوى) — مكتملة، بانتظار قرار Go/No-Go.**
لا يوجد كود منتج بعد؛ الموجود نماذج صغيرة في `spikes/` ونتائجها في `docs/`.

## أين أبدأ

| الملف | المحتوى |
|---|---|
| `PROMPT.md` | برومبت البناء الكامل (الأقسام 0–7 فقط؛ الأقسام 8–15 ناقصة) |
| `PROGRESS.md` | سجل التقدم وحالة المهام والقرارات |
| `docs/platform-support.md` | نتائج S1–S8 لكل بيئة (مُتحقَّق / غير مُتحقَّق) |
| `docs/adr/ADR-0001-...` | مسارات حقن المفاتيح واختيار الـ backend |
| `docs/adr/ADR-0002-...` | أداة الواجهة (GTK4 + layer-shell + X11) |
| `docs/adr/ADR-0003-...` | مقترح الرخصة (بانتظار القرار) |
| `docs/external-phase0.md` | خطوات الاختبار على GNOME/KDE/Sway/X11 الحقيقية |
| `docs/verification/` | سجلات كل التشغيلات |
| `spikes/` | نماذج المرحلة 0: `kibo-probe`, `kibo-inject`, `kibo-overlay`, `kibo-sni`, `kibo-clip`, `kibo-inputsrc`, `kibo-atspi` |
| `scripts/phase0-collect.sh` | جمع أدلة المرحلة 0 على جهاز حقيقي |

## التشغيل

المشروع يُبنى ويُختبر على Linux (التطوير جرى داخل WSL2 Ubuntu 24.04).

```bash
# تهيئة بيئة Ubuntu 24.04 (مرة واحدة، بصلاحيات root)
sudo bash scripts/wsl-provision.sh
sudo bash scripts/wsl-install-layer-shell.sh

# الفحص: تنسيق + clippy (بلا تحذيرات) + اختبارات كل النماذج
just check          # أو: bash scripts/check-spikes.sh
```

نماذج المرحلة 0 (من `spikes/`):

| النموذج | الوظيفة |
|---|---|
| `kibo-probe [--json]` | فحص القدرات (جلسة، globals، X11 extensions، الحافظة، الصينية، portals) |
| `kibo-inject` | حقن: `vkbd-text`/`vkbd-key`/`vkbd-serve` (Wayland)، `xtest-text`/`xtest-key` (X11)، `pointer-click`/`pointer-drag`، `info` |
| `kibo-overlay --backend wayland\|x11` | نافذة مفاتيح فوق النوافذ بلا سرقة تركيز |
| `kibo-sni [--check\|--mock-watcher\|--self-test]` | أيقونة صينية StatusNotifierItem |
| `kibo-clip` | مراقبة الحافظة (data-control على Wayland، XFixes على X11) |
| `kibo-inputsrc` | قراءة/تبديل/مراقبة مصدر الإدخال (Sway IPC، X11 XKB) |
| `kibo-atspi` | مراقبة أحداث تركيز AT-SPI وتمييز حقل كلمة المرور |

سكربتات الاختبار لكل بيئة في `spikes/scripts/` (Sway headless، Xvfb+openbox، …) والسجلات في `docs/verification/`.

## ملاحظات بيئة

- Ubuntu 24.04 لا توفر `libgtk4-layer-shell-dev`؛ يُبنى الإصدار 1.3.0 من المصدر عبر `scripts/wsl-install-layer-shell.sh`.
- `virtual_keyboard_unstable_v1` غير موجود في `wayland-protocols` 0.32؛ النُسخ الرسمية في `spikes/kibo-inject/protocols/`.
- WSL لا يكفي لاختبار GNOME/KDE الحقيقيين؛ انظر `docs/external-phase0.md`.
