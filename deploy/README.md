# دليل النشر والأمان والنسخ الاحتياطي على الـ VPS (`mystore`)

## 1. تقوية خادم Ubuntu 24.04 LTS قبل التشغيل
```bash
sudo apt-get update && sudo apt-get install -y ufw fail2ban zstd age rclone
sudo ufw default deny incoming
sudo ufw default allow outgoing
sudo ufw allow 22/tcp   # يُنصح بتقييد SSH بمفتاح فقط PasswordAuthentication no
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw allow 443/udp
sudo ufw enable
```

## 2. تهيئة الأسرار وتشغيل الخدمة (أول مرة)
```bash
chmod +x deploy/scripts/*.sh
./deploy/scripts/setup_secrets.sh
cp deploy/.env.example deploy/.env
# عدّل API_DOMAIN و BACKUP_AGE_PUBLIC_KEY و RCLONE_REMOTE داخل deploy/.env

docker compose -f deploy/docker-compose.yml up -d --build
docker compose -f deploy/docker-compose.yml exec mystore-api /usr/local/bin/mystore-server migrate
docker compose -f deploy/docker-compose.yml exec -it mystore-api \
  /usr/local/bin/mystore-server bootstrap-admin --username admin --full-name "المدير الأول"
```

> **ملاحظة أمنية**: يعمل `bootstrap-admin` مرة واحدة فقط طوال عمر النظام (محمي بقفل `pg_advisory_xact_lock` وجدول `system_bootstrap_state`)، ولا يوجد أي Endpoint عام لإنشاء الحسابات على الإنترنت.

## 3. إعداد النسخ الاحتياطي المشفر اليومي (`age` + `WORM`)
1. أنشئ زوج مفاتيح `age` على جهازك الشخصي (وليس على الـ VPS!):
   ```bash
   age-keygen -o mystore_backup_private.key
   ```
2. احفظ `mystore_backup_private.key` في مكان آمن خارج السيرفر (USB مشفّر / مدير كلمات السر)، وضع **المفتاح العام فقط (`age1...`)** في `deploy/.env`.
3. أضف مهمة `cron` يومية عند الساعة 03:00 صباحاً بتوقيت الجزائر:
   ```cron
   0 2 * * * /opt/mystore/deploy/scripts/backup.sh >> /var/log/mystore-backup.log 2>&1
   ```
4. اختبر الاسترجاع شهرياً (ويشمل فحص الـ 7 ثوابت المحاسبية تلقائياً عبر `verify-ledger`):
   ```bash
   ./deploy/scripts/verify_restore.sh /var/backups/mystore/mystore_YYYYMMDDTHHMMSSZ.dump.zst.age /path/to/mystore_backup_private.key
   ```

## 4. إجراءات الطوارئ (`Incident Runbook`)
- **نسيان كلمة سر المدير**:
  ```bash
  docker compose -f deploy/docker-compose.yml exec -it mystore-api \
    /usr/local/bin/mystore-server reset-admin-password --username admin
  ```
  *(يُبطل كل التوكنات السابقة فوراً `Zero-Window` عبر زيادة `token_version` وإلغاء `refresh_tokens`).*
- **التدقيق الفوري لسلامة الدفاتر الـ 7**:
  ```bash
  docker compose -f deploy/docker-compose.yml exec mystore-api /usr/local/bin/mystore-server verify-ledger
  ```
