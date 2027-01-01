# `mystore` — نظام إدارة محل بيع القماش وخياطة العبايات

نظام مالي ومخزني وتشغيلي متكامل لمحل بيع الأقمشة وخياطة العبايات في الجزائر، مبني على مبدأ **«الغلطة المحاسبية ممنوعة حرفياً»**.

## المكدس التقني (Tech Stack)
- **الخادم الخلفي (`backend/`)**: Rust (`Axum 0.8` + `SQLx 0.8` + `PostgreSQL 16+` + `Argon2id` + `Ed25519 JWT`).
- **تطبيق الأندرويد (`android/`)**: Kotlin + Jetpack Compose (`Clean Architecture + MVI + Hilt + Room + Tink AEAD`).
- **النشر والأمان (`deploy/`)**: Docker Compose (`distroless:nonroot`) + الشبكة الداخلية المعزولة `db_net` + Caddy (TLS 1.3) + نسخ احتياطي مشفّر بـ `age` إلى تخزين WORM خارجي.

## الضمانات المحاسبية الأساسية
- **صفر أرقام عشرية (`Zero-Float`)**: الدينار الجزائري (`DZD`) كأعداد صحيحة `BIGINT`/`i64`/`Long`، الأطوال بالسنتيمتر `cm`، والنسب بوحدة `Basis Points (bps)`.
- **سجل قيد مزدوج غير قابل للتعديل (`Immutable Append-Only Double-Entry Ledger`)**: تمنع Triggers قاعدة البيانات أي `UPDATE` أو `DELETE`، وتتحقق من توازن كل قيد (`SUM(debit) == SUM(credit)`) ومنع الصندوق والمخزون السالب.
- **Zero-Drift MWAC**: مزامنة تامة بين الكمية المتوفرة (`available_cm`) والقيمة الدفترية (`inventory_value_dzd`) بلا انحراف `±1 دج`.
- **فصل تام بين السيولة (`1010 Cashbox`) والفائدة الصافية الحقيقية (`True Net Profit`)**.

راجع [PROGRESS.md](./PROGRESS.md) لمتابعة حالة المراحل الست للتنفيذ.
