use std::mem::{offset_of, size_of};

use windows::Win32::System::SystemInformation::{
    CacheData as CACHE_DATA, CacheInstruction as CACHE_INSTRUCTION, CacheUnified as CACHE_UNIFIED,
    GetLogicalProcessorInformationEx, RelationCache, CACHE_RELATIONSHIP, GROUP_AFFINITY,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};

use crate::core::cpu::{CpuCache, CpuCacheKind};

pub(super) fn collect() -> Option<Vec<CpuCache>> {
    type Record = SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX;
    const CACHE_OFFSET: usize = offset_of!(Record, Anonymous);
    const MASK_OFFSET: usize = CACHE_OFFSET + offset_of!(CACHE_RELATIONSHIP, Anonymous);

    let mut length = 0;
    // SAFETY: The null-buffer call only writes the required size to length.
    let _ = unsafe { GetLogicalProcessorInformationEx(RelationCache, None, &mut length) };
    if length == 0 {
        return None;
    }
    let mut buffer = vec![0usize; (length as usize).div_ceil(size_of::<usize>())];
    let bytes = buffer.as_mut_ptr().cast::<u8>();
    // SAFETY: The aligned allocation is at least length bytes and lives through parsing.
    unsafe { GetLogicalProcessorInformationEx(RelationCache, Some(bytes.cast()), &mut length) }
        .ok()?;
    if length as usize > buffer.len() * size_of::<usize>() {
        return None;
    }

    let mut caches: Vec<CpuCache> = Vec::new();
    let mut offset = 0;
    while offset < length as usize {
        let remaining = length as usize - offset;
        if remaining < CACHE_OFFSET {
            return None;
        }
        // SAFETY: The offset is inside the initialized buffer.
        let record = unsafe { bytes.add(offset) };
        // SAFETY: The bounds check covers the record header and the size field is a u32.
        let size = unsafe {
            record
                .add(offset_of!(Record, Size))
                .cast::<u32>()
                .read_unaligned()
        } as usize;
        if size < CACHE_OFFSET + size_of::<CACHE_RELATIONSHIP>() || size > remaining {
            return None;
        }
        // SAFETY: RelationCache returns cache records, and all fixed fields fit in this record.
        let cache = unsafe {
            record
                .add(CACHE_OFFSET)
                .cast::<CACHE_RELATIONSHIP>()
                .read_unaligned()
        };
        offset += size;

        let kind = match cache.Type {
            CACHE_DATA => CpuCacheKind::Data,
            CACHE_INSTRUCTION => CpuCacheKind::Instruction,
            CACHE_UNIFIED => CpuCacheKind::Unified,
            _ => continue,
        };
        // Older Windows versions report one mask without the GroupCount field.
        let groups = usize::from(cache.GroupCount.max(1));
        if groups > (size - MASK_OFFSET) / size_of::<GROUP_AFFINITY>() {
            return None;
        }
        let logical_processors = (0..groups)
            .map(|index| {
                // SAFETY: Each mask is within the validated extent of the variable-length record.
                let group = unsafe {
                    record
                        .add(MASK_OFFSET + index * size_of::<GROUP_AFFINITY>())
                        .cast::<GROUP_AFFINITY>()
                        .read_unaligned()
                };
                group.Mask.count_ones()
            })
            .sum();
        let size_bytes = u64::from(cache.CacheSize);
        if let Some(existing) = caches.iter_mut().find(|entry| {
            entry.level == cache.Level
                && entry.kind == kind
                && entry.size_bytes == size_bytes
                && entry.logical_processors == Some(logical_processors)
        }) {
            existing.instances = existing.instances.map(|count| count + 1);
        } else {
            caches.push(CpuCache {
                level: cache.Level,
                kind,
                size_bytes,
                logical_processors: Some(logical_processors),
                instances: Some(1),
            });
        }
    }
    caches.sort_unstable_by_key(|entry| (entry.level, entry.kind, entry.size_bytes));
    (!caches.is_empty()).then_some(caches)
}
