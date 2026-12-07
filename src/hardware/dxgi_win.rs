use std::collections::HashMap;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};

/// Queries 64-bit `DedicatedVideoMemory` via DXGI to avoid the 4 GiB uint32 cap
/// in `Win32_VideoController.AdapterRAM`.
pub fn query_dxgi_vram_map() -> HashMap<String, u64> {
    let mut map = HashMap::new();
    let factory: IDXGIFactory1 = match unsafe { CreateDXGIFactory1() } {
        Ok(f) => f,
        Err(e) => {
            log::warn!("Falha ao criar IDXGIFactory1 para VRAM: {e}");
            return map;
        }
    };

    let mut idx = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(idx) } {
        if let Ok(desc) = unsafe { adapter.GetDesc1() } {
            let end = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end])
                .trim()
                .to_lowercase();
            let vram = desc.DedicatedVideoMemory as u64;
            if !name.is_empty() && vram > 0 {
                map.entry(name)
                    .and_modify(|prev| {
                        if vram > *prev {
                            *prev = vram;
                        }
                    })
                    .or_insert(vram);
            }
        }
        idx += 1;
    }

    map
}
