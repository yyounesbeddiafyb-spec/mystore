#!/usr/bin/env bash
# ==============================================================================
# MyStore Verified Restore Drill
# Decrypts an age-encrypted archive, restores it into a disposable PostgreSQL 16
# container, and runs `mystore-server verify-ledger` to prove ALL 7 checks == 0!
# Usage: ./verify_restore.sh <path/to/backup.dump.zst.age> <path/to/age_private.key>
# ==============================================================================
set -euo pipefail

if [[ $# -lt 2 ]]; then
    echo "Usage: $0 <backup.dump.zst.age> <age_identity_key_file>" >&2
    exit 1
fi

BACKUP_FILE="$1"
AGE_IDENTITY="$2"
VERIFY_CONTAINER="mystore-restore-drill-$$"
VERIFY_NET="mystore-drill-net-$$"

if [[ ! -f "${BACKUP_FILE}" ]]; then
    echo "[drill] ERROR: Backup file not found: ${BACKUP_FILE}" >&2
    exit 1
fi

if [[ -f "${BACKUP_FILE}.sha256" ]]; then
    echo "[drill] Verifying SHA-256 checksum..."
    sha256sum -c "${BACKUP_FILE}.sha256"
fi

cleanup() {
    docker rm -f "${VERIFY_CONTAINER}" >/dev/null 2>&1 || true
    docker network rm "${VERIFY_NET}" >/dev/null 2>&1 || true
}
trap cleanup EXIT

echo "[drill] Starting disposable PostgreSQL 16 container (${VERIFY_CONTAINER})..."
docker network create "${VERIFY_NET}" >/dev/null
docker run -d --name "${VERIFY_CONTAINER}" --network "${VERIFY_NET}" \
    -e POSTGRES_USER=mystore \
    -e POSTGRES_PASSWORD=drill_temp_pass \
    -e POSTGRES_DB=mystore \
    postgres:16-alpine >/dev/null

for _ in $(seq 1 30); do
    if docker exec "${VERIFY_CONTAINER}" pg_isready -U mystore -d mystore >/dev/null 2>&1; then
        break
    fi
    sleep 1
done

echo "[drill] Decrypting, decompressing, and restoring dump..."
age -d -i "${AGE_IDENTITY}" "${BACKUP_FILE}" \
    | zstd -dc \
    | docker exec -i "${VERIFY_CONTAINER}" pg_restore -U mystore -d mystore --exit-on-error --no-owner --no-privileges

echo "[drill] Running all 7 cross-ledger accounting integrity checks (verify-ledger)..."
docker run --rm --network "${VERIFY_NET}" \
    -e DATABASE_URL="postgres://mystore:drill_temp_pass@${VERIFY_CONTAINER}:5432/mystore" \
    mystore-server:latest verify-ledger

echo "[drill] SUCCESS: Restored backup passed ALL 7 accounting integrity checks (0 DZD discrepancy)!"
