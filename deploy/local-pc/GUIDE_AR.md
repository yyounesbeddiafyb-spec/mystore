# دليل تشغيل وتجربة تطبيق «الفاخر» على الحاسوب الشخصي (كمحاكي VPS) من الصفر

هذا الدليل مصمم للمبتدئين خطوة بخطوة لتشغيل السيرفر على حاسوبك الشخصي (الذي ثبّتَّ عليه `PostgreSQL` مسبقاً) وربطه بتطبيق **الفاخر** على هاتفك الأندرويد عبر نفس شبكة الواي فاي.

---

## الخطوة 1: الأدوات اللازمة على الحاسوب (مرة واحدة فقط)
أنت ثبّتَّ بالفعل **PostgreSQL**، وتحتاج فقط إلى:
1. **Git** (لتحميل المشروع): نزّله من https://git-scm.com/downloads وثبّته بالضغط على Next حتى النهاية.
2. **Rust** (لتشغيل السيرفر الخفيف):
   - على **Windows**: نزّل `rustup-init.exe` من https://rustup.rs وشغّله واضغط `1` ثم `Enter`. (إن طلب تثبيت Visual Studio C++ Build Tools، وافق واتركه يُكمل).
   - على **Linux**: افتح الطرفية وشغّل:
     ```bash
     curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
     ```
   - بعد انتهاء التثبيت، **أغلق نافذة PowerShell/الطرفية وافتح واحدة جديدة**.

---

## الخطوة 2: إنشاء قاعدة البيانات في PostgreSQL
1. افتح **pgAdmin 4** (أو **SQL Shell `psql`** الذي جاء مع PostgreSQL).
2. إذا استعملت **pgAdmin 4**:
   - افتح `Servers` ← `PostgreSQL` (أدخل كلمة سر `postgres` التي اخترتها وقت التثبيت).
   - اضغط بالزر الأيمن على **Databases** ← **Create** ← **Database...**
   - في خانة الاسم اكتب: `elfakher` ثم اضغط **Save**.
3. أو من **SQL Shell (`psql`)**:
   ```sql
   CREATE DATABASE elfakher;
   ```

---

## الخطوة 3: تحميل المشروع إلى حاسوبك
افتح **PowerShell** (على Windows) أو **Terminal** (على Linux)، واكتب:
```bash
git clone https://github.com/yyounesbeddiafyb-spec/mystore.git
cd mystore
```

---

## الخطوة 4: تشغيل السيرفر على حاسوبك (كأنه VPS)

### على Windows:
1. افتح الملف `deploy\local-pc\start_windows.ps1` بالمفكرة (Notepad).
2. في السطر رقم 6، غيّر كلمة `CHANGE_ME` إلى كلمة سر `postgres` الخاصة بك ثم احفظ الملف:
   ```powershell
   $PgPass = "كلمة_سر_بوستغراس_تاعك"
   ```
3. افتح PowerShell داخل مجلد `mystore` وشغّل:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\deploy\local-pc\start_windows.ps1
   ```
   > **ملاحظة:** أول مرة سيستغرق البناء بضع دقائق (يبني السيرفر بأقصى سرعة)، ثم في المرات القادمة يشتغل في ثانيتين فقط!
4. بمجرد أن يشتغل، سيطبع لك باللون الأخضر **رابط السيرفر الخاص بحاسوبك**، مثلاً:
   `http://192.168.1.15:8080`

### فتح المنفذ `8080` في جدار الحماية (Windows Firewall) مرة واحدة فقط:
لكي يتمكن الهاتف من الوصول للحاسوب عبر الواي فاي، افتح PowerShell **كمسؤول (Run as Administrator)** وشغّل هذا السطر مرة واحدة:
```powershell
New-NetFirewallRule -DisplayName "Elfakher Server 8080" -Direction Inbound -Protocol TCP -LocalPort 8080 -Action Allow
```

### على Linux:
```bash
PG_PASS="كلمة_سر_بوستغراس_تاعك" ./deploy/local-pc/start_linux.sh
```
وإذا كان الجدار الناري `ufw` مفعّلاً: `sudo ufw allow 8080/tcp`.

---

## الخطوة 5: إنشاء حساب أول مدير (مرة واحدة فقط)
افتح نافذة PowerShell/Terminal **ثانية** داخل مجلد `mystore\backend` وشغّل:

على **Windows PowerShell**:
```powershell
$env:DATABASE_URL="postgres://postgres:كلمة_سر_بوستغراس_تاعك@127.0.0.1:5432/elfakher"
cargo run --release -- bootstrap-admin --username admin --full-name "المدير"
```
على **Linux**:
```bash
DATABASE_URL="postgres://postgres:كلمة_سر_بوستغراس_تاعك@127.0.0.1:5432/elfakher" \
  cargo run --release -- bootstrap-admin --username admin --full-name "المدير"
```
سيطلب منك كتابة كلمة مرور للمدير (8 أحرف على الأقل، لن تظهر أثناء الكتابة للأمان) ثم تأكيدها.

---

## الخطوة 6: تثبيت تطبيق «الفاخر» على هاتفك الأندرويد والدخول
1. تأكد أن **الهاتف والحاسوب متصلان بنفس شبكة الواي فاي**.
2. نزّل ملف التطبيق `Elfakher-debug.apk` من صفحة Releases في مستودعك على GitHub (أو انقله من الحاسوب للهاتف) وثبّته (اسمح بـ «التثبيت من مصادر غير معروفة» عند الطلب).
3. ستجد التطبيق على هاتفك باسم **الفاخر** وبشعار **ELFAKHER Fabrics**.
4. افتح التطبيق وأدخل:
   - **رابط السيرفر:** الرابط الذي ظهر لك في الخطوة 4 (مثلاً: `http://192.168.1.15:8080`)
   - **اسم المستخدم:** `admin`
   - **كلمة المرور:** كلمة المرور التي اخترتها في الخطوة 5.
5. اضغط **تسجيل الدخول** — واستمتع بالتجربة الكاملة (لوحة المدير الزجاجية + قسم الورشة وكاس لاتولي + واجهة العمليات للعمال)!
