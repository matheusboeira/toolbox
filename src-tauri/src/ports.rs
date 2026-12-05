use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::size_of;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ptr::{addr_of, null_mut};

use serde::Serialize;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_PARAMETER, FILETIME, GetLastError,
    HANDLE, INVALID_HANDLE_VALUE, NO_ERROR,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP_STATE_CLOSE_WAIT, MIB_TCP_STATE_CLOSING,
    MIB_TCP_STATE_ESTAB, MIB_TCP_STATE_FIN_WAIT1, MIB_TCP_STATE_FIN_WAIT2, MIB_TCP_STATE_LAST_ACK,
    MIB_TCP_STATE_LISTEN, MIB_TCP_STATE_TIME_WAIT, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
    MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDP6TABLE_OWNER_PID,
    MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, PROCESS_VM_READ, QueryFullProcessImageNameW, TerminateProcess,
};

/// The pids Windows itself runs as: the idle process and the kernel.
const SYSTEM_PIDS: [u32; 2] = [0, 4];
const TABLE_ATTEMPTS: usize = 3;
const MAX_PATH_CHARS: usize = 32_768;
/// 100 ns ticks between 1601-01-01, where FILETIME starts, and the Unix epoch.
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
const TICKS_PER_MILLISECOND: u64 = 10_000;
const TERMINATED_EXIT_CODE: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Protocol {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SocketState {
    Listening,
    Connected,
    Closing,
    Unknown,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Socket {
    pub protocol: Protocol,
    pub state: SocketState,
    pub local_address: String,
    pub local_port: u16,
    pub remote_address: Option<String>,
    pub remote_port: Option<u16>,
    pub pid: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub parent_pid: u32,
    pub path: Option<String>,
    pub memory_bytes: Option<u64>,
    pub started_ms: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct PortsSnapshot {
    pub sockets: Vec<Socket>,
    pub processes: Vec<ProcessInfo>,
}

/// Every TCP and UDP socket, and the processes that own them and their parents.
pub fn snapshot() -> Result<PortsSnapshot, String> {
    let mut sockets = tcp_sockets()?;
    sockets.extend(udp_sockets()?);

    let names = process_names()?;
    let owners: HashSet<u32> = sockets.iter().map(|socket| socket.pid).collect();
    let parents: HashSet<u32> = owners.iter().filter_map(|owner| names.get(owner).map(|entry| entry.1)).collect();
    let processes = names
        .iter()
        .filter(|(pid, _)| owners.contains(pid) || parents.contains(pid))
        .map(|(&pid, (name, parent_pid))| process_info(pid, name, *parent_pid))
        .collect();

    Ok(PortsSnapshot { sockets, processes })
}

pub fn end_process(pid: u32) -> Result<(), String> {
    if SYSTEM_PIDS.contains(&pid) || pid == std::process::id() {
        return Err("protected-process".to_owned());
    }

    let process = OwnedHandle::open(PROCESS_TERMINATE, pid).ok_or_else(last_process_error)?;
    // SAFETY: `process` is a live handle opened with PROCESS_TERMINATE.
    if unsafe { TerminateProcess(process.0, TERMINATED_EXIT_CODE) } == 0 {
        return Err(last_process_error());
    }
    Ok(())
}

fn last_process_error() -> String {
    // SAFETY: reads the calling thread's last error, set by the failed call just before.
    match unsafe { GetLastError() } {
        ERROR_ACCESS_DENIED => "access-denied".to_owned(),
        ERROR_INVALID_PARAMETER => "process-not-found".to_owned(),
        _ => "end-process-failed".to_owned(),
    }
}

/// A process handle closed when dropped.
struct OwnedHandle(HANDLE);

impl OwnedHandle {
    fn open(rights: PROCESS_ACCESS_RIGHTS, pid: u32) -> Option<Self> {
        // SAFETY: OpenProcess takes plain values and returns null when it fails.
        let handle = unsafe { OpenProcess(rights, 0, pid) };
        (!handle.is_null()).then_some(Self(handle))
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: the handle is open and owned by this value alone.
        unsafe { CloseHandle(self.0) };
    }
}

/// Calls an IP Helper table function until its buffer is big enough. The buffer is `u32`s so the
/// table's fields, all 32-bit, are aligned.
fn read_table(fetch: impl Fn(*mut c_void, *mut u32) -> u32) -> Result<Vec<u32>, String> {
    let mut size = 0u32;
    fetch(null_mut(), &mut size);

    for _ in 0..TABLE_ATTEMPTS {
        let mut buffer = vec![0u32; (size as usize).div_ceil(size_of::<u32>()) + 1];
        match fetch(buffer.as_mut_ptr().cast(), &mut size) {
            NO_ERROR => return Ok(buffer),
            ERROR_INSUFFICIENT_BUFFER => continue,
            _ => break,
        }
    }
    Err("ports-unavailable".to_owned())
}

/// The rows of a table that starts with its row count, as every `MIB_*TABLE_OWNER_PID` does.
///
/// # Safety
/// `buffer` must hold a table filled by Windows whose rows are `Row`, laid out as `Table`.
unsafe fn rows<Table, Row>(buffer: &[u32], rows_of: impl Fn(*const Table) -> *const Row) -> &[Row] {
    let table = buffer.as_ptr().cast::<Table>();
    let count = buffer[0] as usize;
    // SAFETY: the caller promises the layout, and Windows wrote `count` rows after the count.
    unsafe { std::slice::from_raw_parts(rows_of(table), count) }
}

fn tcp_sockets() -> Result<Vec<Socket>, String> {
    let v4 = read_table(|table, size| unsafe {
        GetExtendedTcpTable(table, size, 0, u32::from(AF_INET), TCP_TABLE_OWNER_PID_ALL, 0)
    })?;
    let v6 = read_table(|table, size| unsafe {
        GetExtendedTcpTable(table, size, 0, u32::from(AF_INET6), TCP_TABLE_OWNER_PID_ALL, 0)
    })?;
    // SAFETY: each buffer was filled by GetExtendedTcpTable for its address family and table class.
    let (v4_rows, v6_rows) = unsafe {
        (
            rows::<MIB_TCPTABLE_OWNER_PID, MIB_TCPROW_OWNER_PID>(&v4, |table| addr_of!((*table).table).cast()),
            rows::<MIB_TCP6TABLE_OWNER_PID, MIB_TCP6ROW_OWNER_PID>(&v6, |table| addr_of!((*table).table).cast()),
        )
    };

    Ok(v4_rows.iter().map(tcp_v4_socket).chain(v6_rows.iter().map(tcp_v6_socket)).collect())
}

fn tcp_v4_socket(row: &MIB_TCPROW_OWNER_PID) -> Socket {
    let state = socket_state(row.dwState);
    let is_connected = state != SocketState::Listening;

    Socket {
        protocol: Protocol::Tcp,
        state,
        local_address: ipv4(row.dwLocalAddr).to_string(),
        local_port: port(row.dwLocalPort),
        remote_address: is_connected.then(|| ipv4(row.dwRemoteAddr).to_string()),
        remote_port: is_connected.then(|| port(row.dwRemotePort)),
        pid: row.dwOwningPid,
    }
}

fn tcp_v6_socket(row: &MIB_TCP6ROW_OWNER_PID) -> Socket {
    let state = socket_state(row.dwState);
    let is_connected = state != SocketState::Listening;

    Socket {
        protocol: Protocol::Tcp,
        state,
        local_address: address_text(IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr))),
        local_port: port(row.dwLocalPort),
        remote_address: is_connected.then(|| address_text(IpAddr::V6(Ipv6Addr::from(row.ucRemoteAddr)))),
        remote_port: is_connected.then(|| port(row.dwRemotePort)),
        pid: row.dwOwningPid,
    }
}

fn udp_sockets() -> Result<Vec<Socket>, String> {
    let v4 = read_table(|table, size| unsafe {
        GetExtendedUdpTable(table, size, 0, u32::from(AF_INET), UDP_TABLE_OWNER_PID, 0)
    })?;
    let v6 = read_table(|table, size| unsafe {
        GetExtendedUdpTable(table, size, 0, u32::from(AF_INET6), UDP_TABLE_OWNER_PID, 0)
    })?;
    // SAFETY: each buffer was filled by GetExtendedUdpTable for its address family and table class.
    let (v4_rows, v6_rows) = unsafe {
        (
            rows::<MIB_UDPTABLE_OWNER_PID, MIB_UDPROW_OWNER_PID>(&v4, |table| addr_of!((*table).table).cast()),
            rows::<MIB_UDP6TABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID>(&v6, |table| addr_of!((*table).table).cast()),
        )
    };
    let v4_sockets = v4_rows
        .iter()
        .map(|row| udp_socket(ipv4(row.dwLocalAddr).to_string(), row.dwLocalPort, row.dwOwningPid));
    let v6_sockets = v6_rows.iter().map(|row| {
        udp_socket(address_text(IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr))), row.dwLocalPort, row.dwOwningPid)
    });

    Ok(v4_sockets.chain(v6_sockets).collect())
}

