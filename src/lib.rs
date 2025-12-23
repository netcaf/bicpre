//! bicpre - 纯 syscall 实现，无 glibc 依赖
//!
//! 编译: cargo build --release
//! 检查: readelf -d target/release/libbicpre.so | grep NEEDED
//!       (应该没有任何输出)

#![no_std]

use core::arch::asm;

// ============================================================================
// 常量定义
// ============================================================================

const TARGET_FSTYPE: &[u8] = b"bic_ecryptfs";
const CONFIG_PATH: &[u8] = b"/etc/bicpre/commands.conf\0";
const PROC_MOUNTS: &[u8] = b"/proc/mounts\0";
const PROC_SELF_COMM: &[u8] = b"/proc/self/comm\0";

const EXCLUDES: &[&[u8]] = &[b"/qdoc/conf"];

const DEFAULT_COMMANDS: &[&[u8]] = &[
    b"vi", b"vim", b"cat", b"less", b"nano", b"more",
    b"head", b"tail", b"view", b"grep", b"awk", b"sed",
];

// Syscall numbers (x86_64)
#[cfg(target_arch = "x86_64")]
mod nr {
    pub const READ: usize = 0;
    pub const OPEN: usize = 2;
    pub const CLOSE: usize = 3;
    pub const UNSHARE: usize = 272;
    pub const MOUNT: usize = 165;
    pub const UMOUNT2: usize = 166;
}

// Syscall numbers (aarch64)
#[cfg(target_arch = "aarch64")]
mod nr {
    pub const READ: usize = 63;
    pub const OPENAT: usize = 56;
    pub const CLOSE: usize = 57;
    pub const UNSHARE: usize = 97;
    pub const MOUNT: usize = 40;
    pub const UMOUNT2: usize = 39;
}

// Flags
const O_RDONLY: usize = 0;
const CLONE_NEWNS: usize = 0x00020000;
const MS_REC: usize = 0x4000;
const MS_PRIVATE: usize = 0x40000;
const MNT_DETACH: usize = 2;
#[cfg(target_arch = "aarch64")]
const AT_FDCWD: isize = -100;

// ============================================================================
// 构造函数
// ============================================================================

#[used]
#[link_section = ".init_array"]
static INIT: extern "C" fn() = init;

extern "C" fn init() {
    bicpre_init();
}

fn bicpre_init() {
    let mut comm_buf = [0u8; 64];
    let len = read_file(PROC_SELF_COMM, &mut comm_buf);
    if len <= 0 {
        return;
    }

    // 去掉换行符
    let name_len = (0..len as usize)
        .find(|&i| comm_buf[i] == b'\n' || comm_buf[i] == 0)
        .unwrap_or(len as usize);

    let prog_name = &comm_buf[..name_len];

    if should_intercept(prog_name) {
        setup_namespace();
    }
}

// ============================================================================
// Syscall 封装 (x86_64)
// ============================================================================

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn syscall1(nr: usize, a1: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack)
    );
    ret
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn syscall2(nr: usize, a1: usize, a2: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack)
    );
    ret
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn syscall3(nr: usize, a1: usize, a2: usize, a3: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack)
    );
    ret
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn syscall5(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        in("r10") a4,
        in("r8") a5,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack)
    );
    ret
}

