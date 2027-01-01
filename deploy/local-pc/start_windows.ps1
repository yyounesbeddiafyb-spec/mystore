# ============================================================================
# تشغيل سيرفر الفاخر (MyStore) على جهاز Windows كـ VPS محلي للتجربة
# ============================================================================
# عدّل السطر التالي فقط بـ كلمة سر postgres واسم قاعدة البيانات التي أنشأتها:
$PgUser = "postgres"
$PgPass = "CHANGE_ME"
$PgDb   = "elfakher"

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path "$PSScriptRoot\..\.."
$BackendDir = Join-Path $RepoRoot "backend"
$KeysDir = Join-Path $BackendDir "keys"

if ($PgPass -eq "CHANGE_ME") {
    Write-Host "⚠️  افتح الملف deploy\local-pc\start_windows.ps1 وضع كلمة سر postgres في `$PgPass ثم أعد التشغيل!" -ForegroundColor Yellow
    exit 1
}

$env:DATABASE_URL = "postgres://${PgUser}:${PgPass}@127.0.0.1:5432/${PgDb}"
$env:BIND_ADDR = "0.0.0.0:8080"
$env:JWT_PRIVATE_KEY_PEM_FILE = Join-Path $KeysDir "jwt_private.pem"
$env:JWT_PUBLIC_KEY_PEM_FILE  = Join-Path $KeysDir "jwt_public.pem"

Push-Location $BackendDir
try {
    Write-Host "1/3 توليد مفاتيح JWT (إن لم تكن موجودة)..." -ForegroundColor Cyan
    cargo run --release -- write-jwt-keys --dir "$KeysDir"

    Write-Host "2/3 تطبيق جداول قاعدة البيانات (Migrations)..." -ForegroundColor Cyan
    cargo run --release -- migrate

    $lanIp = (Get-NetIPAddress -AddressFamily IPv4 | Where-Object {
        $_.IPAddress -notlike "127.*" -and $_.IPAddress -notlike "169.254.*" -and $_.PrefixOrigin -ne "WellKnown"
    } | Select-Object -First 1 -ExpandProperty IPAddress)

    Write-Host ""
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host "  سيرفر الفاخر جاهز ويعمل الآن!" -ForegroundColor Green
    if ($lanIp) {
        Write-Host "  ضع هذا الرابط في تطبيق الفاخر على الهاتف:" -ForegroundColor Yellow
        Write-Host "      http://${lanIp}:8080" -ForegroundColor White
    } else {
        Write-Host "  اكتب ipconfig لمعرفة IP الحاسوب وضع: http://<IP>:8080" -ForegroundColor Yellow
    }
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host ""

    Write-Host "3/3 تشغيل السيرفر..." -ForegroundColor Cyan
    cargo run --release -- serve
} finally {
    Pop-Location
}
