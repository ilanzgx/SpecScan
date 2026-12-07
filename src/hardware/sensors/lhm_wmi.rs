use serde::Deserialize;
use wmi::WMIConnection;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LhmSensorRow {
    name: Option<String>,
    sensor_type: Option<String>,
    value: Option<f32>,
    identifier: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct LhmSample {
    pub cpu_temp_c: Option<f64>,
    pub cpu_power_w: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub fans_rpm: Vec<(String, f64)>,
}

pub struct LhmWmiSession {
    con: WMIConnection,
}

impl LhmWmiSession {
    pub fn open() -> Option<Self> {
        let con = WMIConnection::with_namespace_path("ROOT\\LibreHardwareMonitor").ok()?;
        log::info!("Connected to ROOT\\LibreHardwareMonitor WMI namespace");
        Some(Self { con })
    }

    pub fn sample(&self) -> Option<LhmSample> {
        let rows: Vec<LhmSensorRow> = self
            .con
            .raw_query("SELECT Name, SensorType, Value, Identifier FROM Sensor")
            .ok()?;

        let mut out = LhmSample::default();
        for row in rows {
            let Some(val) = row.value.map(f64::from).filter(|v| v.is_finite()) else {
                continue;
            };
            let stype = row.sensor_type.as_deref().unwrap_or("");
            let name = row.name.as_deref().unwrap_or("");
            let id = row.identifier.as_deref().unwrap_or("").to_lowercase();

            match stype {
                "Temperature" => {
                    if id.contains("cpu") {
                        let name_l = name.to_lowercase();
                        if out.cpu_temp_c.is_none()
                            || name_l.contains("tctl")
                            || name_l.contains("package")
                            || name_l.contains("tdie")
                        {
                            out.cpu_temp_c = Some(val);
                        }
                    } else if id.contains("gpu") && out.gpu_temp_c.is_none() {
                        out.gpu_temp_c = Some(val);
                    }
                }
                "Power" => {
                    if id.contains("cpu") && name.to_lowercase().contains("package") {
                        out.cpu_power_w = Some(val);
                    }
                }
                "Fan" => {
                    let label = if name.is_empty() {
                        "Fan".to_string()
                    } else {
                        name.to_string()
                    };
                    out.fans_rpm.push((label, val.max(0.0)));
                }
                _ => {}
            }
        }
        Some(out)
    }
}