// ============================================================================
// Syscall 封装 (aarch64)
// ============================================================================

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn syscall1(nr: usize, a1: usize) -> isize {
    let ret: isize;
    asm!(
        "svc 0",
        inlateout("x8") nr => _,
        inlateout("x0") a1 => ret,
        options(nostack)
    );
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn syscall2(nr: usize, a1: usize, a2: usize) -> isize {
    let ret: isize;
    asm!(
        "svc 0",
        inlateout("x8") nr => _,
        inlateout("x0") a1 => ret,
        in("x1") a2,
        options(nostack)
    );
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn syscall3(nr: usize, a1: usize, a2: usize, a3: usize) -> isize {
    let ret: isize;
    asm!(
        "svc 0",
        inlateout("x8") nr => _,
        inlateout("x0") a1 => ret,
        in("x1") a2,
        in("x2") a3,
        options(nostack)
    );
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn syscall4(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize) -> isize {
    let ret: isize;
    asm!(
        "svc 0",
        inlateout("x8") nr => _,
        inlateout("x0") a1 => ret,
        in("x1") a2,
        in("x2") a3,
        in("x3") a4,
        options(nostack)
    );
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn syscall5(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize) -> isize {
    let ret: isize;
    asm!(
        "svc 0",
        inlateout("x8") nr => _,
        inlateout("x0") a1 => ret,
        in("x1") a2,
        in("x2") a3,
        in("x3") a4,
        in("x4") a5,
        options(nostack)
    );
    ret
}

// ============================================================================
// 文件操作
// ============================================================================

#[cfg(target_arch = "x86_64")]
fn sys_open(path: &[u8], flags: usize) -> isize {
    unsafe { syscall2(nr::OPEN, path.as_ptr() as usize, flags) }
}

#[cfg(target_arch = "aarch64")]
fn sys_open(path: &[u8], flags: usize) -> isize {
    unsafe { syscall4(nr::OPENAT, AT_FDCWD as usize, path.as_ptr() as usize, flags, 0) }
}

fn sys_read(fd: isize, buf: &mut [u8]) -> isize {
    unsafe { syscall3(nr::READ, fd as usize, buf.as_mut_ptr() as usize, buf.len()) }
}

fn sys_close(fd: isize) {
    unsafe { syscall1(nr::CLOSE, fd as usize) };
}

fn read_file(path: &[u8], buf: &mut [u8]) -> isize {
    let fd = sys_open(path, O_RDONLY);
    if fd < 0 {
        return -1;
    }
    let n = sys_read(fd, buf);
    sys_close(fd);
    n
}

// ============================================================================
// 字符串工具
// ============================================================================

fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

fn starts_with(haystack: &[u8], needle: &[u8]) -> bool {
    if haystack.len() < needle.len() {
        return false;
    }
    bytes_eq(&haystack[..needle.len()], needle)
}

fn trim(s: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = s.len();
    while start < end && (s[start] == b' ' || s[start] == b'\t' || s[start] == b'\r') {
        start += 1;
    }
    while end > start && (s[end - 1] == b' ' || s[end - 1] == b'\t' || s[end - 1] == b'\r') {
        end -= 1;
    }
    &s[start..end]
}

// ============================================================================
// 命令检查
// ============================================================================

fn should_intercept(prog_name: &[u8]) -> bool {
    let mut config_buf = [0u8; 2048];
    let len = read_file(CONFIG_PATH, &mut config_buf);

    if len > 0 {
        // 解析配置文件
        let data = &config_buf[..len as usize];
        let mut start = 0;
        let mut i = 0;

        while i <= data.len() {
            if i == data.len() || data[i] == b'\n' {
                if start < i {
                    let line = &data[start..i];
                    let trimmed = trim(line);
                    if !trimmed.is_empty() && trimmed[0] != b'#' {
                        if bytes_eq(prog_name, trimmed) {
                            return true;
                        }
                    }
                }
                start = i + 1;
            }
            i += 1;
        }
        false
    } else {
        // 使用默认命令
        let mut i = 0;
        while i < DEFAULT_COMMANDS.len() {
            if bytes_eq(prog_name, DEFAULT_COMMANDS[i]) {
                return true;
            }
            i += 1;
        }
        false
    }
}

// ============================================================================
// 挂载点处理
// ============================================================================

fn is_excluded(mount_point: &[u8]) -> bool {
    let mut i = 0;
    while i < EXCLUDES.len() {
        let ex = EXCLUDES[i];
        if bytes_eq(mount_point, ex) {
            return true;
        }
        if mount_point.len() > ex.len() + 1
            && starts_with(mount_point, ex)
            && mount_point[ex.len()] == b'/'
        {
            return true;
        }
        i += 1;
    }
    false
}

fn setup_namespace() -> bool {
    // 1. unshare(CLONE_NEWNS)
    let ret = unsafe { syscall1(nr::UNSHARE, CLONE_NEWNS) };
    if ret < 0 {
        return false;
    }

    // 2. mount("/", MS_REC | MS_PRIVATE)
    static ROOT: &[u8] = b"/\0";
    unsafe {
        syscall5(
            nr::MOUNT,
            0,
            ROOT.as_ptr() as usize,
            0,
            MS_REC | MS_PRIVATE,
            0,
        );
    }

    // 3. 读取并解析 /proc/mounts
    let mut mounts_buf = [0u8; 8192];
    let len = read_file(PROC_MOUNTS, &mut mounts_buf);
    if len <= 0 {
        return true;
    }

    // 收集需要 umount 的路径（最多 32 个）
    let mut to_umount: [([u8; 256], usize); 32] = [([0u8; 256], 0); 32];
    let mut count = 0;

    let data = &mounts_buf[..len as usize];
    let mut start = 0;
    let mut i = 0;

    while i <= data.len() {
        if i == data.len() || data[i] == b'\n' {
            if start < i && count < 32 {
                let line = &data[start..i];
                if let Some((mp, fstype)) = parse_mount_line(line) {
                    if bytes_eq(fstype, TARGET_FSTYPE) && !is_excluded(mp) {
                        let mp_len = if mp.len() < 255 { mp.len() } else { 255 };
                        let mut j = 0;
                        while j < mp_len {
                            to_umount[count].0[j] = mp[j];
                            j += 1;
                        }
                        to_umount[count].0[mp_len] = 0;
                        to_umount[count].1 = mp_len;
                        count += 1;
                    }
                }
            }
            start = i + 1;
        }
        i += 1;
    }

    // 按路径长度降序排序（子目录优先）
    let mut i = 0;
    while i < count {
        let mut j = i + 1;
        while j < count {
            if to_umount[j].1 > to_umount[i].1 {
                let tmp = to_umount[i];
                to_umount[i] = to_umount[j];
                to_umount[j] = tmp;
            }
            j += 1;
        }
        i += 1;
    }

    // 执行 umount
    let mut i = 0;
    while i < count {
        unsafe {
            syscall2(nr::UMOUNT2, to_umount[i].0.as_ptr() as usize, MNT_DETACH);
        }
        i += 1;
    }

    true
}

fn parse_mount_line(line: &[u8]) -> Option<(&[u8], &[u8])> {
    // 格式: device mountpoint fstype options ...
    let mut fields_start = [0usize; 4];
    let mut fields_len = [0usize; 4];
    let mut field_count = 0;
    let mut in_field = false;
    let mut field_start = 0;
    let mut i = 0;

    while i <= line.len() && field_count < 4 {
        let is_space = i == line.len() || line[i] == b' ' || line[i] == b'\t';
        if !in_field && !is_space {
            in_field = true;
            field_start = i;
        } else if in_field && is_space {
            fields_start[field_count] = field_start;
            fields_len[field_count] = i - field_start;
            field_count += 1;
            in_field = false;
        }
        i += 1;
    }

    if field_count >= 3 {
        let mp = &line[fields_start[1]..fields_start[1] + fields_len[1]];
        let fstype = &line[fields_start[2]..fields_start[2] + fields_len[2]];
        Some((mp, fstype))
    } else {
        None
    }
}

// ============================================================================
// panic handler (no_std 必需)
// ============================================================================

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}