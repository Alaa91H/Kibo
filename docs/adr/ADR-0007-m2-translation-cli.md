# ADR-0007: محرك الترجمة ومزوّدات الخادم وأمر `kibo translate`

- الحالة: **مقبول**
- التاريخ: 2026-12-26
- السياق: `kibo translate` كان يعلن عدم الدعم فقط (M1). المتطلبات TL-01..TL-20 في
  `PROMPT.md` تغطي لوحة واجهة كاملة ومصادر محلية وشبكية. الأقسام 8–15 ما زالت ناقصة.
  هذه الدفعة تبني طبقة الترجمة القابلة للاختبار والأمر `kibo translate` بمصادر
  خادم بلا مفتاح API؛ لوحة الواجهة داخل النافذة والمحرك المحلي مؤجَّلان بوضوح.

## 1. النطاق المنفَّذ

- `kibo-core::translate`: جدول لغات (16 لغة بأسماء عربية/إنجليزية)، كشف محلي
  للنص العربي مقابل اللاتيني (TL-09؛ لا يخمّن لغات أخرى: نص بلا حروف عربية/لاتينية
  يعيد `None` فيُطلب `--from`)، تنظيف المدخل (CRLF→`\n`، tab→مسافة، حذف محارف
  التحكم)، تنظيف الرد غير الموثوق (TL-19: كل فراغ/سطر جديد → مسافة واحدة، حذف
  محارف التحكم غير البيضاء، دمج الفراغات، حد 5000 حرف)، تقسيم النص إلى مقاطع
  بحد بايت دون قطع محرف (تفضيل حدود الكلمات)، `TranslationProvider` trait واحد
  (TL-12)، و`TranslateError` بأسباب ظاهرة.
- `kibo-platform::translate`: `run()` واحد يتحقق من المدخل واللغتين والموافقة ثم
  يستدعي المزوّد وينظّف الرد؛ `validate_endpoint` (TL-18: HTTPS دائمًا، HTTP فقط
  لـ localhost/127.0.0.1/[::1]، بلا بيانات اعتماد في الرابط)؛ `url_encode`؛
  `provider_from_config`.
- المزوّدات (كلها بلا API key):
  - `libretranslate`: خادم المستخدم عبر `POST {base}/translate` بجسم JSON
    `{q, source, target, format:"text"}`؛ يقرأ `translatedText` أو `error`.
  - `mymemory`: `GET https://api.mymemory.translated.net/get?q=...&langpair=src|dst`؛
    يقسّم النص إلى مقاطع ≤ 450 بايت (حد الخدمة 500) ويجمع النتائج بمسافة؛ يفحص
    `responseStatus` (رقم أو نص) ويبلغ عن أخطاء الخادم؛ نص تحذير الحصة
    (`MYMEMORY WARNING...`) يُعامل كرفض صريح ولو جاء HTTP 200.
- النقل: `ureq 2.12` مع TLS (rustls + webpki-roots) ومهلة 8 ثوانٍ (TL-15) وحد
  رد 256 KiB، و**بدون تتبّع التحويلات** (`redirects(0)`) كي لا ينقل تحويل الطلب
  إلى مضيف آخر أو يخفض HTTPS إلى HTTP متجاوزًا TL-18؛ `HttpTransport` seam يسمح
  باختبار المزوّدين بلا شبكة.
- `kibo translate [TEXT...] [--from CODE] [--to CODE] [--provider ID] [--url URL]
  [--allow-network] [--json]`: النص من الوسائط أو stdin (يُتحقق من المزوّد والرابط
  قبل قراءة stdin حتى لا ينتظر الأمر عند نقص الإعداد)؛ الإعدادات من
  `translation` في `config.json` (`provider`, `libretranslate_url`, `source`,
  `target`, `network_consent`). الموافقة (TL-17): مزوّد شبكي يرفض بدون
  `--allow-network` أو `translation.network_consent=true`، ويذكر اسم المزوّد
  وطريقة الموافقة؛ لا يُرسل أي طلب قبل الموافقة. الأخطاء تذهب إلى stderr ورمز
  الخروج 2؛ الخرج العادي هو النص المترجم فقط، و`--json` يضيف النص والمصدر
  والهدف والمزوّد.
