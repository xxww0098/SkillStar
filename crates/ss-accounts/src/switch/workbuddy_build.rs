//! WorkBuddy 客户端的主密钥从哪来：它自己程序里那份按版本打包的密钥包。
//!
//! 凭据保护（sym-v1）的每个信封都声明一个 keyId，对应一把 AES-256 主密钥。那把主密钥
//! 不是每台机器各自生成的，而是这一版客户端自带的：客户端启动时从 Electron Framework
//! 里取出一份密钥包（JSON：`{version, atRestSecretKey, atRestDeveloperPublicKey}`），再由
//! `atRestSecretKey` 这串文本的 SHA-256 推出主密钥。密钥包在程序里存成一段常量，取用时
//! 按一段固定的循环现场解出来。
//!
//! 这里做同一件事，只针对用户自己装的那一份程序（D-130）：
//!
//! * 按 Mach-O 的节区表找到可执行段，在其中按**指令的形状**找那段循环——五对
//!   `movz` / `movk` 立即数、成对的装载与存储、加减异或的先后次序。寄存器号和立即数都
//!   从指令里读，不写死任何一个版本的数。
//! * 循环前面的 `adrp` + `add` 指向密钥包，前面的 `cmp` 给出它的长度。
//! * 按读到的循环把密钥包解出来，必须是一份 `version` 为 1 的密钥包才算认出。
//!
//! 认不出（换了 CPU 架构、换了混淆方式、没有这一段）就如实报错，不猜、不试别的常量。
//! 仓库里不含任何版本的密钥，解出的主密钥只留在内存里。

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// 读主密钥途中的失败：程序文件读不了，或者认不出它的凭据保护。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum KeyError {
    #[error("读不了 WorkBuddy 的程序文件（{}）：{reason}", path.display())]
    Read { path: PathBuf, reason: String },
    #[error("认不出这一版 WorkBuddy 的凭据保护（{}）：{reason}", path.display())]
    Unrecognized { path: PathBuf, reason: String },
}

/// 客户端的主密钥，连同每个信封都声明的 keyId。
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct AtRestKey {
    key: [u8; 32],
    key_id: String,
}

impl std::fmt::Debug for AtRestKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AtRestKey")
            .field("key_id", &self.key_id)
            .field("key", &"<redacted>")
            .finish()
    }
}

impl AtRestKey {
    /// 与客户端一致的推导：AES 密钥是 `atRestSecretKey` 这串文本的 SHA-256，keyId 是
    /// 主密钥的 SHA-256 的前 8 个字节（16 个十六进制字符）。
    pub(crate) fn from_secret(secret: &str) -> Self {
        let key: [u8; 32] = Sha256::digest(secret.as_bytes()).into();
        let key_id = hex(&Sha256::digest(key)[..8]);
        Self { key, key_id }
    }

    /// 每个信封都声明的那个 keyId。
    pub(crate) fn key_id(&self) -> &str {
        &self.key_id
    }

    pub(crate) fn raw(&self) -> &[u8; 32] {
        &self.key
    }
}

/// 测试用：`read_key` 实际扫过几次程序文件，用来验证按文件戳缓存。
#[cfg(test)]
pub(crate) static SCANS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// 用户装的那份 Electron Framework 里，这一版客户端的主密钥。
pub(crate) fn read_key(framework: &Path) -> Result<AtRestKey, KeyError> {
    #[cfg(test)]
    SCANS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let explained = |fail: Fail| match fail {
        Fail::Io(reason) => KeyError::Read {
            path: framework.to_path_buf(),
            reason,
        },
        Fail::Unknown(reason) => KeyError::Unrecognized {
            path: framework.to_path_buf(),
            reason: reason.to_string(),
        },
    };
    let mut source =
        std::fs::File::open(framework).map_err(|error| explained(Fail::from(error)))?;
    key_in(&mut source, CHUNK).map_err(explained)
}

// ---------------------------------------------------------------------------
// 读取：先挑架构，再按节区表找可执行段
// ---------------------------------------------------------------------------

