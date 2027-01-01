#!/usr/bin/env bash
# ============================================================================
# تشغيل سيرفر الفاخر (MyStore) على جهاز Linux كـ VPS محلي للتجربة
# ============================================================================
set -euo pipefail

# عدّل كلمة سر postgres واسم قاعدة البيانات هنا:
PG_USER="${PG_USER:-postgres}"
PG_PASS="${PG_PASS:-CHANGE_ME}"
PG_DB="${PG_DB:-elfakher}"

if [[ "$PG_PASS" == "CHANGE_ME" ]]; then
  echo "⚠️  افتح deploy/local-pc/start_linux.sh وعدّل PG_PASS بكلمة سر PostgreSQL (أو مررها: PG_PASS=xxx ./start_linux.sh)"
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BACKEND_DIR="$(cd "$SCRIPT_DIR/../../backend" && pwd)"
KEYS_DIR="$BACKEND_DIR/keys"

export DATABASE_URL="postgres://${PG_USER}:${PG_PASS}@127.0.0.1:5432/${PG_DB}"
export BIND_ADDR="0.0.0.0:8080"
export JWT_PRIVATE_KEY_PEM_FILE="${KEYS_DIR}/jwt_private.pem"
export JWT_PUBLIC_KEY_PEM_FILE="${KEYS_DIR}/jwt_public.pem"

cd "$BACKEND_DIR"

echo "1/3 توليد مفاتيح JWT (إن لم تكن موجودة)..."
cargo run --release -- write-jwt-keys --dir "$KEYS_DIR"

echo "2/3 تطبيق جداول قاعدة البيانات (Migrations)..."
cargo run --release -- migrate

LAN_IP="$(hostname -I 2>/dev/null | awk '{print $1}' || true)"
echo ""
echo "============================================================"
echo "  سيرفر الفاخر جاهز ويعمل الآن!"
if [[ -n "$LAN_IP" ]]; then
  echo "  ضع هذا الرابط في تطبيق الفاخر على الهاتف:"
  echo "      http://${LAN_IP}:8080"
fi
echo "============================================================"
echo ""

echo "3/3 تشغيل السيرفر..."
exec cargo run --release -- serve
