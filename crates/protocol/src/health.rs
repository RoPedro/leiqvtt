use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// `GET /api/v1/health`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HealthResponse {
    pub status: HealthStatus,
    /// Server build version (Cargo package version).
    pub server_version: String,
    /// Major protocol version the server speaks.
    pub protocol_version: u32,
    /// Version of the SQLite library the server runs.
    pub sqlite_version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum HealthStatus {
    Ok,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_json_shape() -> Result<(), serde_json::Error> {
        let health = HealthResponse {
            status: HealthStatus::Ok,
            server_version: "0.1.0".into(),
            protocol_version: 1,
            sqlite_version: "3.50.0".into(),
        };
        let json = serde_json::to_value(&health)?;
        assert_eq!(
            json,
            serde_json::json!({
                "status": "ok",
                "server_version": "0.1.0",
                "protocol_version": 1,
                "sqlite_version": "3.50.0"
            })
        );
        let back: HealthResponse = serde_json::from_value(json)?;
        assert_eq!(back, health);
        Ok(())
    }
}
