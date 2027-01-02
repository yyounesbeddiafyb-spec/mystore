# دليل تشغيل سيرفر تجربة مجاني (Neon + Render / Koyeb)

هذا الدليل مخصص **للتجربة المؤقتة من الهاتف فقط** بدون إبقاء حاسوبك شغّالاً.
لا يغيّر أي شيء في التطبيق أو في حسابات المحل، ويبقى الـ VPS الخاص بك جاهزاً للتشغيل الفعلي لاحقاً.

---

## الخطوة 1: إنشاء قاعدة بيانات مجانية دائمة على Neon (دقيقتان)
1. افتح **[neon.tech](https://neon.tech)** وأنشئ حساباً مجانياً (بدون بطاقة بنكية).
2. اضغط **New Project** وسمّه مثلاً `elfakher-test`.
3. اختر المنطقة الأقرب (مثل `Frankfurt`).
4. انسخ رابط الاتصال (**Connection String** — يبدأ بـ `postgresql://...` وينتهي بـ `?sslmode=require`).

---

## الخطوة 2: تجهيز قاعدة البيانات مرة واحدة فقط من حاسوبك (ثم أطفئه!)
افتح PowerShell داخل مجلد المشروع وشغّل:

```powershell
.\deploy\free-test\init_neon_windows.ps1
```

- الصق رابط **Neon** عندما يطلبه.
- أدخل اسم مستخدم المدير وكلمة السر التي تريدها للتجربة.
- سيقوم السكربت تلقائياً بـ:
  1. توليد مفتاحي JWT منفصلين للتجربة داخل `backend\keys-neon\`.
  2. تطبيق جميع الجداول والهجرات (`0001..0009`) على Neon.
  3. إنشاء أول حساب مدير للتجربة.

*(لا تشارك أو ترفع مجلد `backend\keys-neon\` إلى GitHub).*

---

## الخطوة 3: تشغيل السيرفر مجاناً على Render (3 دقائق)
1. افتح **[render.com](https://render.com)** وسجّل الدخول بحساب GitHub.
2. اضغط **New +** ← **Web Service**.
3. اختر **Deploy an existing image from a registry**، وضع رابط الصورة الجاهزة:
   ```text
   ghcr.io/yyounesbeddiafyb-spec/mystore-backend:test
   ```
   *(ملاحظة: إذا ظهر خطأ صلاحيات في سحب الصورة، ادخل إلى صفحة المستودع في GitHub ← `Packages` ← `mystore-backend` ← `Package settings` ← اجعلها **Public**).*
4. اختر:
   - **Name:** `elfakher-api-test`
   - **Region:** `Frankfurt (EU Central)`
   - **Instance Type:** `Free`
5. في قسم **Environment Variables** أضف القيم التالية:
   | الاسم | القيمة |
   | :--- | :--- |
   | `BIND_ADDR` | `0.0.0.0:8080` |
   | `PORT` | `8080` |
   | `MAX_DB_CONNECTIONS` | `5` |
   | `ARGON2_CONCURRENCY_LIMIT` | `2` |
   | `RUST_LOG` | `info` |
   | `DATABASE_URL` | رابط Neon من الخطوة 1 |
   | `JWT_PRIVATE_KEY_PEM` | افتح `backend\keys-neon\jwt_private.pem` بالمفكرة وانسخ كل محتواه |
   | `JWT_PUBLIC_KEY_PEM` | افتح `backend\keys-neon\jwt_public.pem` بالمفكرة وانسخ كل محتواه |
6. اضغط **Deploy Web Service**.

---

## الخطوة 4: تجربة التطبيق من الهاتف
بعد أن تصبح الحالة **Live** في Render:
- افتح الرابط الذي يعطيك إياه Render (مثلاً `https://elfakher-api-test.onrender.com/healthz`) وتأكد أنه يعرض:
  ```json
  {"status":"ok"}
  ```
- ضع الرابط الرئيسي (بدون `/healthz`) في إعداد رابط السيرفر داخل تطبيق **الفاخر** على هاتفك:
  ```text
  https://elfakher-api-test.onrender.com
  ```

> **ملاحظة:** في الخطة المجانية ينام السيرفر بعد 15 دقيقة بدون استخدام، ويستغرق نحو 30–50 ثانية للاستيقاظ في أول طلب فقط.
> بعد انتهاء التجربة يمكنك حذف الخدمة في Render وNeon بضغطة زر والانتقال إلى الـ VPS الفعلي.