/// 解析中途的失败；补上程序路径才是给用户看的那一句。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Fail {
    Io(String),
    Unknown(&'static str),
}

impl From<std::io::Error> for Fail {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// 按偏移读一段字节：生产用文件，测试用内存里的镜像。
trait Source {
    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> std::io::Result<()>;
}

impl Source for std::fs::File {
    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> std::io::Result<()> {
        self.seek(SeekFrom::Start(offset))?;
        self.read_exact(out)
    }
}

impl Source for &[u8] {
    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> std::io::Result<()> {
        let start = usize::try_from(offset).map_err(|_| out_of_range())?;
        let end = start.checked_add(out.len()).ok_or_else(out_of_range)?;
        let Some(bytes) = self.get(start..end) else {
            return Err(out_of_range());
        };
        out.copy_from_slice(bytes);
        Ok(())
    }
}

fn out_of_range() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "offset outside the image")
}

/// Mach-O 的魔数与记录类型（按小端读出的值）。
const FAT_MAGIC: u32 = 0xcafe_babe;
const FAT_MAGIC_64: u32 = 0xcafe_babf;
const MACHO64_MAGIC: u32 = 0xfeed_facf;
const ARM64: u32 = 0x0100_000c;
const LC_SEGMENT_64: u32 = 0x19;
/// 可执行段的权限位（VM_PROT_EXECUTE）。
const PROT_EXECUTE: u32 = 0x4;
/// 节区表再大也用不着这么多；超过就是读错了地方。
const MAX_LOAD_COMMANDS: u32 = 4 << 20;
/// 扫描时每次读入的字节数：可执行段有一百多兆，分块读，不整个放进内存。
const CHUNK: usize = 4 << 20;
/// 那段循环连同循环外的准备一共的指令数。
const LOOP_WORDS: usize = 35;
/// 循环前面回看的指令数：找指向密钥包的 `adrp` + `add`，和给出长度的 `cmp`。
const LOOKBACK: usize = 64;

/// 映像里的一个节区：虚拟地址与文件偏移的对应。
struct Segment {
    vmaddr: u64,
    fileoff: u64,
    filesize: u64,
    executable: bool,
}

fn key_in(source: &mut impl Source, chunk: usize) -> Result<AtRestKey, Fail> {
    let base = arch_slice(source)?;
    let segments = segments(source, base)?;
    let executable: Vec<&Segment> = segments
        .iter()
        .filter(|segment| segment.executable && segment.filesize >= 4)
        .collect();
    // 没有标成可执行的节区（不合常理的映像）：全部节区都找一遍。
    let scanned: Vec<&Segment> = if executable.is_empty() {
        segments.iter().filter(|s| s.filesize >= 4).collect()
    } else {
        executable
    };
    let mut found = Vec::new();
    for segment in &scanned {
        found.extend(find_decoders(source, segment, chunk)?);
    }
    let [decoder] = found.as_slice() else {
        return Err(match found.as_slice() {
            [] => Fail::Unknown("程序里找不到解开密钥包的那段代码"),
            _ => Fail::Unknown("程序里不止一段解开密钥包的代码，分不清是哪一段"),
        });
    };
    let offset = file_offset_of(&segments, decoder.blob, decoder.blob_len as u64)
        .ok_or(Fail::Unknown("密钥包的位置不在程序文件里"))?;
    let mut blob = vec![0_u8; decoder.blob_len];
    source.read_at(offset, &mut blob)?;
    let plain = decrypt(&blob, &decoder.cipher);
    key_from_plaintext(&plain)
}

