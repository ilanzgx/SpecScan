use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct NetworkInfo {
    pub interface_name: String,
    pub received_bytes: u64,
    pub transmitted_bytes: u64,
    pub mac_address: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkAdapterInfo {
    pub name: String,
    pub manufacturer: String,
    pub mac_address: String,
    pub speed_mbps: f64,
    pub connection_id: String,
    pub adapter_type: String,
}
