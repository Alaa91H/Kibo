# Kibo — سجل التقدم

## الحالة
المرحلة: 0 (إثبات الجدوى) — مكتملة، **بانتظار قرار Go/No-Go واختيار الرخصة** | آخر تحديث: 2026-12-26

## المهام

### المرحلة 0 — إثبات الجدوى
- [x] تهيئة بيئة التطوير: WSL2 Ubuntu 24.04، Rust stable 1.99.1، Sway 1.9 headless، Xvfb+openbox، أدوات GTK/XKB/Wayland/X11/AT-SPI (مُتحقَّق: `scripts/wsl-provision.sh`)
- [x] بناء `gtk4-layer-shell 1.3.0` من المصدر (غير متوفرة في Ubuntu 24.04؛ sha256 `1ebb01ab…c593192`) (مُتحقَّق: `scripts/wsl-install-layer-shell.sh`)
- [x] `kibo-inject`: حقن Wayland (`zwp_virtual_keyboard_v1`، keymap نصي وتعيين التخطيط) وX11 (XTest + keycode احتياطي) والمؤشر الوهمي (مُتحقَّق (محاكاة): Sway headless + Xvfb)
- [x] S1 على Sway headless: 20 ضغطة `a` + 20 نقرة مؤشر حقيقية على overlay مع بقاء التركيز (مُتحقَّق (محاكاة): `docs/verification/wsl-sway/{inject-sway,overlay-sway}.log` 10/10 و15/15)
- [x] S1 على X11: XTest إلى GTK4 وQt5، و20 نقرة على overlay X11 بلا سرقة تركيز (مُتحقَّق (محاكاة): `docs/verification/xvfb/x11-spike.log` 25/25)
- [x] S2: `مرحباً 👩🏽‍💻 ß` دون المساس بالحافظة (مُتحقَّق (محاكاة): Sway + X11)
- [x] S3: «لا» = U+0644 U+0627 بعد تحويل `UFEFB`، والتشكيل يلتصق صحيحًا (مُتحقَّق (محاكاة): Sway + X11)
- [x] S4: layer-shell فوق النوافذ + تحريك بالهوامش + سحب بالمقبض (Sway)؛ إرشادات X11 + فوق النوافذ + تحريك/سحب (X11) (مُتحقَّق (محاكاة))
- [x] S5: Sway IPC (قراءة/تبديل/مراقبة) بجهاز لوحة مفاتيح افتراضية وإعداد `xkb_layout us,ara` (مُتحقَّق (محاكاة): 4/4)؛ X11 XKB (مُتحقَّق (محاكاة))
- [x] S6: مراقبة الحافظة بلا تركيز: `zwlr_data_control_manager_v1` على Sway 1.9 وXFixes على X11 (مُتحقَّق (محاكاة))
- [x] S7: AT-SPI: أحداث تركيز وتمييز حقل كلمة المرور دون قراءة نصوص (مُتحقَّق (محاكاة): Xvfb+GTK4 فقط)
- [x] S8: `StatusNotifierItem` عبر `ksni` مع مضيف وهمي، وإعادة تسجيل بعد إعادة تشغيله (مُتحقَّق (محاكاة): 12/12)
- [x] `kibo-probe`: فحص القدرات (نص + JSON) على Sway وXvfb (مُتحقَّق (محاكاة))
- [x] `docs/platform-support.md` (مصفوفة S1–S8 × البيئات + الأدلة)
- [x] ADR-0001 (الحقن والـ backend)، ADR-0002 (أداة الواجهة)، ADR-0003 (مقترح الرخصة)
- [x] سكربت وخطوات البيئات غير المتوفرة: `scripts/phase0-collect.sh` و`docs/external-phase0.md`
- [x] `just check`: fmt + clippy `-D warnings` + اختبارات كل النماذج (مُتحقَّق: `docs/verification/check-spikes.log`)
- [ ] **قرار المستخدم:** Go/No-Go للمرحلة 1
- [ ] **قرار المستخدم:** الرخصة (مقترح: GPL-3.0-or-later)
- [ ] **قرار المستخدم:** خيار GNOME Wayland (امتداد Shell / نافذة XWayland / GNOME partial)
- [ ] الأقسام 8–15 من `PROMPT.md` (غير موجودة في الملف المرفق؛ تنتهي عند VO-08)

