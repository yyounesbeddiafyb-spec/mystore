# خريطة مراحل التنفيذ والتسليم (`mystore`)

يُحفظ هذا الملف ويُحدَّث مع كل Commit و Push بعد إتقان واختبار كل مرحلة، لضمان الاستمرارية الكاملة دون أي فجوة.

| المرحلة | النطاق | الحالة | التحقق والاختبار |
| :---: | :--- | :---: | :--- |
| **المرحلة 1** | مخطط `PostgreSQL 16+` الكامل (26 جدولاً + 6 Triggers + 5 Views) + نواة Rust المالية (`Zero-Float`, `Zero-Drift MWAC`, `JournalBuilder`, `Global Locking`) + اختبارات التوازن والـ 14 خطوة والتزامن | ✅ مكتملة ومرفوعة | 16/16 اختبار ناجح + `clippy -D warnings` + `verify-ledger` |
| **المرحلة 2** | المصادقة (`Argon2id` + `Ed25519 JWT` + `Refresh Rotation` + `Zero-Window` + `bootstrap-admin CLI`) + محرك `Idempotency-Key` + مسارات الأقمشة والعمليات الـ 5 والتسليم والإلغاء والعبايات الجاهزة | ✅ مكتملة ومرفوعة | 19/19 اختبار ناجح + `Anti-Leak Guard` + `clippy -D warnings` |
| **المرحلة 3** | الديون (الكريدي)، المصاريف، سحوبات وضخ المدراء، صرف الخياطين، جرد الصندوق اليومي، العكس الآمن، إدارة المستخدمين والإعدادات، تقارير `Africa/Algiers`، واختبارات الضغط والـ `Anti-Leak CI Guard` | ✅ مكتملة ومرفوعة | 21/21 اختبار ناجح + Stress/Deadlock + `clippy -D warnings` |
| **المرحلة 4** | خطة النشر والأمان على VPS (`Dockerfile` distroless، `docker-compose.yml`، `Caddyfile`، سكربتات النسخ الاحتياطي المشفر `age` واختبار الاسترجاع `verify-ledger`) | ✅ مكتملة ومرفوعة | `docker compose config` + `bash -n` لجميع السكربتات |
| **المرحلة 5** | تطبيق الأندرويد — البنية التحتية (`:core:*` + `Tink AEAD` + `Room` + `Canonical JSON` + `Dzd`/`Centimeters`) + واجهة العامل السريعة الكاملة (`:feature:worker`) | ✅ مكتملة ومرفوعة | `:core-model:test` + بناء `app-debug.apk` بنجاح |
| **المرحلة 6** | تطبيق الأندرويد — لوحة المدير الزجاجية (`:feature:admin` Glassmorphism + `FLAG_SECURE` + `In-Memory Only` + التقارير والإدارة الكاملة) + المراجعة النهائية | ✅ مكتملة ومرفوعة | `:core-model:test` + `AntiLeakDtoAndCacheTest` + `app-debug.apk` (0 تحذيرات) |