/// UDP has no connections: a bound socket is one that listens.
fn udp_socket(local_address: String, raw_port: u32, pid: u32) -> Socket {
    Socket {
        protocol: Protocol::Udp,
        state: SocketState::Listening,
        local_address,
        local_port: port(raw_port),
        remote_address: None,
        remote_port: None,
        pid,
    }
}

fn socket_state(raw: u32) -> SocketState {
    match i32::try_from(raw).unwrap_or_default() {
        MIB_TCP_STATE_LISTEN => SocketState::Listening,
        MIB_TCP_STATE_ESTAB => SocketState::Connected,
        MIB_TCP_STATE_FIN_WAIT1
        | MIB_TCP_STATE_FIN_WAIT2
        | MIB_TCP_STATE_CLOSE_WAIT
        | MIB_TCP_STATE_CLOSING
        | MIB_TCP_STATE_LAST_ACK
        | MIB_TCP_STATE_TIME_WAIT => SocketState::Closing,
        _ => SocketState::Unknown,
    }
}

/// The port sits in the low 16 bits, in network byte order.
fn port(raw: u32) -> u16 {
    u16::from_be((raw & 0xffff) as u16)
}

/// The address is in network byte order, so its bytes in memory are the address's bytes in order.
fn ipv4(raw: u32) -> Ipv4Addr {
    Ipv4Addr::from(raw.to_ne_bytes())
}