### اختبارات خارج WSL (غير مُتحقَّق)
- [ ] GNOME Wayland (S1–S8) — يلزم جهاز حقيقي
- [ ] KDE Wayland (S1–S8، `ext-data-control`، `org.kde.keyboard`) — يلزم جهاز حقيقي
- [ ] Hyprland — يلزم جهاز حقيقي
- [ ] Sway حقيقي بلوحة مفاتيح فعلية ولوحة صينية حقيقية (S5، S8)
- [ ] Qt وChromium على Wayland (S1–S3)
- [ ] شاشة لمس حقيقية (S1)

## آخر أوامر ونتائجها
- `bash scripts/check-spikes.sh` → fmt OK، clippy بلا تحذيرات، اختبارات كل النماذج ناجحة (`docs/verification/check-spikes.log`)
- `spike-wlroots-inject.sh` → PASS=10 FAIL=0
- `spike-wlroots-overlay.sh` → PASS=15 FAIL=0
- `spike-wlroots-inputsrc.sh` → PASS=4 FAIL=0
- `spike-x11.sh` → PASS=25 FAIL=0
- `sni-selftest.sh` → 12 passed, 0 failed (mock watcher)
- `clip-selftest.sh` → PASS (Wayland wlr-data-control + X11 XFixes)
- `inputsrc-selftest.sh` → X11 9 PASS / 0 FAIL / 1 SKIP؛ Sway 9 PASS / 0 FAIL / 1 SKIP + مسارات الخطأ؛ `spike-wlroots-inputsrc.sh` (Sway مع جهاز لوحة مفاتيح افتراضية) PASS=4 FAIL=0
- `just check` → exit 0
- `spike-wlroots-inject.sh` → PASS=10 FAIL=0 (بعد التعديلات النهائية)
- `atspi-selftest.sh` → PASS (Xvfb + GTK4)
- `spike-probe.sh` → تقرير Sway وXvfb وSway+mock watcher

## قرارات
- ADR-0001 (مقترح): اختيار الـ backend بفحص القدرة؛ `virtual-keyboard-v1` على wlroots، RemoteDesktop portal (غير منفَّذ) لبقية Wayland، XTest على X11؛ تحويل `UFEFB` إلى U+0644 U+0627؛ اتصال virtual-keyboard دائم؛ لا uinput/ydotool.
- ADR-0002 (مقترح): GTK4 + libadwaita + gtk4-layer-shell 1.3.0 (من المصدر على Ubuntu 24.04) + gdk4-x11/x11rb؛ إزالة `WM_TAKE_FOCUS` و`WM_HINTS.input=False` بعد map؛ خيار GNOME بانتظار المستخدم.
- ADR-0003 (مقترح، بانتظار المستخدم): GPL-3.0-or-later. القيمة الحالية في `Cargo.toml` مؤقتة.
- قرار تنفيذي: أسماء المفاتيح `UFEFB`/`Arabic_fathatan` (وليست أسماء عربية)؛ السحب عبر مقبض سفلي وتثبيته عند `drag-end`؛ اختبار S5 على Sway يتطلب جهاز لوحة مفاتيح افتراضية وإعداد `xkb_layout us,ara`.

## قيود وأعطال مفتوحة
- `WM_TAKE_FOCUS` من GTK يسرق التركيز على Openbox عند النقر؛ عولج بإزالته بعد map (S1 X11).
- عند أول map على Openbox (`focusNew=yes`) تأخذ المنصة التركيز مرة واحدة قبل تطبيق الإرشادات؛ يلزم حل في المنتج (إعادة التركيز للنافذة السابقة أو بديل).
- السحب على X11: إزاحة (40,−32) بدل (40,−30) (فرق بكسلين من تقريب حدث المؤشر).
- `virtual_keyboard_unstable_v1` غير مشحون في wayland-protocols 0.32 → XML منسوخ من wlroots 0.17.1.
- اختبار AT-SPI على Wayland وQt/Chromium غير مُتحقَّق؛ اختبار الصينية على لوحة حقيقية غير مُتحقَّق.
- `libgtk4-layer-shell-dev` غير متوفرة في Ubuntu 24.04 → بناء من المصدر.
- `cargo-deny` و`cargo-machete` غير مثبّتين في بيئة WSL (لم تُضف `deny.toml` قبل حسم الرخصة).

## الخطوة التالية
بانتظار المستخدم: Go/No-Go، الرخصة، خيار GNOME، وإرسال الأقسام 8–15 من البرومبت (المعمارية، الخصوصية، الاختبارات/CI، التوزيع، المراحل، التقارير، المراجع) قبل بدء أي كود منتج.
