#![allow(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Component, Path, PathBuf, Prefix};
use std::ptr;

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ELEVATION_REQUIRED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{
    CREATE_NEW_CONSOLE, CreateProcessW, GetCurrentProcess, OpenProcessToken, PROCESS_INFORMATION,
    STARTUPINFOW,
};

const MAX_COMMAND_LINE: usize = 32_767;

pub fn start(executable: &str, arguments: &str) -> Result<u32, String> {
    let executable = resolve_executable(executable, system_directory).map_err(launch_message)?;
    let command_line = command_line(&executable, arguments).map_err(launch_message)?;
    create_process(&executable, command_line).map_err(launch_message)
}

pub fn privilege_notice() -> &'static str {
    match current_token_is_elevated() {
        Ok(true) => "This task will run with administrator privileges.",
        Ok(false) => "This task will run with your current Windows user privileges.",
        Err(_) => "This task will inherit TuskManager's Windows privileges.",
    }
}

fn resolve_executable(
    input: &str,
    system_directory: impl FnOnce() -> io::Result<PathBuf>,
) -> io::Result<PathBuf> {
    let trimmed = input.trim();
    let name = trimmed
        .strip_prefix('"')
        .and_then(|path| path.strip_suffix('"'))
        .unwrap_or(trimmed);
    if name.is_empty() || name.contains('"') || name.chars().any(char::is_control) {
        return Err(invalid(
            "Enter a Windows executable path or system tool name.",
        ));
    }

    let path = Path::new(name);
    let is_exe = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    let mut components = path.components();
    match components.next() {
        Some(Component::Normal(file)) if file == path.as_os_str() => {
            let supported = name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
            if !supported || (path.extension().is_some() && !is_exe) {
                return Err(invalid(
                    "Enter a system tool name or the full path to an .exe file.",
                ));
            }
            let mut executable = system_directory()?.join(path);
            executable.set_extension("exe");
            Ok(executable)
        }
        Some(Component::Prefix(prefix))
            if path.is_absolute()
                && matches!(prefix.kind(), Prefix::Disk(_) | Prefix::UNC(_, _))
                && is_exe
                && !components.any(|part| {
                    part.as_os_str()
                        .encode_wide()
                        .any(|unit| unit == u16::from(b':'))
                }) =>
        {
            Ok(path.to_owned())
        }
        _ => Err(invalid(
            "Enter a system tool name or the full path to an .exe file.",
        )),
    }
}

fn command_line(executable: &Path, arguments: &str) -> io::Result<Vec<u16>> {
    if arguments.contains(['\0', '\r', '\n']) {
        return Err(invalid("Arguments must be a single line of text."));
    }
    let command: Vec<u16> = "\""
        .encode_utf16()
        .chain(executable.as_os_str().encode_wide())
        .chain("\" ".encode_utf16())
        .chain(arguments.encode_utf16())
        .chain([0])
        .take(MAX_COMMAND_LINE + 1)
        .collect();
    if command.len() > MAX_COMMAND_LINE {
        return Err(invalid(
            "The executable and arguments exceed the Windows command line limit.",
        ));
    }
    Ok(command)
}

fn create_process(executable: &Path, mut command_line: Vec<u16>) -> io::Result<u32> {
    let parent = executable
        .parent()
        .ok_or_else(|| invalid("The executable needs a working directory."))?;
    let application = wide_z(executable.as_os_str());
    let directory = wide_z(parent.as_os_str());
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // Both paths are NUL-terminated. Windows may modify the command-line buffer
    // during the call. Successful creation transfers two independent handles.
    let created = unsafe {
        CreateProcessW(
            application.as_ptr(),
            command_line.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            CREATE_NEW_CONSOLE,
            ptr::null(),
            directory.as_ptr(),
            &startup,
            &mut process,
        )
    };
    if created == 0 {
        return Err(io::Error::last_os_error());
    }
    // These handles are owned by this process and are valid on success.
    let _process = unsafe { OwnedHandle::from_raw_handle(process.hProcess) };
    let _thread = unsafe { OwnedHandle::from_raw_handle(process.hThread) };
    Ok(process.dwProcessId)
}

fn system_directory() -> io::Result<PathBuf> {
    let mut buffer = vec![0; 260];
    loop {
        // The buffer is writable for exactly the number of code units supplied.
        let length =
            unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        if length == 0 {
            return Err(io::Error::last_os_error());
        }
        if length < buffer.len() {
            return Ok(OsString::from_wide(&buffer[..length]).into());
        }
        buffer.resize(length + 1, 0);
    }
}

fn current_token_is_elevated() -> io::Result<bool> {
    let mut token = ptr::null_mut();
    // The current-process pseudo handle is valid, and token receives an owned handle.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // OpenProcessToken transferred this handle on success.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0;
    // The output object has the layout and size expected for TokenElevation.
    let queried = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    };
    if queried == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(elevation.TokenIsElevated != 0)
}

fn wide_z(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn launch_message(error: io::Error) -> String {
    match error.raw_os_error().map(|code| code as u32) {
        Some(ERROR_ACCESS_DENIED) => "Windows denied access to the executable.".into(),
        Some(ERROR_ELEVATION_REQUIRED) => {
            "This executable requires administrator privileges.".into()
        }
        Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => {
            "Windows could not find the executable.".into()
        }
        _ => format!("Could not start the task. {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_only_explicit_executables_and_system_tool_names() {
        let system = || Ok(PathBuf::from(r"D:\Windows\System32"));
        assert_eq!(
            resolve_executable("notepad", system).unwrap(),
            Path::new(r"D:\Windows\System32\notepad.exe")
        );
        assert_eq!(
            resolve_executable(r#""C:\Program Files\Example.EXE""#, system).unwrap(),
            Path::new(r"C:\Program Files\Example.EXE")
        );
        assert_eq!(
            resolve_executable(r"\\server\share\Example.exe", system).unwrap(),
            Path::new(r"\\server\share\Example.exe")
        );
        for invalid in [
            "",
            "test.cmd",
            "test.exe /q",
            r".\test.exe",
            r"C:test.exe",
            r"\folder\test.exe",
            r"\\.\C:\test.exe",
            r"C:\test.txt:stream.exe",
            r"C:\folder\test.bat",
            "test\0.exe",
        ] {
            assert!(resolve_executable(invalid, system).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn quotes_the_program_and_preserves_windows_argument_text() {
        let path = Path::new(r"C:\Path With Spaces\Example.exe");
        let line = command_line(path, r#""a b" "c\"d" & | %TEMP%"#).unwrap();
        assert_eq!(
            String::from_utf16(&line[..line.len() - 1]).unwrap(),
            r#""C:\Path With Spaces\Example.exe" "a b" "c\"d" & | %TEMP%"#
        );
        assert_eq!(line.last(), Some(&0));
        assert!(command_line(path, "a\0b").is_err());
        assert!(command_line(path, "a\nb").is_err());
        assert!(command_line(path, &"😀".repeat(MAX_COMMAND_LINE / 2)).is_err());
    }

    #[test]
    fn reports_permission_and_missing_file_errors() {
        for (code, expected) in [
            (
                ERROR_ACCESS_DENIED,
                "Windows denied access to the executable.",
            ),
            (
                ERROR_ELEVATION_REQUIRED,
                "This executable requires administrator privileges.",
            ),
            (
                ERROR_FILE_NOT_FOUND,
                "Windows could not find the executable.",
            ),
        ] {
            assert_eq!(
                launch_message(io::Error::from_raw_os_error(code as i32)),
                expected
            );
        }
        assert!(current_token_is_elevated().is_ok());
    }
}