fn address_text(address: IpAddr) -> String {
    match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or_else(|| v6.to_string(), |v4| v4.to_string()),
        IpAddr::V4(v4) => v4.to_string(),
    }
}

/// Every running process's executable name and parent, by pid.
fn process_names() -> Result<HashMap<u32, (String, u32)>, String> {
    // SAFETY: plain values in, a handle or INVALID_HANDLE_VALUE out.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err("ports-unavailable".to_owned());
    }
    let snapshot = OwnedHandle(snapshot);
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut names = HashMap::new();

    // SAFETY: `entry.dwSize` is set, as both calls require, and the snapshot handle is open.
    let mut has_entry = unsafe { Process32FirstW(snapshot.0, &mut entry) } != 0;
    while has_entry {
        names.insert(entry.th32ProcessID, (wide_text(&entry.szExeFile), entry.th32ParentProcessID));
        // SAFETY: as above.
        has_entry = unsafe { Process32NextW(snapshot.0, &mut entry) } != 0;
    }
    Ok(names)
}

fn wide_text(wide: &[u16]) -> String {
    let end = wide.iter().position(|&unit| unit == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// What Windows tells without special rights; a system process keeps only its name.
fn process_info(pid: u32, name: &str, parent_pid: u32) -> ProcessInfo {
    let limited = OwnedHandle::open(PROCESS_QUERY_LIMITED_INFORMATION, pid);

    ProcessInfo {
        pid,
        name: name.to_owned(),
        parent_pid,
        path: limited.as_ref().and_then(image_path),
        memory_bytes: OwnedHandle::open(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, pid)
            .as_ref()
            .and_then(memory_bytes),
        started_ms: limited.as_ref().and_then(started_ms),
    }
}

fn image_path(process: &OwnedHandle) -> Option<String> {
    let mut buffer = vec![0u16; MAX_PATH_CHARS];
    let mut length = buffer.len() as u32;
    // SAFETY: `buffer` holds `length` units, and the handle has PROCESS_QUERY_LIMITED_INFORMATION.
    let is_read = unsafe { QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut length) };

    (is_read != 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
}

fn memory_bytes(process: &OwnedHandle) -> Option<u64> {
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS { cb: size, ..Default::default() };
    // SAFETY: `counters` is `size` bytes, and the handle has the query and read rights the call needs.
    let is_read = unsafe { K32GetProcessMemoryInfo(process.0, &mut counters, size) };

    (is_read != 0).then_some(counters.WorkingSetSize as u64)
}

fn started_ms(process: &OwnedHandle) -> Option<u64> {
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: four FILETIMEs to write, and the handle has PROCESS_QUERY_LIMITED_INFORMATION.
    let is_read = unsafe { GetProcessTimes(process.0, &mut created, &mut exited, &mut kernel, &mut user) };

    if is_read == 0 {
        return None;
    }
    unix_milliseconds(&created)
}

fn unix_milliseconds(time: &FILETIME) -> Option<u64> {
    let ticks = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    ticks.checked_sub(UNIX_EPOCH_TICKS).map(|since_epoch| since_epoch / TICKS_PER_MILLISECOND)
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, UdpSocket};
    use std::process::Command;

    use super::*;

    #[test]
    fn port_reads_network_byte_order() {
        assert_eq!(port(u32::from(5173u16.to_be())), 5173);
    }

    #[test]
    fn ipv4_keeps_the_bytes_in_order() {
        assert_eq!(ipv4(u32::from_ne_bytes([127, 0, 0, 1])), Ipv4Addr::LOCALHOST);
    }

    #[test]
    fn mapped_ipv6_reads_as_ipv4() {
        let mapped = IpAddr::V6(Ipv4Addr::new(10, 0, 0, 7).to_ipv6_mapped());

        assert_eq!(address_text(mapped), "10.0.0.7");
        assert_eq!(address_text(IpAddr::V6(Ipv6Addr::LOCALHOST)), "::1");
    }

    #[test]
    fn states_group_into_listening_connected_and_closing() {
        let as_raw = |state: i32| u32::try_from(state).unwrap();

        assert_eq!(socket_state(as_raw(MIB_TCP_STATE_LISTEN)), SocketState::Listening);
        assert_eq!(socket_state(as_raw(MIB_TCP_STATE_ESTAB)), SocketState::Connected);
        assert_eq!(socket_state(as_raw(MIB_TCP_STATE_TIME_WAIT)), SocketState::Closing);
        assert_eq!(socket_state(1), SocketState::Unknown);
    }

    #[test]
    fn file_time_converts_to_unix_milliseconds() {
        let ticks = UNIX_EPOCH_TICKS + 1_500 * TICKS_PER_MILLISECOND;
        let time = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };

        assert_eq!(unix_milliseconds(&time), Some(1_500));
        assert_eq!(unix_milliseconds(&FILETIME::default()), None);
    }

    #[test]
    fn snapshot_finds_this_test_listening_with_its_process() {
        let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let found = snapshot().unwrap();
        let mine = std::process::id();
        let has_socket = |protocol: Protocol, port: u16| {
            found.sockets.iter().any(|socket| {
                socket.protocol == protocol
                    && socket.local_port == port
                    && socket.pid == mine
                    && socket.state == SocketState::Listening
                    && socket.local_address == "127.0.0.1"
            })
        };

        assert!(has_socket(Protocol::Tcp, tcp.local_addr().unwrap().port()));
        assert!(has_socket(Protocol::Udp, udp.local_addr().unwrap().port()));
        let me = found.processes.iter().find(|process| process.pid == mine).unwrap();
        assert!(me.path.as_deref().is_some_and(|path| path.ends_with(".exe")));
        assert!(me.started_ms.is_some() && me.memory_bytes.is_some());
    }

    #[test]
    fn end_process_stops_a_child_and_refuses_system_and_itself() {
        let mut child = Command::new("ping").args(["-n", "30", "127.0.0.1"]).spawn().unwrap();

        end_process(child.id()).unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(TERMINATED_EXIT_CODE as i32));
        assert_eq!(end_process(4), Err("protected-process".to_owned()));
        assert_eq!(end_process(std::process::id()), Err("protected-process".to_owned()));
    }
}
