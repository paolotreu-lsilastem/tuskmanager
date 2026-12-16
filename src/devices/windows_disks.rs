#![allow(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::mem::{align_of, size_of};
use std::ptr::{null, null_mut};
use std::slice;

use windows_sys::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_LARGE,
    PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};

use super::{DeviceKey, DeviceKind, DeviceReading, clean_label};

const MAX_COUNTER_ARRAY_BYTES: u32 = 1024 * 1024;
const _: () = assert!(align_of::<u64>() >= align_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());

struct Query(PDH_HQUERY);

impl Query {
    fn new() -> Option<Self> {
        let mut query = null_mut();
        // SAFETY: null selects real-time local data; query points to writable handle storage.
        (unsafe { PdhOpenQueryW(null(), 0, &mut query) } == 0 && !query.is_null())
            .then(|| Self(query))
    }

    fn add_counter(&self, path: &str) -> Option<PDH_HCOUNTER> {
        let path: Vec<_> = path.encode_utf16().chain([0]).collect();
        let mut counter = null_mut();
        // SAFETY: the query is live, path is null-terminated, and counter is writable.
        (unsafe { PdhAddEnglishCounterW(self.0, path.as_ptr(), 0, &mut counter) } == 0
            && !counter.is_null())
        .then_some(counter)
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: the owned query is closed exactly once, including its attached counters.
        unsafe { PdhCloseQuery(self.0) };
    }
}

pub(super) struct WindowsDisks {
    query: Query,
    read: PDH_HCOUNTER,
    write: PDH_HCOUNTER,
    previous: BTreeSet<Vec<u16>>,
    buffer: Vec<u64>,
}

impl WindowsDisks {
    pub(super) fn new() -> Option<Self> {
        let query = Query::new()?;
        let read = query.add_counter(r"\LogicalDisk(*)\Disk Read Bytes/sec")?;
        let write = query.add_counter(r"\LogicalDisk(*)\Disk Write Bytes/sec")?;
        Some(Self {
            query,
            read,
            write,
            previous: BTreeSet::new(),
            buffer: Vec::new(),
        })
    }

    pub(super) fn sample(&mut self) -> Vec<DeviceReading> {
        // SAFETY: all counters belong to this live query and collection is synchronous.
        let status = unsafe { PdhCollectQueryData(self.query.0) };
        if status != 0 {
            self.previous.clear();
            return Vec::new();
        }

        let mut rates = BTreeMap::<_, (Option<u64>, Option<u64>)>::new();
        for (device, rate) in counter_array(self.read, &mut self.buffer) {
            rates.entry(device).or_default().0 = rate;
        }
        for (device, rate) in counter_array(self.write, &mut self.buffer) {
            rates.entry(device).or_default().1 = rate;
        }

        let readings = rates
            .iter()
            .map(|(device, &(incoming, outgoing))| {
                let ready = self.previous.contains(device);
                DeviceReading {
                    key: DeviceKey::Volume(device.clone()),
                    kind: DeviceKind::Disk,
                    name: clean_label(&String::from_utf16_lossy(device)),
                    incoming: incoming.filter(|_| ready),
                    outgoing: outgoing.filter(|_| ready),
                }
            })
            .collect();
        self.previous = rates.into_keys().collect();
        readings
    }
}

fn counter_array(counter: PDH_HCOUNTER, buffer: &mut Vec<u64>) -> Vec<(Vec<u16>, Option<u64>)> {
    let mut bytes = 0;
    let mut count = 0;
    // SAFETY: with zero bytes and a null buffer, PDH only reports the required capacity.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut bytes, &mut count, null_mut())
    };
    if status != PDH_MORE_DATA || bytes == 0 || bytes > MAX_COUNTER_ARRAY_BYTES {
        return Vec::new();
    }

    let words = (bytes as usize).div_ceil(size_of::<u64>());
    buffer.resize(words, 0);
    let mut written_bytes = bytes;
    // SAFETY: the initialized buffer has at least bytes bytes and the required item alignment.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_LARGE,
            &mut written_bytes,
            &mut count,
            buffer.as_mut_ptr().cast(),
        )
    };
    let count = count as usize;
    let written_bytes = written_bytes as usize;
    let Some(header_bytes) = count.checked_mul(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) else {
        return Vec::new();
    };
    if status != 0 || written_bytes > bytes as usize || header_bytes > written_bytes {
        return Vec::new();
    }

    // SAFETY: on success, PDH initialized count aligned item headers within the buffer.
    let entries = unsafe { slice::from_raw_parts(buffer.as_ptr().cast(), count) };
    let names = buffer.as_ptr().cast::<u8>().wrapping_add(header_bytes);
    // SAFETY: the name region excludes the C struct padding and stays within the buffer.
    // The aligned item headers end on a u16 boundary, and all name bytes were initialized.
    let name_words =
        unsafe { slice::from_raw_parts(names.cast(), (written_bytes - header_bytes) / 2) };
    let total: Vec<u16> = "_Total".encode_utf16().collect();
    entries
        .iter()
        .filter_map(|entry: &PDH_FMT_COUNTERVALUE_ITEM_W| {
            let name = counter_name(name_words, entry.szName)?;
            if name.is_empty() || name == total {
                return None;
            }
            let rate = if matches!(
                entry.FmtValue.CStatus,
                PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA
            ) {
                // SAFETY: the successful call selected PDH_FMT_LARGE and marked this value valid.
                u64::try_from(unsafe { entry.FmtValue.Anonymous.largeValue }).ok()
            } else {
                None
            };
            Some((name.to_vec(), rate))
        })
        .collect()
}

fn counter_name(words: &[u16], name: *const u16) -> Option<&[u16]> {
    let offset = name.addr().checked_sub(words.as_ptr().addr())?;
    if !offset.is_multiple_of(size_of::<u16>()) {
        return None;
    }
    let suffix = words.get(offset / size_of::<u16>()..)?;
    let end = suffix.iter().position(|&word| word == 0)?;
    Some(&suffix[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_only_within_the_pdh_string_region() {
        let words = [65, 0, 66, 0, 67];
        let start = words.as_ptr();
        assert_eq!(counter_name(&words, start.wrapping_add(2)), Some(&[66][..]));
        assert_eq!(counter_name(&words, start.wrapping_add(4)), None);
        assert_eq!(counter_name(&words, start.wrapping_add(5)), None);
        assert_eq!(counter_name(&words, start.wrapping_sub(1)), None);
        assert_eq!(counter_name(&words, start.wrapping_byte_add(1)), None);
    }
}
