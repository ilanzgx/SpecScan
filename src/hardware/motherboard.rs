use std::collections::BTreeSet;

use smbioslib::{DefinedStruct, Handle};

pub use crate::core::motherboard::*;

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
    let mut installed_handles = Vec::new();
    let mut memory_channels = Vec::new();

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

                    if size_mb > 0 {
                        installed_handles.push(structure.header.handle());
                    }
                    let configured_speed_mts = match mem.configured_memory_speed() {
                        Some(smbioslib::MemorySpeed::MTs(speed)) => Some(u32::from(speed)),
                        Some(smbioslib::MemorySpeed::SeeExtendedSpeed) => {
                            match mem.extended_configured_memory_speed() {
                                Some(smbioslib::MemorySpeedExtended::MTs(speed)) => Some(speed),
                                _ => None,
                            }
                        }
                        _ => None,
                    };
                    memory_slots.push(MemorySlot {
                        slot_label: mem.device_locator().to_string(),
                        bank_label: mem.bank_locator().to_string(),
                        manufacturer: mem.manufacturer().to_string(),
                        serial_number: mem.serial_number().to_string(),
                        part_number: mem.part_number().to_string(),
                        size_mb,
                        speed_mhz,
                        configured_speed_mts,
                        memory_type: format!("{:?}", mem.memory_type()),
                        form_factor: format!("{:?}", mem.form_factor()),
                        configured_voltage: format!("{:?}", mem.configured_voltage()),
                    });
                }
                DefinedStruct::MemoryChannel(channel) => memory_channels.push(
                    channel
                        .load_handle_pairs_iterator()
                        .filter_map(|pair| pair.handle())
                        .collect(),
                ),
                _ => {}
            }
        }
    }

    let populated_memory_channels =
        mapped_channels(&installed_handles, &memory_channels).or_else(|| {
            let mut channels = BTreeSet::new();
            for slot in memory_slots.iter().filter(|slot| slot.size_mb > 0) {
                let channel =
                    channel_label(&slot.bank_label).or_else(|| channel_label(&slot.slot_label))?;
                channels.insert(channel);
            }
            (!channels.is_empty()).then_some(channels.len())
        });

    MotherboardInfo {
        manufacturer,
        product,
        version,
        serial_number,
        asset_tag,
        bios,
        memory_slots,
        populated_memory_channels,
    }
}

fn mapped_channels(installed: &[Handle], channels: &[Vec<Handle>]) -> Option<usize> {
    if installed.is_empty()
        || !installed.iter().all(|handle| {
            channels
                .iter()
                .filter(|channel| channel.contains(handle))
                .take(2)
                .count()
                == 1
        })
    {
        return None;
    }
    Some(
        channels
            .iter()
            .filter(|channel| channel.iter().any(|handle| installed.contains(handle)))
            .count(),
    )
}

fn channel_label(label: &str) -> Option<char> {
    let label = label.trim().to_ascii_uppercase();
    let mut parts = label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty());
    let first = parts.next()?;
    if let Some(channel) = first.strip_prefix("CHANNEL") {
        let channel = if channel.is_empty() {
            parts.next()?
        } else {
            channel
        };
        return (channel.len() == 1)
            .then(|| channel.chars().next())
            .flatten();
    }
    let dimm = first.strip_prefix("DIMM")?;
    let dimm = if dimm.is_empty() { parts.next()? } else { dimm };
    let mut chars = dimm.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    (letter.is_ascii_alphabetic()
        && !chars.as_str().is_empty()
        && chars.all(|c| c.is_ascii_digit()))
    .then_some(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_firmware_channels_with_installed_modules() {
        let slots = [Handle(1), Handle(2), Handle(3)];
        assert_eq!(
            mapped_channels(
                &slots,
                &[vec![Handle(1), Handle(2)], vec![Handle(3)], vec![Handle(4)]]
            ),
            Some(2)
        );
        assert_eq!(mapped_channels(&slots, &[vec![Handle(1), Handle(2)]]), None);
        assert_eq!(channel_label("DIMM_A2"), Some('A'));
        assert_eq!(channel_label("ChannelB-DIMM0"), Some('B'));
        assert_eq!(channel_label("BANK 0"), None);
    }
}
