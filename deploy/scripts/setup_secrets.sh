#!/usr/bin/env bash
# ==============================================================================
# One-Time VPS Secrets Bootstrap Helper
# Generates strong DB password & Ed25519 JWT keypair with 0600 permissions.
# ==============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SECRETS_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)/secrets"

mkdir -p "${SECRETS_DIR}"
chmod 700 "${SECRETS_DIR}"

if [[ ! -f "${SECRETS_DIR}/db_password.txt" ]]; then
    DB_PASS="$(openssl rand -hex 24)"
    printf '%s' "${DB_PASS}" > "${SECRETS_DIR}/db_password.txt"
    printf 'postgres://mystore:%s@postgres:5432/mystore' "${DB_PASS}" > "${SECRETS_DIR}/database_url.txt"
    chmod 600 "${SECRETS_DIR}/db_password.txt" "${SECRETS_DIR}/database_url.txt"
    echo "[secrets] Generated DB password and DATABASE_URL."
else
    echo "[secrets] db_password.txt already exists — skipping."
fi

if [[ ! -f "${SECRETS_DIR}/jwt_private.pem" ]]; then
    openssl genpkey -algorithm ed25519 -out "${SECRETS_DIR}/jwt_private.pem"
    openssl pkey -in "${SECRETS_DIR}/jwt_private.pem" -pubout -out "${SECRETS_DIR}/jwt_public.pem"
    chmod 600 "${SECRETS_DIR}/jwt_private.pem"
    chmod 644 "${SECRETS_DIR}/jwt_public.pem"
    echo "[secrets] Generated Ed25519 JWT keypair."
else
    echo "[secrets] jwt_private.pem already exists — skipping."
fi

echo "[secrets] Ready! Next steps:"
echo "  1. cp deploy/.env.example deploy/.env && nano deploy/.env"
echo "  2. docker compose -f deploy/docker-compose.yml up -d --build"
echo "  3. docker compose -f deploy/docker-compose.yml exec mystore-api /usr/local/bin/mystore-server migrate"
echo "  4. docker compose -f deploy/docker-compose.yml exec -it mystore-api /usr/local/bin/mystore-server bootstrap-admin --username admin --full-name 'المدير'"
