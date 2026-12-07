use serde::Serialize;
use sysinfo::Networks;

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

pub fn collect_network_info() -> Vec<NetworkInfo> {
    let networks = Networks::new_with_refreshed_list()
        .unwrap_or_else(|e| panic!("Falha ao listar redes: {e}"));

    networks
        .iter()
        .map(|(name, data)| NetworkInfo {
            interface_name: name.to_string_lossy().to_string(),
            received_bytes: data.total_received(),
            transmitted_bytes: data.total_transmitted(),
            mac_address: data.mac_address().to_string(),
        })
        .collect()
}

#[cfg(target_os = "windows")]
pub fn collect_network_adapters_info(
    wmi_con: Option<&wmi::WMIConnection>,
) -> Vec<NetworkAdapterInfo> {
    use super::wmi_win::WmiNetworkAdapter;

    let Some(con) = wmi_con else {
        return Vec::new();
    };

    let query = "SELECT Name, Manufacturer, MACAddress, Speed, NetConnectionID, AdapterType FROM Win32_NetworkAdapter WHERE PhysicalAdapter = TRUE";
    let adapters: Vec<WmiNetworkAdapter> = match con.raw_query(query) {
        Ok(list) => list,
        Err(e) => {
            log::error!("Erro ao consultar Win32_NetworkAdapter: {e}");
            return Vec::new();
        }
    };

    adapters
        .into_iter()
        .map(|v| {
            let speed = v.speed.unwrap_or(0);
            let speed_mbps = (speed as f64 / 1_000_000.0 * 100.0).round() / 100.0;
            NetworkAdapterInfo {
                name: v.name.unwrap_or_else(|| "Unknown".to_string()),
                manufacturer: v.manufacturer.unwrap_or_else(|| "Unknown".to_string()),
                mac_address: v.mac_address.unwrap_or_else(|| "N/A".to_string()),
                speed_mbps,
                connection_id: v.net_connection_id.unwrap_or_else(|| "N/A".to_string()),
                adapter_type: v.adapter_type.unwrap_or_else(|| "Unknown".to_string()),
            }
        })
        .collect()
}

#[cfg(not(target_os = "windows"))]
pub fn collect_network_adapters_info() -> Vec<NetworkAdapterInfo> {
    Vec::new()
}