/// 通用二进制（fat）里取 arm64 那一片在文件里的起点；不是 fat 就是 0。
fn arch_slice(source: &mut impl Source) -> Result<u64, Fail> {
    let magic = u32_at(source, 0)?;
    let wide = match magic {
        value if value == FAT_MAGIC.swap_bytes() => false,
        value if value == FAT_MAGIC_64.swap_bytes() => true,
        _ => return Ok(0),
    };
    let count = u32_at(source, 4)?.swap_bytes();
    if count == 0 || count > 64 {
        return Err(Fail::Unknown("通用二进制（fat）的头读不懂"));
    }
    let entry = if wide { 32 } else { 20 };
    let mut first = None;
    for index in 0..count as u64 {
        let at = 8 + entry * index;
        let cpu = u32_at(source, at)?.swap_bytes();
        let offset = if wide {
            u64_at(source, at + 8)?
        } else {
            u32_at(source, at + 8)?.swap_bytes() as u64
        };
        // 只要 arm64 那一片；没有就退到第一片（里面找不到解码循环，照常认不出）。
        if cpu == ARM64 {
            return Ok(offset);
        }
        first.get_or_insert(offset);
    }
    Ok(first.unwrap_or(0))
}

fn segments(source: &mut impl Source, base: u64) -> Result<Vec<Segment>, Fail> {
    if u32_at(source, base)? != MACHO64_MAGIC {
        return Err(Fail::Unknown("程序文件不是 64 位的 Mach-O"));
    }
    let commands = u32_at(source, base + 16)?;
    let size = u32_at(source, base + 20)?;
    if size > MAX_LOAD_COMMANDS {
        return Err(Fail::Unknown("节区表的大小不合常理"));
    }
    let mut raw = vec![0_u8; size as usize];
    source.read_at(base + 32, &mut raw)?;
    let mut segments = Vec::new();
    let mut at = 0;
    for _ in 0..commands {
        let (Some(command), Some(size)) = (le_u32(&raw, at), le_u32(&raw, at + 4)) else {
            break;
        };
        let command_size = size as usize;
        if command_size < 8 || at + command_size > raw.len() {
            break;
        }
        if command == LC_SEGMENT_64 && command_size >= 72 {
            // 读不全的节区条目等于表到这儿就完了。
            let Some(segment) = segment_at(&raw, at, base) else {
                break;
            };
            segments.push(segment);
        }
        at += command_size;
    }
    if segments.is_empty() {
        return Err(Fail::Unknown("程序文件里没有节区表"));
    }
    Ok(segments)
}

/// 节区表里 `at` 处那条加载命令描述的节区（调用处已确认它是 64 位节区、长度够）。
fn segment_at(raw: &[u8], at: usize, base: u64) -> Option<Segment> {
    Some(Segment {
        vmaddr: le_u64(raw, at + 24)?,
        // 节区表里的偏移相对这一片架构的起点；换成整份文件里的偏移。
        fileoff: base + le_u64(raw, at + 40)?,
        filesize: le_u64(raw, at + 48)?,
        executable: le_u32(raw, at + 60)? & PROT_EXECUTE != 0,
    })
}

