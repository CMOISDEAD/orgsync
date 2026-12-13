use chrono::Utc;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::Store;
use crate::model::{Device, DeviceInfo};

impl Store {
    pub async fn add_device(&self, name: &str) -> anyhow::Result<(Device, String)> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|error| anyhow::anyhow!("{error}"))?;
        let token = format!("osk_{}", hex::encode(bytes));
        let device = Device {
            id: Uuid::now_v7().to_string(),
            name: name.to_string(),
        };
        sqlx::query("INSERT INTO devices (id, name, token_hash, created_at) VALUES (?, ?, ?, ?)")
            .bind(&device.id)
            .bind(&device.name)
            .bind(hash_token(&token))
            .bind(Utc::now().to_rfc3339())
            .execute(&self.pool)
            .await?;
        Ok((device, token))
    }

    pub async fn list_devices(&self) -> anyhow::Result<Vec<DeviceInfo>> {
        Ok(sqlx::query_as(
            "SELECT id, name, created_at, last_seen, revoked_at FROM devices ORDER BY created_at",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn revoke_device(&self, id: &str) -> anyhow::Result<bool> {
        let result =
            sqlx::query("UPDATE devices SET revoked_at = ? WHERE id = ? AND revoked_at IS NULL")
                .bind(Utc::now().to_rfc3339())
                .bind(id)
                .execute(&self.pool)
                .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn authenticate(&self, token: &str) -> anyhow::Result<Option<Device>> {
        let row: Option<(String, String)> = sqlx::query_as(
            "UPDATE devices SET last_seen = ? WHERE token_hash = ? AND revoked_at IS NULL
             RETURNING id, name",
        )
        .bind(Utc::now().to_rfc3339())
        .bind(hash_token(token))
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(id, name)| Device { id, name }))
    }
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}
