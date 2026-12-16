use std::io;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Service {
    pub name: String,
    pub display_name: String,
    pub state: ServiceState,
    pub pid: Option<u32>,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ServiceState {
    Running,
    Stopped,
    Paused,
    Starting,
    Stopping,
    Pausing,
    Resuming,
    Unknown,
}

impl ServiceState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Stopped => "Stopped",
            Self::Paused => "Paused",
            Self::Starting => "Starting",
            Self::Stopping => "Stopping",
            Self::Pausing => "Pausing",
            Self::Resuming => "Resuming",
            Self::Unknown => "Unknown",
        }
    }
}

#[cfg(windows)]
pub fn inventory() -> io::Result<Vec<Service>> {
    platform::inventory()
}

#[cfg(not(windows))]
pub fn inventory() -> io::Result<Vec<Service>> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Service inventory is available on Windows",
    ))
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod platform {
    use std::{collections::HashSet, mem, mem::MaybeUninit, ptr, slice};

    use windows_sys::Win32::Foundation::ERROR_MORE_DATA;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW, OpenSCManagerW,
        SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_CONTINUE_PENDING,
        SERVICE_PAUSE_PENDING, SERVICE_PAUSED, SERVICE_RUNNING, SERVICE_START_PENDING,
        SERVICE_STATE_ALL, SERVICE_STATUS_PROCESS, SERVICE_STOP_PENDING, SERVICE_STOPPED,
        SERVICE_WIN32,
    };

    use super::{Service, ServiceState, io};

    const PAGE_BYTES: u32 = 256 * 1024;

    struct Manager(SC_HANDLE);

    impl Drop for Manager {
        fn drop(&mut self) {
            // SAFETY: We own this handle from a successful OpenSCManagerW call.
            unsafe { CloseServiceHandle(self.0) };
        }
    }

    pub(super) fn inventory() -> io::Result<Vec<Service>> {
        // SAFETY: Null names select the local machine and its active service database.
        let manager =
            unsafe { OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_ENUMERATE_SERVICE) };
        if manager.is_null() {
            return Err(io::Error::last_os_error());
        }
        let manager = Manager(manager);

        // Pointer-sized words provide the alignment required by the returned records.
        let mut buffer =
            vec![MaybeUninit::new(0_usize); PAGE_BYTES as usize / mem::size_of::<usize>()];
        let mut services = Vec::new();
        let mut resume = 0;
        let mut seen_resumes = HashSet::from([resume]);

        loop {
            let mut required = 0;
            let mut returned = 0;
            // SAFETY: The manager is live and the buffer and output values are writable
            // for their advertised sizes for the duration of this call.
            let succeeded = unsafe {
                EnumServicesStatusExW(
                    manager.0,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_WIN32,
                    SERVICE_STATE_ALL,
                    buffer.as_mut_ptr().cast(),
                    PAGE_BYTES,
                    &mut required,
                    &mut returned,
                    &mut resume,
                    ptr::null(),
                )
            } != 0;
            if !succeeded {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(ERROR_MORE_DATA as i32) {
                    return Err(error);
                }
                if returned == 0 || !seen_resumes.insert(resume) {
                    return Err(invalid_page("Service enumeration did not make progress"));
                }
            }

            append_page(&buffer, returned as usize, &mut services)?;
            if succeeded {
                services.sort_unstable_by(|left, right| left.name.cmp(&right.name));
                return Ok(services);
            }
        }
    }

    fn append_page(
        buffer: &[MaybeUninit<usize>],
        count: usize,
        services: &mut Vec<Service>,
    ) -> io::Result<()> {
        let bytes = mem::size_of_val(buffer);
        let record_bytes = mem::size_of::<ENUM_SERVICE_STATUS_PROCESSW>();
        if count > bytes / record_bytes {
            return Err(invalid_page("Invalid service count in inventory"));
        }

        // SAFETY: The zero-initialized buffer remains live and is aligned for the SCM
        // records. The API reports this many records, and the count fits the buffer.
        let entries = unsafe {
            slice::from_raw_parts(
                buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count,
            )
        };
        let string_offset = count * record_bytes;
        // SAFETY: The record count bounds string_offset, and the remaining originally
        // zero-initialized memory receives UTF-16 strings from the API.
        let strings = unsafe {
            slice::from_raw_parts(
                buffer.as_ptr().cast::<u8>().add(string_offset),
                bytes - string_offset,
            )
        };
        let string_base = strings.as_ptr().addr();

        for entry in entries {
            let (state, pid) = status(entry.ServiceStatusProcess);
            services.push(Service {
                name: read_name(strings, string_base, entry.lpServiceName.addr())?,
                display_name: read_name(strings, string_base, entry.lpDisplayName.addr())?,
                state,
                pid,
            });
        }
        Ok(())
    }

    fn invalid_page(message: &'static str) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, message)
    }

    fn read_name(strings: &[u8], base: usize, address: usize) -> io::Result<String> {
        let encoded = address
            .checked_sub(base)
            .filter(|offset| offset.is_multiple_of(2))
            .and_then(|offset| strings.get(offset..))
            .ok_or_else(|| invalid_page("Service name is outside the inventory buffer"))?;

        let mut utf16 = Vec::new();
        for &unit in encoded.as_chunks::<2>().0 {
            let unit = u16::from_le_bytes(unit);
            if unit == 0 {
                return Ok(String::from_utf16_lossy(&utf16));
            }
            utf16.push(unit);
        }
        Err(invalid_page("Unterminated service name in inventory"))
    }

    fn status(status: SERVICE_STATUS_PROCESS) -> (ServiceState, Option<u32>) {
        let state = match status.dwCurrentState {
            SERVICE_RUNNING => ServiceState::Running,
            SERVICE_STOPPED => ServiceState::Stopped,
            SERVICE_PAUSED => ServiceState::Paused,
            SERVICE_START_PENDING => ServiceState::Starting,
            SERVICE_STOP_PENDING => ServiceState::Stopping,
            SERVICE_PAUSE_PENDING => ServiceState::Pausing,
            SERVICE_CONTINUE_PENDING => ServiceState::Resuming,
            _ => ServiceState::Unknown,
        };
        let pid = (status.dwProcessId != 0
            && matches!(
                state,
                ServiceState::Running
                    | ServiceState::Paused
                    | ServiceState::Pausing
                    | ServiceState::Resuming
            ))
        .then_some(status.dwProcessId);
        (state, pid)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn bounds_checks_service_name_data() {
            let strings = [b'A', 0, 0, 0];
            assert_eq!(read_name(&strings, 10, 10).unwrap(), "A");
            assert!(read_name(&strings, 10, 0).is_err());
            assert!(read_name(&strings, 10, 11).is_err());
            assert!(read_name(&strings, 10, 14).is_err());
            assert!(read_name(&strings[..2], 10, 10).is_err());
        }

        #[test]
        fn omits_unreliable_service_process_ids() {
            let mut raw = SERVICE_STATUS_PROCESS {
                dwCurrentState: SERVICE_RUNNING,
                dwProcessId: 123,
                ..Default::default()
            };
            assert_eq!(status(raw), (ServiceState::Running, Some(123)));
            raw.dwCurrentState = SERVICE_STOP_PENDING;
            assert_eq!(status(raw), (ServiceState::Stopping, None));
            raw.dwCurrentState = SERVICE_RUNNING;
            raw.dwProcessId = 0;
            assert_eq!(status(raw), (ServiceState::Running, None));
        }
    }
}
