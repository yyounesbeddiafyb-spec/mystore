# ============================================================================
# تهيئة قاعدة بيانات Neon المجانية (مرة واحدة فقط من حاسوب Windows للتجربة)
# بعدها يمكنك إطفاء الحاسوب تماماً والتجربة من الهاتف عبر Render أو Koyeb!
# ============================================================================

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path "$PSScriptRoot\..\.."
$BackendDir = Join-Path $RepoRoot "backend"
$KeysDir = Join-Path $BackendDir "keys-neon"

$DbUrl = Read-Host "الصق رابط DATABASE_URL من موقع Neon (يبدأ بـ postgresql://)"
if ([string]::IsNullOrWhiteSpace($DbUrl)) {
    Write-Host "لم تُدخل رابط DATABASE_URL." -ForegroundColor Red
    exit 1
}

$AdminUser = Read-Host "اسم مستخدم المدير للتجربة (مثال: admin)"
if ([string]::IsNullOrWhiteSpace($AdminUser)) { $AdminUser = "admin" }
$AdminName = Read-Host "الاسم الكامل للمدير (مثال: مدير الفاخر)"
if ([string]::IsNullOrWhiteSpace($AdminName)) { $AdminName = "مدير الفاخر" }

$env:DATABASE_URL = $DbUrl.Trim()

Push-Location $BackendDir
try {
    Write-Host "`n1/3 توليد مفاتيح JWT خاصة بسيرفر التجربة..." -ForegroundColor Cyan
    cargo run --release -- write-jwt-keys --dir "$KeysDir"

    Write-Host "`n2/3 تطبيق جداول قاعدة البيانات (Migrations 0001..0009) على Neon..." -ForegroundColor Cyan
    cargo run --release -- migrate

    Write-Host "`n3/3 إنشاء أول حساب مدير للتجربة..." -ForegroundColor Cyan
    cargo run --release -- bootstrap-admin --username "$AdminUser" --full-name "$AdminName"

    Write-Host "`n============================================================" -ForegroundColor Green
    Write-Host "  تم تجهيز Neon بنجاح!" -ForegroundColor Green
    Write-Host "  انسخ القيم التالية وضعها في Environment Variables على Render أو Koyeb:" -ForegroundColor Yellow
    Write-Host "  - DATABASE_URL = الرابط الذي أدخلته" -ForegroundColor White
    Write-Host "  - JWT_PRIVATE_KEY_PEM = محتوى الملف: $KeysDir\jwt_private.pem" -ForegroundColor White
    Write-Host "  - JWT_PUBLIC_KEY_PEM  = محتوى الملف: $KeysDir\jwt_public.pem" -ForegroundColor White
    Write-Host "============================================================" -ForegroundColor Green
} finally {
    Pop-Location
}
