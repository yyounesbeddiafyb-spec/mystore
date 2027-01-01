#!/usr/bin/env bash
# ==============================================================================
# MyStore Automated Encrypted PostgreSQL Backup (Zero-Private-Key on VPS)
# Pipeline: pg_dump -Fc -> zstd -19 -> age -r <PUBKEY> -> atomic .tmp -> mv -> S3/R2/B2 WORM
# ==============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEPLOY_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

if [[ -f "${DEPLOY_DIR}/.env" ]]; then
    # shellcheck disable=SC1091
    source "${DEPLOY_DIR}/.env"
fi

: "${BACKUP_AGE_PUBLIC_KEY:?BACKUP_AGE_PUBLIC_KEY (age1...) must be set in deploy/.env}"
LOCAL_RETENTION_DAYS="${LOCAL_RETENTION_DAYS:-14}"
BACKUP_DIR="${BACKUP_DIR:-/var/backups/mystore}"
PG_CONTAINER="${PG_CONTAINER:-mystore-postgres}"
TIMESTAMP="$(date -u +%Y%m%dT%H%M%SZ)"

mkdir -p "${BACKUP_DIR}"
chmod 700 "${BACKUP_DIR}"

FINAL_FILE="${BACKUP_DIR}/mystore_${TIMESTAMP}.dump.zst.age"
TMP_FILE="${FINAL_FILE}.tmp"

cleanup() {
    rm -f "${TMP_FILE}"
}
trap cleanup EXIT

echo "[backup] Starting encrypted PostgreSQL dump -> ${FINAL_FILE}"

# Atomic pipeline: fails cleanly if ANY stage (pg_dump, zstd, age) fails!
docker exec -i "${PG_CONTAINER}" pg_dump -U mystore -d mystore -Fc --no-owner --no-privileges \
    | zstd -19 -T0 --stdout \
    | age -r "${BACKUP_AGE_PUBLIC_KEY}" -o "${TMP_FILE}"

# Verify non-empty archive before atomic rename
if [[ ! -s "${TMP_FILE}" ]]; then
    echo "[backup] ERROR: Encrypted backup file is empty!" >&2
    exit 1
fi

mv -f "${TMP_FILE}" "${FINAL_FILE}"
chmod 600 "${FINAL_FILE}"
sha256sum "${FINAL_FILE}" > "${FINAL_FILE}.sha256"

echo "[backup] Local encrypted archive committed: $(du -h "${FINAL_FILE}" | cut -f1)"

# Off-site upload to WORM S3-compatible bucket (Cloudflare R2 / Backblaze B2 / S3)
if [[ -n "${RCLONE_REMOTE:-}" ]]; then
    echo "[backup] Uploading to off-site WORM remote: ${RCLONE_REMOTE}"
    rclone copy "${FINAL_FILE}" "${RCLONE_REMOTE}" --retries 3 --low-level-retries 5
    rclone copy "${FINAL_FILE}.sha256" "${RCLONE_REMOTE}" --retries 3
    echo "[backup] Off-site upload complete."
fi

# Prune local backups older than retention window
find "${BACKUP_DIR}" -maxdepth 1 -type f \( -name "mystore_*.dump.zst.age" -o -name "mystore_*.sha256" \) \
    -mtime "+${LOCAL_RETENTION_DAYS}" -delete

# Dead-Man's Switch heartbeat on full success
if [[ -n "${HEALTHCHECKS_PING_URL:-}" ]]; then
    curl -fsS -m 10 --retry 3 "${HEALTHCHECKS_PING_URL}" >/dev/null || true
fi

echo "[backup] SUCCESS at $(date -u +%Y-%m-%dT%H:%M:%SZ)"