- لا سجل ترجمات ولا كاش ولا إرسال تلقائي إلى الشبكة (TL-20 جزئيًا: لا سجل).
- `doctor`: سطر `translation` صار `partial`: «online services only: LibreTranslate
  (custom server) or MyMemory; in-window panel + CLI; network providers need
  consent; no local engine by design»؛ لا يعلن دعمًا كاملًا (حُدِّث النص بعد
  ADR-0008).

## 2. الاختبارات

- وحدات `kibo-core`: 31 (منها 11 للترجمة: الكشف، اللغات، التنظيف، التقسيم،
  رسائل الأخطاء، تحقق الإعدادات).
- وحدات `kibo-platform`: 32 (منها 15: `validate_endpoint`، `url_encode`،
  `run` مع مزوّد وهمي، بناء مزوّدات من الإعداد، LibreTranslate بـ transport وهمي،
  MyMemory بتقسيم وحدود وأخطاء وحصة).
- وحدات `kibo-app`: 4.
- `scripts/test-translate.sh` → PASS=26 FAIL=0 (`docs/verification/translate/translate.log`)
  مقابل خادم LibreTranslate وهمي محلي (`scripts/mock-libretranslate.py`): رفض عدم
  وجود مزوّد (وفشله الفوري دون انتظار stdin)، الموافقة قبل أي طلب (LibreTranslate
  وMyMemory)، ترجمة فعلية مع كشف العربية تلقائيًا، تحقق من جسم الطلب (`q`,
  `source`, `target`, `format`)، اتجاه صريح، رفض نفس اللغة/اللغة المجهولة/النص بلا
  حروف/الفراغ دون طلب، رفض HTTP البعيد وبيانات الاعتماد في الرابط، رفض تتبّع
  التحويل 302 (لا يصل أي طلب إلى هدف التحويل)، خطأ الخادم ورسالته، القراءة من stdin،
  `--json`، التدفق الكامل من `config.json` (بما فيه الموافقة الدائمة)، وسطر
  `doctor` الصادق.
- لم يُختبر اتصال شبكي حقيقي (لا MyMemory الحقيقي ولا خادم LibreTranslate منشور)؛
  القرار والتحقق على المحاكاة (`mock`) ووحدات النقل الوهمية.

## 3. غير منفَّذ بعد

- لوحة الترجمة داخل النافذة (TL-01..TL-08): أُضيفت لاحقًا في ADR-0008 (فتح/إغلاق،
  كتابة في اللوحة، Enter يترجم ويُدرج؛ المعاينة/التراجع/اللغة/الصوت ما زالت مؤجلة).
- المحرك المحلي Bergamot وتنزيل النماذج (TL-11/TL-16): **أُلغي بقرار المستخدم** —
  الترجمة تعتمد على الخدمات المجانية عبر الإنترنت فقط (انظر ADR-0008).
- مزوّدات إضافية (Apertium، LibreTranslate عام، المصادر التجريبية المعطّلة)،
  التخزين المؤقت، backoff عند 429، سباق الطلبات/الإلغاء، حقول حساسة/وضع خاص.
- الأفضلية بين المصادر والرجوع التلقائي بينها (TL-13/TL-14) — حاليًا مزوّد واحد
  صريح لكل استدعاء.

## 4. اعتماديات

- أُضيف `ureq 2.12` (رخصة MIT OR Apache-2.0) إلى `kibo-platform` للـ HTTP/TLS؛
  بدونه لا يمكن دعم MyMemory (HTTPS) ولا خوادم LibreTranslate البعيدة دون انتهاك
  TL-18. `kibo-platform` صار يعتمد على `kibo-core` لصفة `TranslationProvider`
  والأنواع المشتركة.
