# ADR-0003: رخصة المشروع

- الحالة: **مقبول** — GPL-3.0-or-later (اعتُمدت التوصية بعد «أكمل المشروع»؛ إن أراد المستخدم رخصة أخرى تُستبدل قبل الإصدار)
- التاريخ: 2026-12-26

## السياق

لم تُحدَّد رخصة Kibo في PROMPT.md. Kibo تطبيق سطح مكتب (ملف تنفيذي واحد)، لا مكتبة يُربط بها. اعتُمدت GPL-3.0-or-later كقيمة نهائية في `Cargo.toml` (الجذر و`crates/*`) وأُضيف نص الترخيص الرسمي في `LICENSE`.

## الخيارات

| الرخصة | ملاءمة لتطبيق مكتبي | ملاحظات |
|---|---|---|
| **GPL-3.0-or-later** | جيدة جدًا | الأكثر شيوعًا لتطبيقات سطح المكتب الحرة (GNOME/KDE apps)؛ تمنع النسخ الاحتكاري؛ متوافقة مع كل الاعتمادات الحالية تقريبًا. |
| LGPL-3.0-or-later | متوسطة | مناسبة للمكتبات؛ لا تمنع نسخًا احتكاريًا للتطبيق؛ تعقيد إضافي بلا حاجة. |
| MPL-2.0 | جيدة | ملف-بملف copyleft؛ مناسبة لنماذج Bergamot (MPL-2.0) لكن أقل شيوعًا للتطبيقات. |
| MIT/Apache-2.0 مزدوجة | ضعيفة | الأكثر تساهلًا؛ تسمح بإعادة استعمال احتكاري؛ لا تحمي حرية المستخدم. |

## الاعتمادات الرئيسية ورخصها (تحتاج تحقيقًا آليًا عبر cargo-deny قبل المرحلة 1)

| الاعتماد | الرخصة |
|---|---|
| GTK4 / libadwaita | LGPL-2.1-or-later |
| gtk4-layer-shell | MIT |
| wayland-client / wayland-protocols | MIT |
| xkbcommon (crate) | MIT |
| x11rb | MIT / Apache-2.0 |
| zbus | MIT |
| ksni | MIT |
| atspi (crate) | MIT |
| clap / serde / anyhow | MIT / Apache-2.0 |
| نماذج Bergamot | MPL-2.0 |
| whisper.cpp | MIT |
| sherpa-onnx | Apache-2.0 |
| LanguageTool | LGPL-2.1-or-later (إن استُخدم) |

كلها متوافقة مع GPL-3.0-or-later.

## التوصية

**GPL-3.0-or-later.** تتوافق مع بقية الاعتمادات، وتحمي حرية المستخدم، وهي الشائعة لتطبيقات GNOME/GTK الحرة.

## القرار وما نُفِّذ

- `license = "GPL-3.0-or-later"` في `Cargo.toml` (workspace) وكل `crates/*/Cargo.toml`.
- `LICENSE`: نص GNU GPL الإصدار 3 الرسمي (من gnu.org/licenses/gpl-3.0.txt).
- `spikes/Cargo.toml` ما زال بقيمة placeholder من المرحلة 0 (نماذج فقط).
- لم يُضف `deny.toml` بعد؛ `cargo-deny` غير مثبّت في بيئة WSL.
