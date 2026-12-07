use serde::Serialize;
use smbioslib::DefinedStruct;

#[derive(Debug, Clone, Serialize)]
pub struct BiosInfo {
    pub vendor: String,
    pub version: String,
    pub release_date: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemorySlot {
    pub slot_label: String,
    pub bank_label: String,
    pub manufacturer: String,
    pub serial_number: String,
    pub part_number: String,
    pub size_mb: u64,
    pub speed_mhz: u32,
    pub memory_type: String,
    pub form_factor: String,
    pub configured_voltage: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MotherboardInfo {
    pub manufacturer: String,
    pub product: String,
    pub version: String,
    pub serial_number: String,
    pub asset_tag: String,
    pub bios: BiosInfo,
    pub memory_slots: Vec<MemorySlot>,
}

pub fn collect_motherboard_info() -> MotherboardInfo {
    let mut manufacturer = "Unknown".to_string();
    let mut product = "Unknown".to_string();
    let mut version = "Unknown".to_string();
    let mut serial_number = "Unknown".to_string();
    let mut asset_tag = "Unknown".to_string();
    let mut bios = BiosInfo {
        vendor: "Unknown".to_string(),
        version: "Unknown".to_string(),
        release_date: "Unknown".to_string(),
    };
    let mut memory_slots: Vec<MemorySlot> = Vec::new();

    if let Ok(data) = smbioslib::table_load_from_device() {
        for structure in data.iter() {
            match structure.defined_struct() {
                DefinedStruct::BaseBoardInformation(board) => {
                    manufacturer = board.manufacturer().to_string();
                    product = board.product().to_string();
                    version = board.version().to_string();
                    serial_number = board.serial_number().to_string();
                    asset_tag = board.asset_tag().to_string();
                }
                DefinedStruct::Information(b) => {
                    bios = BiosInfo {
                        vendor: b.vendor().to_string(),
                        version: b.version().to_string(),
                        release_date: b.release_date().to_string(),
                    };
                }
                DefinedStruct::MemoryDevice(mem) => {
                    let size_mb = match mem.size() {
                        Some(smbioslib::MemorySize::Megabytes(mb)) => mb as u64,
                        Some(smbioslib::MemorySize::Kilobytes(kb)) => kb as u64 / 1024,
                        _ => 0,
                    };

                    let speed_mhz = match mem.speed() {
                        Some(smbioslib::MemorySpeed::MTs(mts)) => mts as u32,
                        _ => 0,
                    };

                    memory_slots.push(MemorySlot {
                        slot_label: mem.device_locator().to_string(),
                        bank_label: mem.bank_locator().to_string(),
                        manufacturer: mem.manufacturer().to_string(),
                        serial_number: mem.serial_number().to_string(),
                        part_number: mem.part_number().to_string(),
                        size_mb,
                        speed_mhz,
                        memory_type: format!("{:?}", mem.memory_type()),
                        form_factor: format!("{:?}", mem.form_factor()),
                        configured_voltage: format!("{:?}", mem.configured_voltage()),
                    });
                }
                _ => {}
            }
        }
    }

    MotherboardInfo {
        manufacturer,
        product,
        version,
        serial_number,
        asset_tag,
        bios,
        memory_slots,
    }
}
