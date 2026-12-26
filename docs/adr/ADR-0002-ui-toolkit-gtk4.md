# ADR-0002: أداة الواجهة (GTK4 + libadwaita + gtk4-layer-shell)

- الحالة: **مقترح** (المرحلة 0 مكتملة؛ ينتظر قرار Go/No-Go من المستخدم، وخيار GNOME)
- التاريخ: 2026-12-26
- تتعلق بـ: S1، S4، S7، وWM-01…WM-06

## السياق

يحتاج Kibo إلى:
- نافذة عائمة تبقى فوق النوافذ ولا تسحب تركيز لوحة المفاتيح (S1، S4).
- واجهة عربية RTL كاملة، إمكانية وصول (AT-SPI/Orca)، ودعم تباين عالٍ وتكبير.
- تكامل مع سطح مكتب Linux المكتبي: طبقة layer-shell في wlroots، وخصائص X11 عند الحاجة.
- مكتبة موجودة في حزم التوزيعات المذكورة في PROMPT.md §5 (`gtk4`, `libadwaita`).

## القرار (مقترح)

1. **GTK4 (4.14 على Ubuntu 24.04) + libadwaita** للواجهة، و**gtk4-layer-shell 1.3.0** لطبقة wlroots، و**gdk4-x11 + x11rb** لخصائص X11.
2. **Wayland (wlroots):** `init_layer_shell`، `namespace=kibo`، طبقة `top` (لا `overlay`)، `keyboard_mode=none`، `exclusive_zone=0`، anchors `left+bottom`، والتحريك بتغيير الهوامش. السحب عبر مقبض مخصص (شريط سفلي) وتثبيت الحركة عند `drag-end`.
   - إن لم يعرض الـ compositor `zwlr_layer_shell_v1` → `unsupported` بسبب ظاهر (لا نجاح وهمي).
3. **X11:** النافذة عبر GDK X11 ثم `x11rb` على XID:
   - `WM_HINTS.input = False` بعد map (GTK يكتب قيمه أثناء map فيطمسها).
   - حذف `WM_TAKE_FOCUS` من `WM_PROTOCOLS` (وإلا اعتُبرت النافذة globally active وأخذت التركيز عند النقر).
   - `_NET_WM_WINDOW_TYPE_UTILITY`، `_NET_WM_STATE_ABOVE` + `SKIP_TASKBAR` + `SKIP_PAGER` عبر ClientMessage (`_NET_WM_STATE_ADD`) وخاصية، `_MOTIF_WM_HINTS` بلا زخرفة.
   - إعادة تطبيق الإرشادات بعد 300ms، وتحديد الموضع بـ `ConfigureWindow`.
   - نوع النافذة و`input=False` يعطيان `partial` لأن النتيجة تعتمد على مدير النوافذ، وعند أول map قد يعطي مدير النوافذ التركيز للمنصة مرة واحدة (Openbox `focusNew`). يلزم في المنتج إعادة التركيز للنافذة السابقة تلقائيًا أو تجربة DOCK/تأجيل.
4. **`gtk4-layer-shell` ليست في مستودعات Ubuntu 24.04:** تُبنى من المصدر (وسم 1.3.0، sha256 `1ebb01ab14e98afd1727f68f64981c37bd23305b1f131f5667c02b94cf593192`) بـ meson: `-Dvapi=false -Dintrospection=true -Dtests=false -Dsmoke-tests=false` وتثبّت في `/usr/local`. يجب توثيق ذلك في تعليمات البناء/الحزم (Fedora وArch يوفرانها كحزمة).
5. **GNOME Wayland:** لا layer-shell في Mutter. الخيارات (غير مُتحقَّقة) في `docs/platform-support.md` §5:
   - امتداد GNOME Shell (جهد ومخاطر عالية)،
   - نافذة XWayland بإرشادات `input=False` (جهد منخفض، غير مُتحقَّق)،
   - إعلان GNOME `partial` في الإصدار الأول.
   **يحتاج قرار المستخدم قبل التخطيط للمرحلة 1.**

## البدائل المرفوضة

- **Qt (QML):** يخالف حزمة GTK4/libadwaita المذكورة في §5، وتكامل AT-SPI عبر Qt أقل مباشرة من GTK في هذا السياق، ولا ميزة إضافية مطلوبة.
- **Electron/Web:** ثقيل ويخالف قواعد الحجم والأداء والاعتمادات.
- **بناء المنصة مباشرة على layer-shell في مكتبة أخرى (smithay-client-toolkit + Cairo):** يزيد عمل إمكانية الوصول RTL وwidgets دون حاجة.

## التبعات

- مسار X11 يتطلب اختبارًا إضافيًا على Xfce/Cinnamon الحقيقيين.
- اختبار AT-SPI جرى على Xvfb+GTK4 فقط؛ يلزم اختبار Wayland.
- عند اعتماد GNOME `partial` يجب أن تظهر الحالة بوضوح في `kibo-probe` والواجهة (WM-03).