/// `raw[at..]` 开头的小端整数；越过 `raw` 的末尾时是 `None`。
fn le_u32(raw: &[u8], at: usize) -> Option<u32> {
    let bytes = raw.get(at..at + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn le_u64(raw: &[u8], at: usize) -> Option<u64> {
    let bytes = raw.get(at..at + 8)?;
    Some(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

fn file_offset_of(segments: &[Segment], address: u64, len: u64) -> Option<u64> {
    let end = address.checked_add(len)?;
    segments
        .iter()
        .find(|segment| segment.vmaddr <= address && end <= segment.vmaddr + segment.filesize)
        .map(|segment| segment.fileoff + (address - segment.vmaddr))
}

fn u32_at(source: &mut impl Source, at: u64) -> Result<u32, Fail> {
    let mut bytes = [0_u8; 4];
    source.read_at(at, &mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn u64_at(source: &mut impl Source, at: u64) -> Result<u64, Fail> {
    let mut bytes = [0_u8; 8];
    source.read_at(at, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

// ---------------------------------------------------------------------------
// 找那段循环：只认指令的形状，寄存器号与立即数从指令里读
// ---------------------------------------------------------------------------

/// 找到的一段解码循环。
struct Decoder {
    /// 密钥包的虚拟地址。
    blob: u64,
    blob_len: usize,
    cipher: Cipher,
}

/// 读出来的混淆参数：四个轮常量、每轮累加的步长、累加器的初值、轮数。
struct Cipher {
    key: [u32; 4],
    step: u32,
    sum: u32,
    rounds: u32,
}

fn find_decoders(
    source: &mut impl Source,
    segment: &Segment,
    chunk: usize,
) -> Result<Vec<Decoder>, Fail> {
    let end = segment.fileoff + segment.filesize;
    let mut offset = segment.fileoff;
    let mut carry: Vec<u32> = Vec::new();
    let mut found = Vec::new();
    while offset < end {
        let mut take = chunk.min((end - offset) as usize);
        take -= take % 4;
        if take == 0 {
            break;
        }
        let mut raw = vec![0_u8; take];
        source.read_at(offset, &mut raw)?;
        let mut words = Vec::with_capacity(carry.len() + raw.len() / 4);
        words.extend_from_slice(&carry);
        words.extend(
            raw.as_chunks::<4>()
                .0
                .iter()
                .map(|quad| u32::from_le_bytes(*quad)),
        );
        // 这一块第一条指令的地址（含上一块留下的尾巴）。
        let first = segment.vmaddr + (offset - segment.fileoff) - 4 * carry.len() as u64;
        // 上一块里已经看得完整的那些不再看，免得同一段循环数两次。
        let resume = (carry.len() + 1).saturating_sub(LOOP_WORDS);
        for index in resume..words.len().saturating_sub(LOOP_WORDS - 1) {
            let Some((register, _)) = movz32(words[index]) else {
                continue;
            };
            if movk_hi32(words[index + 1]).is_none_or(|(next, _)| next != register) {
                continue;
            }
            let from = index.saturating_sub(LOOKBACK);
            let pc = first + 4 * index as u64;
            if let Some(decoder) = decoder_at(&words[index..], &words[from..index], pc) {
                found.push(decoder);
            }
        }
        carry = words[words.len().saturating_sub(LOOKBACK)..].to_vec();
        offset += take as u64;
    }
    Ok(found)
}

/// `words[0]` 是第一对立即数里的 `movz`；`back` 是它前面的指令（由远及近），`pc` 是
/// `words[0]` 的地址。形状对不上就是 None。
fn decoder_at(words: &[u32], back: &[u32], pc: u64) -> Option<Decoder> {
    // 常量：四个轮常量与每轮累加的步长，各由一对 movz / movk 装进一个寄存器。
    let mut registers = [0_u8; 5];
    let mut constants = [0_u32; 5];
    for slot in 0..5 {
        let (low_register, low) = movz32(words[2 * slot])?;
        let (high_register, high) = movk_hi32(words[2 * slot + 1])?;
        if low_register != high_register {
            return None;
        }
        registers[slot] = low_register;
        constants[slot] = low | high;
    }
    let constant = |register: u8| -> Option<u32> {
        registers
            .iter()
            .zip(constants)
            .find(|(seen, _)| **seen == register)
            .map(|(_, value)| value)
    };

    // 循环外：剩余字节数、缓冲区指针、一次取两个 32 位字、累加器初值、轮数。
    let (remaining, _) = mov64(words[10])?;
    let (pointer, _) = mov64(words[11])?;
    let (v0, v1, base) = ldp32(words[12])?;
    if base != pointer {
        return None;
    }
    let (sum, sum_low) = movz32(words[13])?;
    let (sum_high, sum_high_bits) = movk_hi32(words[14])?;
    if sum != sum_high {
        return None;
    }
    let (rounds_register, rounds) = movz32(words[15])?;
    if rounds == 0 || rounds > 64 {
        return None;
    }

    // 循环体（19 条）：两个临时寄存器交替，先后次序固定；末尾四条写回、减八、比七、跳回。
    let body = &words[16..35];
    let (t1, k0, value, shift) = reg_op(body[0], ADD)?;
    if shift != Shift::Lsl4 || value != v0 {
        return None;
    }
    let (t2, left, right, shift) = reg_op(body[1], ADD)?;
    if shift != Shift::None || !either(left, right, v0, sum) {
        return None;
    }
    let mixes = |word: u32, into: u8| -> bool {
        matches!(reg_op(word, EOR), Some((rd, x, y, Shift::None)) if rd == into && either(x, y, t1, t2))
    };
    // `add wd, wn, wv, shift`：核对形状，交出另一个操作数 wn（它装的是常量）。
    let adds = |word: u32, into: u8, value: u8, shift: Shift| -> Option<u8> {
        let (rd, rn, rm, seen) = reg_op(word, ADD)?;
        (rd == into && rm == value && seen == shift).then_some(rn)
    };
    if !mixes(body[2], t1) {
        return None;
    }
    let k1 = adds(body[3], t2, v0, Shift::Lsr5)?;
    if !mixes(body[4], t1) {
        return None;
    }
    if reg_op(body[5], SUB) != Some((v1, v1, t1, Shift::None)) {
        return None;
    }
    let (rd, left, right, shift) = reg_op(body[6], ADD)?;
    if shift != Shift::None || rd != t1 || !either(left, right, sum, v1) {
        return None;
    }
    let k2 = adds(body[7], t2, v1, Shift::Lsl4)?;
    if !mixes(body[8], t1) {
        return None;
    }
    let k3 = adds(body[9], t2, v1, Shift::Lsr5)?;
    if !mixes(body[10], t1) {
        return None;
    }
    if reg_op(body[11], SUB) != Some((v0, v0, t1, Shift::None)) {
        return None;
    }
    let (rd, rn, step_register, shift) = reg_op(body[12], ADD)?;
    if shift != Shift::None || (rd, rn) != (sum, sum) {
        return None;
    }
    if subs1_32(body[13]) != Some((rounds_register, rounds_register)) {
        return None;
    }
    // 减完这一轮的计数就回到循环体开头。
    if branch_target(body[14], pc + 4 * 30, CONDITION_NE) != Some(pc + 4 * 16) {
        return None;
    }
    // 收尾：把解完的两个字写回去，剩余字节数减 8，还多于 7 就再取下一对。
    if stp32_post8(body[15]) != Some((v0, v1, pointer)) {
        return None;
    }
    if sub8_64(body[16]) != Some((remaining, remaining)) {
        return None;
    }
    if cmp_imm64(body[17]) != Some((remaining, 7)) {
        return None;
    }
    if branch_target(body[18], pc + 4 * 34, CONDITION_HI) != Some(pc + 4 * 12) {
        return None;
    }

    let [Some(a), Some(b), Some(c), Some(d)] = [k0, k1, k2, k3].map(constant) else {
        return None;
    };
    Some(Decoder {
        blob: blob_address(back, pc)?,
        blob_len: blob_length(back)?,
        cipher: Cipher {
            key: [a, b, c, d],
            step: constant(step_register)?,
            sum: sum_low | sum_high_bits,
            rounds,
        },
    })
}

const ADD: u32 = 0x0b00_0000;
const EOR: u32 = 0x4a00_0000;
const SUB: u32 = 0x4b00_0000;
const CONDITION_NE: u8 = 1;
const CONDITION_HI: u8 = 8;

/// 寄存器运算里的移位：这一段代码只用到不移位、逻辑左移四位、逻辑右移五位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shift {
    None,
    Lsl4,
    Lsr5,
}

fn either(a: u8, b: u8, x: u8, y: u8) -> bool {
    (a == x && b == y) || (a == y && b == x)
}

/// 32 位寄存器运算（add / eor / sub 的操作码在高 8 位）：只能是不移位、逻辑左移四位或
/// 逻辑右移五位。第 21 位（N）必须是 0，第 22 位是逻辑右移的标志。
fn reg_op(word: u32, opcode: u32) -> Option<(u8, u8, u8, Shift)> {
    if word & 0xff80_0000 != opcode || word & 0x0020_0000 != 0 {
        return None;
    }
    let shift = match (word & 0x0040_0000 != 0, imm6(word)) {
        (false, 0) => Shift::None,
        (false, 4) => Shift::Lsl4,
        (true, 5) => Shift::Lsr5,
        _ => return None,
    };
    Some((rd(word), rn(word), rm(word), shift))
}

fn rd(word: u32) -> u8 {
    (word & 31) as u8
}

fn rn(word: u32) -> u8 {
    ((word >> 5) & 31) as u8
}

fn rm(word: u32) -> u8 {
    ((word >> 16) & 31) as u8
}

fn rt2(word: u32) -> u8 {
    ((word >> 10) & 31) as u8
}

fn imm6(word: u32) -> u8 {
    ((word >> 10) & 63) as u8
}

fn imm7(word: u32) -> u8 {
    ((word >> 15) & 0x7f) as u8
}

fn imm12(word: u32) -> u16 {
    ((word >> 10) & 0xfff) as u16
}

fn imm16(word: u32) -> u32 {
    (word >> 5) & 0xffff
}

/// `movz wd, #imm16`（不移位；第 21、22 位的移位量必须是 0）。
fn movz32(word: u32) -> Option<(u8, u32)> {
    (word & 0xffe0_0000 == 0x5280_0000).then(|| (rd(word), imm16(word)))
}

/// `movk wd, #imm16, lsl #16`。
fn movk_hi32(word: u32) -> Option<(u8, u32)> {
    (word & 0xffe0_0000 == 0x72a0_0000).then(|| (rd(word), imm16(word) << 16))
}

/// `mov xd, xm`。
fn mov64(word: u32) -> Option<(u8, u8)> {
    (word & 0xffe0_ffe0 == 0xaa00_03e0).then(|| (rd(word), rm(word)))
}

/// `ldp wt, wt2, [xn]`。
fn ldp32(word: u32) -> Option<(u8, u8, u8)> {
    (word & 0xffc0_0000 == 0x2940_0000 && imm7(word) == 0)
        .then(|| (rd(word), rt2(word), rn(word)))
}

/// `stp wt, wt2, [xn], #8`。
fn stp32_post8(word: u32) -> Option<(u8, u8, u8)> {
    (word & 0xffc0_0000 == 0x2880_0000 && imm7(word) == 2)
        .then(|| (rd(word), rt2(word), rn(word)))
}

/// `subs wd, wn, #1`。
fn subs1_32(word: u32) -> Option<(u8, u8)> {
    (word & 0xff80_0000 == 0x7100_0000 && imm12(word) == 1).then(|| (rd(word), rn(word)))
}

/// `sub xd, xn, #8`。
fn sub8_64(word: u32) -> Option<(u8, u8)> {
    (word & 0xff80_0000 == 0xd100_0000 && imm12(word) == 8).then(|| (rd(word), rn(word)))
}

/// `cmp xn, #imm12`。
fn cmp_imm64(word: u32) -> Option<(u8, u16)> {
    (word & 0xff80_001f == 0xf100_001f).then(|| (rn(word), imm12(word)))
}

/// `add xd, xn, #imm12`。
fn add_imm64(word: u32) -> Option<(u8, u8, u16)> {
    (word & 0xffc0_0000 == 0x9100_0000).then(|| (rd(word), rn(word), imm12(word)))
}

/// `adrp xd, page`：寄存器与它算出的页地址。
fn adrp(word: u32, pc: u64) -> Option<(u8, u64)> {
    if word & 0x9f00_0000 != 0x9000_0000 {
        return None;
    }
    let immlo = ((word >> 29) & 3) as i64;
    let immhi = ((word >> 5) & 0x7ffff) as i64;
    let immhi = if immhi & 0x40000 != 0 {
        immhi - 0x80000
    } else {
        immhi
    };
    let page = (pc & !0xfff) as i64 + (((immhi << 2) | immlo) << 12);
    Some((rd(word), page as u64))
}

/// 条件分支的目标地址；不是这个条件的分支是 None。
fn branch_target(word: u32, pc: u64, condition: u8) -> Option<u64> {
    if word & 0xff00_0010 != 0x5400_0000 || word & 0xf != u32::from(condition) {
        return None;
    }
    let imm19 = ((word >> 5) & 0x7ffff) as i64;
    let imm19 = if imm19 & 0x40000 != 0 {
        imm19 - 0x80000
    } else {
        imm19
    };
    Some((pc as i64 + 4 * imm19) as u64)
}

/// 密钥包的地址：循环前面最近的一对 `adrp xd` + `add xd, xd, #偏移`。
fn blob_address(back: &[u32], pc: u64) -> Option<u64> {
    for index in (0..back.len()).rev() {
        let address = pc - 4 * (back.len() - index) as u64;
        let Some((register, page)) = adrp(back[index], address) else {
            continue;
        };
        for follower in &back[index + 1..(index + 4).min(back.len())] {
            let Some((rd, rn, offset)) = add_imm64(*follower) else {
                continue;
            };
            if rd == register && rn == register {
                return Some(page + offset as u64);
            }
        }
    }
    None
}

/// 密钥包的长度：循环前面最近的一个 8 的倍数、不小于 64 字节的 `cmp xn, #imm`。
fn blob_length(back: &[u32]) -> Option<usize> {
    back.iter().rev().find_map(|word| {
        let (_, bound) = cmp_imm64(*word)?;
        (bound.is_multiple_of(8) && bound >= 64).then_some(bound as usize)
    })
}

// ---------------------------------------------------------------------------
// 解开密钥包
// ---------------------------------------------------------------------------

/// 按读到的循环原样解开：每 8 个字节一组、两个小端 32 位字，逐轮交替相减。
fn decrypt(blob: &[u8], cipher: &Cipher) -> Vec<u8> {
    let mut plain = blob.to_vec();
    for block in plain.as_chunks_mut::<8>().0 {
        let mut a = u32::from_le_bytes([block[0], block[1], block[2], block[3]]);
        let mut b = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
        let mut sum = cipher.sum;
        for _ in 0..cipher.rounds {
            b = b.wrapping_sub(mix(a, sum, cipher.key[0], cipher.key[1]));
            a = a.wrapping_sub(mix(b, sum, cipher.key[2], cipher.key[3]));
            sum = sum.wrapping_add(cipher.step);
        }
        block[..4].copy_from_slice(&a.to_le_bytes());
        block[4..].copy_from_slice(&b.to_le_bytes());
    }
    plain
}

fn mix(value: u32, sum: u32, key0: u32, key1: u32) -> u32 {
    key0.wrapping_add(value << 4) ^ value.wrapping_add(sum) ^ key1.wrapping_add(value >> 5)
}

/// 解出来的必须是一份 `version` 为 1、带着 `atRestSecretKey` 的密钥包。
fn key_from_plaintext(plain: &[u8]) -> Result<AtRestKey, Fail> {
    // 不足 8 字节的那一截补的是零。
    let end = plain
        .iter()
        .rposition(|byte| *byte != 0)
        .map_or(0, |position| position + 1);
    let bundle: serde_json::Value = serde_json::from_slice(&plain[..end])
        .map_err(|_| Fail::Unknown("解出来的密钥包不是 JSON"))?;
    let fields = bundle
        .as_object()
        .ok_or(Fail::Unknown("解出来的密钥包不是一个对象"))?;
    if fields.get("version").and_then(serde_json::Value::as_u64) != Some(1) {
        return Err(Fail::Unknown("密钥包的版本不是 1"));
    }
    let secret = fields
        .get("atRestSecretKey")
        .and_then(serde_json::Value::as_str)
        .filter(|secret| !secret.is_empty() && secret.len() <= 512)
        .ok_or(Fail::Unknown("密钥包里没有 atRestSecretKey"))?;
    Ok(AtRestKey::from_secret(secret))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
#[path = "workbuddy_build_tests.rs"]
mod tests;
