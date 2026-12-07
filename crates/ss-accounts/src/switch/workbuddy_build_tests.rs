//! 主密钥读取的测试：映像在内存里现造。循环的寄存器分配照客户端那一段，常量是编的；
//! 仓库里不出现任何版本的密钥或混淆常量。

use std::path::Path;

use super::{
    ADD, CHUNK, EOR, SUB, AtRestKey, Shift, adrp, add_imm64, branch_target, cmp_imm64,
    find_decoders, key_in, ldp32, mix, mov64, movk_hi32, movz32, read_key, reg_op, segments,
    stp32_post8, sub8_64, subs1_32,
};

/// 一段解码循环的寄存器分配。
#[derive(Debug, Clone, Copy)]
struct Shape {
    /// 装五个常量的寄存器：四个轮常量，和每轮累加的步长。
    constants: [u8; 5],
    values: [u32; 5],
    /// 累加器与它的初值；计轮数的寄存器与轮数。
    sum: u8,
    sum_start: u32,
    rounds: u8,
    round_count: u16,
    /// 一次取出的两个 32 位字，和交替用的两个临时寄存器。
    v0: u8,
    v1: u8,
    t1: u8,
    t2: u8,
    /// 剩余字节数、缓冲区指针，和它们各自从哪个寄存器来（装长度的那份在循环外）。
    remaining: u8,
    pointer: u8,
    length: u8,
    buffer: u8,
}

/// 寄存器分配与客户端 5.12.3（arm64）那一段相同，常量是编的。
const CLIENT_SHAPE: Shape = Shape {
    constants: [8, 9, 10, 11, 12],
    values: [0x1111_2222, 0x3333_4444, 0x5555_6666, 0x7777_8888, 0x9999_aaaa],
    sum: 17,
    sum_start: 0xbbbb_cccc,
    rounds: 0,
    round_count: 18,
    v0: 15,
    v1: 16,
    t1: 1,
    t2: 2,
    remaining: 13,
    pointer: 14,
    length: 22,
    buffer: 19,
};

/// 测试用的密钥包口令；真实客户端的口令不进仓库。
const SECRET: &str = "test-only secret 0123456789abcdef0123456789abcdef";
const NOP: u32 = 0xd503_201f;
const CODE_AT: u64 = 0x1000;
const BLOB_AT: u64 = 0x4010;

// ---------------------------------------------------------------------------
// 现造指令
// ---------------------------------------------------------------------------

fn enc_movz(rd: u8, imm: u16) -> u32 {
    0x5280_0000 | ((imm as u32) << 5) | rd as u32
}

fn enc_movk(rd: u8, imm: u16) -> u32 {
    0x72a0_0000 | ((imm as u32) << 5) | rd as u32
}

fn enc_mov64(rd: u8, rm: u8) -> u32 {
    0xaa00_03e0 | ((rm as u32) << 16) | rd as u32
}

fn enc_ldp(rt: u8, rt2: u8, rn: u8) -> u32 {
    0x2940_0000 | ((rt2 as u32) << 10) | ((rn as u32) << 5) | rt as u32
}

fn enc_stp_post8(rt: u8, rt2: u8, rn: u8) -> u32 {
    0x2880_0000 | (2 << 15) | ((rt2 as u32) << 10) | ((rn as u32) << 5) | rt as u32
}

/// 寄存器运算：`opcode wd, wn, wm{, lsl #imm | lsr #imm}`。
fn op(opcode: u32, rd: u8, rn: u8, rm: u8, lsr: bool, imm6: u8) -> u32 {
    opcode
        | (u32::from(lsr) << 22)
        | ((imm6 as u32) << 10)
        | ((rm as u32) << 16)
        | ((rn as u32) << 5)
        | rd as u32
}

fn enc_subs_imm(rd: u8, rn: u8, imm: u16) -> u32 {
    0x7100_0000 | ((imm as u32) << 10) | ((rn as u32) << 5) | rd as u32
}

fn enc_sub_imm64(rd: u8, rn: u8, imm: u16) -> u32 {
    0xd100_0000 | ((imm as u32) << 10) | ((rn as u32) << 5) | rd as u32
}

fn enc_cmp(rn: u8, imm: u16) -> u32 {
    0xf100_001f | ((imm as u32) << 10) | ((rn as u32) << 5)
}

fn enc_add_imm64(rd: u8, rn: u8, imm: u16) -> u32 {
    0x9100_0000 | ((imm as u32) << 10) | ((rn as u32) << 5) | rd as u32
}

fn enc_branch(condition: u8, offset: i64) -> u32 {
    0x5400_0000 | (((offset as u32) & 0x7ffff) << 5) | condition as u32
}

fn enc_adrp(rd: u8, pc: u64, page: u64) -> u32 {
    let pages = (page >> 12) as i64 - (pc >> 12) as i64;
    0x9000_0000
        | (((pages & 3) as u32) << 29)
        | ((((pages >> 2) as u32) & 0x7ffff) << 5)
        | rd as u32
}

/// 那段循环本身：35 条，从第一对立即数起。
fn loop_words(shape: &Shape) -> Vec<u32> {
    let [k0, k1, k2, k3, k4] = shape.constants;
    let (t1, t2, v0, v1, sum, rounds) = (
        shape.t1,
        shape.t2,
        shape.v0,
        shape.v1,
        shape.sum,
        shape.rounds,
    );
    let mut words = Vec::new();
    for (register, value) in shape.constants.iter().zip(shape.values) {
        words.push(enc_movz(*register, (value & 0xffff) as u16));
        words.push(enc_movk(*register, (value >> 16) as u16));
    }
    words.extend([
        enc_mov64(shape.remaining, shape.length),
        enc_mov64(shape.pointer, shape.buffer),
        enc_ldp(v0, v1, shape.pointer),
        enc_movz(sum, (shape.sum_start & 0xffff) as u16),
        enc_movk(sum, (shape.sum_start >> 16) as u16),
        enc_movz(rounds, shape.round_count),
        op(ADD, t1, k0, v0, false, 4),
        op(ADD, t2, v0, sum, false, 0),
        op(EOR, t1, t1, t2, false, 0),
        op(ADD, t2, k1, v0, true, 5),
        op(EOR, t1, t1, t2, false, 0),
        op(SUB, v1, v1, t1, false, 0),
        op(ADD, t1, sum, v1, false, 0),
        op(ADD, t2, k2, v1, false, 4),
        // 客户端这一条两个操作数是反着写的：`eor w1, w2, w1`。
        op(EOR, t1, t2, t1, false, 0),
        op(ADD, t2, k3, v1, true, 5),
        op(EOR, t1, t1, t2, false, 0),
        op(SUB, v0, v0, t1, false, 0),
        op(ADD, sum, sum, k4, false, 0),
        enc_subs_imm(rounds, rounds, 1),
        enc_branch(1, -14),
        enc_stp_post8(v0, v1, shape.pointer),
        enc_sub_imm64(shape.remaining, shape.remaining, 8),
        enc_cmp(shape.remaining, 7),
        enc_branch(8, -22),
    ]);
    words
}

/// 循环前面的那串：`adrp` + `add` 指向密钥包，`cmp` 给出它的长度。
fn prefix_words(shape: &Shape, blob_len: usize) -> Vec<u32> {
    vec![
        enc_movz(0, blob_len as u16),
        NOP,
        enc_mov64(shape.buffer, 0),
        enc_adrp(8, CODE_AT + 4 * 3, BLOB_AT),
        enc_add_imm64(8, 8, (BLOB_AT & 0xfff) as u16),
        NOP,
        NOP,
        enc_cmp(shape.length, blob_len as u16),
        NOP,
        NOP,
        enc_mov64(shape.remaining, shape.length),
        enc_cmp(shape.length, 8),
        enc_branch(0, 20),
    ]
}

/// 与客户端同一个混淆的逆运算：把一份明文封成密钥包那段常量（不足八字节补零）。
fn seal_bundle(plain: &[u8], shape: &Shape) -> Vec<u8> {
    let [k0, k1, k2, k3, step] = shape.values;
    let mut sealed = plain.to_vec();
    sealed.resize(sealed.len().div_ceil(8) * 8, 0);
    let mut sums = Vec::new();
    let mut sum = shape.sum_start;
    for _ in 0..shape.round_count {
        sums.push(sum);
        sum = sum.wrapping_add(step);
    }
    for block in sealed.as_chunks_mut::<8>().0 {
        let word = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().expect("four bytes"));
        let mut a = word(&block[..4]);
        let mut b = word(&block[4..]);
        for sum in sums.iter().rev() {
            a = a.wrapping_add(mix(b, *sum, k2, k3));
            b = b.wrapping_add(mix(a, *sum, k0, k1));
        }
        block[..4].copy_from_slice(&a.to_le_bytes());
        block[4..].copy_from_slice(&b.to_le_bytes());
    }
    sealed
}

fn bundle(version: u32, secret: &str) -> Vec<u8> {
    format!(r#"{{"version":{version},"atRestSecretKey":"{secret}","atRestDeveloperPublicKey":{{"alg":"RSA-OAEP-256"}}}}"#).into_bytes()
}

/// 一份最小的 arm64 可执行映像：一个 `__TEXT` 节区，虚拟地址就是文件偏移。
fn macho(words: &[u32], blob: &[u8]) -> Vec<u8> {
    let total = (BLOB_AT as usize + blob.len() + 0xfff) & !0xfff;
    let mut image = vec![0_u8; total];
    let mut put = |at: usize, bytes: &[u8]| image[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, &0xfeedfacf_u32.to_le_bytes());
    put(4, &0x0100_000c_u32.to_le_bytes());
    put(12, &2_u32.to_le_bytes());
    put(16, &1_u32.to_le_bytes());
    put(20, &72_u32.to_le_bytes());
    put(32, &0x19_u32.to_le_bytes());
    put(36, &72_u32.to_le_bytes());
    put(40, b"__TEXT\0\0\0\0\0\0\0\0\0\0");
    put(56, &0_u64.to_le_bytes());
    put(64, &(total as u64).to_le_bytes());
    put(72, &0_u64.to_le_bytes());
    put(80, &(total as u64).to_le_bytes());
    put(88, &5_u32.to_le_bytes());
    put(92, &5_u32.to_le_bytes());
    for (index, word) in words.iter().enumerate() {
        put(CODE_AT as usize + 4 * index, &word.to_le_bytes());
    }
    put(BLOB_AT as usize, blob);
    image
}

fn image(shape: &Shape, version: u32) -> Vec<u8> {
    let blob = seal_bundle(&bundle(version, SECRET), shape);
    let mut words = prefix_words(shape, blob.len());
    words.extend(loop_words(shape));
    macho(&words, &blob)
}

// ---------------------------------------------------------------------------
// 解码器认得客户端自己的指令
// ---------------------------------------------------------------------------

/// 取自 5.12.3（arm64）那一段；只放不含常量与密钥的指令，期望值照系统反汇编器的输出。
#[test]
fn the_decoders_read_the_client_s_own_instructions() {
    // mov x13, x22 / mov x14, x19 / ldp w15, w16, [x14]
    assert_eq!(mov64(0xaa16_03ed), Some((13, 22)));
    assert_eq!(mov64(0xaa13_03ee), Some((14, 19)));
    assert_eq!(ldp32(0x2940_41cf), Some((15, 16, 14)));
    // add w1, w8, w15, lsl #4 / add w2, w15, w17 / eor w1, w1, w2 / add w2, w9, w15, lsr #5
    assert_eq!(reg_op(0x0b0f_1101, ADD), Some((1, 8, 15, Shift::Lsl4)));
    assert_eq!(reg_op(0x0b11_01e2, ADD), Some((2, 15, 17, Shift::None)));
    assert_eq!(reg_op(0x4a02_0021, EOR), Some((1, 1, 2, Shift::None)));
    assert_eq!(reg_op(0x0b4f_1522, ADD), Some((2, 9, 15, Shift::Lsr5)));
    // sub w16, w16, w1 / add w1, w17, w16 / add w2, w10, w16, lsl #4 / eor w1, w2, w1
    assert_eq!(reg_op(0x4b01_0210, SUB), Some((16, 16, 1, Shift::None)));
    assert_eq!(reg_op(0x0b10_0221, ADD), Some((1, 17, 16, Shift::None)));
    assert_eq!(reg_op(0x0b10_1142, ADD), Some((2, 10, 16, Shift::Lsl4)));
    assert_eq!(reg_op(0x4a01_0041, EOR), Some((1, 2, 1, Shift::None)));
    // add w2, w11, w16, lsr #5 / eor w1, w1, w2 / sub w15, w15, w1 / add w17, w17, w12
    assert_eq!(reg_op(0x0b50_1562, ADD), Some((2, 11, 16, Shift::Lsr5)));
    assert_eq!(reg_op(0x4b01_01ef, SUB), Some((15, 15, 1, Shift::None)));
    assert_eq!(reg_op(0x0b0c_0231, ADD), Some((17, 17, 12, Shift::None)));
    // subs w0, w0, #1 / b.ne / stp w15, w16, [x14], #8 / sub x13, x13, #8 / cmp x13, #7 / b.hi
    assert_eq!(subs1_32(0x7100_0400), Some((0, 0)));
    assert_eq!(branch_target(0x54ff_fe41, 0x0261_38f0, 1), Some(0x0261_38b8));
    assert_eq!(stp32_post8(0x2881_41cf), Some((15, 16, 14)));
    assert_eq!(sub8_64(0xd100_21ad), Some((13, 13)));
    assert_eq!(cmp_imm64(0xf100_1dbf), Some((13, 7)));
    assert_eq!(branch_target(0x54ff_fd48, 0x0261_3900, 8), Some(0x0261_38a8));
    // 循环外：mov w0, #18 / cmp x22, #776 / adrp x8, 0x8f25000 / add x8, x8, #0xb90
    assert_eq!(movz32(0x5280_0240), Some((0, 18)));
    assert_eq!(cmp_imm64(0xf10c_22df), Some((22, 776)));
    assert_eq!(adrp(0xd003_4888, 0x0261_3848), Some((8, 0x08f2_5000)));
    assert_eq!(add_imm64(0x912e_4108), Some((8, 8, 0xb90)));
    // 移位量不是 0 的 movz、不是左移 16 位的 movk，都不是这一段。
    assert_eq!(movz32(0x52a0_0008), None);
    assert_eq!(movk_hi32(0x7280_0008), None);
    assert_eq!(movk_hi32(0x72a6_6669), Some((9, 0x3333_0000)));
    // 算术右移、扩展寄存器（N 位）、别的移位量、别的条件分支，都不是这一段。
    assert_eq!(reg_op(0x0bcf_1522, ADD), None);
    assert_eq!(reg_op(0x0b6f_1522, ADD), None);
    assert_eq!(reg_op(0x0b0f_2101, ADD), None);
    assert_eq!(branch_target(0x5400_0041, 0, 8), None);
}

#[test]
fn the_client_s_loop_hands_over_its_key() {
    let image = image(&CLIENT_SHAPE, 1);

    assert_eq!(
        key_in(&mut image.as_slice(), CHUNK),
        Ok(AtRestKey::from_secret(SECRET))
    );
}

#[test]
fn registers_and_constants_are_read_from_the_instructions() {
    let other = Shape {
        constants: [3, 4, 5, 6, 7],
        values: [0x0f0f_0f0f, 0x1234_5678, 0x9abc_def0, 0x0fed_cba9, 0x1357_9bdf],
        sum: 20,
        sum_start: 0xdead_beef,
        rounds: 21,
        round_count: 6,
        v0: 25,
        v1: 26,
        t1: 27,
        t2: 28,
        remaining: 22,
        pointer: 23,
        length: 24,
        buffer: 1,
    };
    let image = image(&other, 1);

    assert_eq!(
        key_in(&mut image.as_slice(), CHUNK),
        Ok(AtRestKey::from_secret(SECRET))
    );
}

#[test]
fn a_loop_straddling_a_read_boundary_is_found_once_whatever_the_chunk() {
    let image = image(&CLIENT_SHAPE, 1);
    let segment = segments(&mut image.as_slice(), 0).expect("segments");
    let [segment] = segment.as_slice() else {
        panic!("one segment");
    };
    // 每一种分块都让循环落在块边界上的不同位置：一次都不少、一次都不多。
    for chunk in [4, 8, 12, 20, 36, 60, 64, 100, 136, 140, 144, 160, 256, 1024, 4096, 8192] {
        let found = find_decoders(&mut image.as_slice(), segment, chunk).expect("scan");
        assert_eq!(found.len(), 1, "chunk {chunk}");
        assert_eq!(
            key_in(&mut image.as_slice(), chunk),
            Ok(AtRestKey::from_secret(SECRET)),
            "chunk {chunk}"
        );
    }
}

#[test]
fn nops_between_the_setup_and_the_loop_do_not_hide_it() {
    // 回看的是循环前面的 64 条：`adrp` + `add` 与给出长度的 `cmp` 落在里面就认得。
    let blob = seal_bundle(&bundle(1, SECRET), &CLIENT_SHAPE);
    for nops in [0_usize, 1, 40, 50] {
        let mut words = prefix_words(&CLIENT_SHAPE, blob.len());
        words.extend(std::iter::repeat_n(NOP, nops));
        words.extend(loop_words(&CLIENT_SHAPE));
        let image = macho(&words, &blob);
        assert_eq!(
            key_in(&mut image.as_slice(), CHUNK),
            Ok(AtRestKey::from_secret(SECRET)),
            "{nops} nops before the loop"
        );
    }
    // 隔了太多条就找不到密钥包在哪：如实认不出，不去猜。
    let mut words = prefix_words(&CLIENT_SHAPE, blob.len());
    words.extend(std::iter::repeat_n(NOP, 70));
    words.extend(loop_words(&CLIENT_SHAPE));
    let image = macho(&words, &blob);
    assert_eq!(
        key_in(&mut image.as_slice(), CHUNK),
        Err(super::Fail::Unknown("程序里找不到解开密钥包的那段代码"))
    );
}

#[test]
fn a_shape_that_is_not_the_loop_is_ignored() {
    let blob = seal_bundle(&bundle(1, SECRET), &CLIENT_SHAPE);
    for damaged in [8_usize, 18, 21, 29, 31, 34] {
        let mut words = prefix_words(&CLIENT_SHAPE, blob.len());
        let mut r#loop = loop_words(&CLIENT_SHAPE);
        // 各处换一条 nop：常量对、异或、相减、轮数递减、写回、收尾分支。
        r#loop[damaged] = NOP;
        words.extend(r#loop);
        let image = macho(&words, &blob);
        assert_eq!(
            key_in(&mut image.as_slice(), CHUNK),
            Err(super::Fail::Unknown("程序里找不到解开密钥包的那段代码")),
            "a nop at {damaged} must break the match"
        );
    }
}

#[test]
fn an_arm64_slice_inside_a_fat_binary_is_the_one_read() {
    let thin = image(&CLIENT_SHAPE, 1);
    let base = 0x4000_u64;
    let mut fat = vec![0_u8; base as usize];
    fat[0..4].copy_from_slice(&0xcafe_babe_u32.to_be_bytes());
    fat[4..8].copy_from_slice(&2_u32.to_be_bytes());
    // 第一片是 x86_64（空的），第二片才是 arm64。
    fat[8..12].copy_from_slice(&0x0100_0007_u32.to_be_bytes());
    fat[28..32].copy_from_slice(&0x0100_000c_u32.to_be_bytes());
    fat[36..40].copy_from_slice(&(base as u32).to_be_bytes());
    fat[40..44].copy_from_slice(&(thin.len() as u32).to_be_bytes());
    fat.extend_from_slice(&thin);

    assert_eq!(
        key_in(&mut fat.as_slice(), CHUNK),
        Ok(AtRestKey::from_secret(SECRET))
    );
}

#[test]
fn a_key_bundle_of_another_version_is_not_recognized() {
    let image = image(&CLIENT_SHAPE, 2);

    assert_eq!(
        key_in(&mut image.as_slice(), CHUNK),
        Err(super::Fail::Unknown("密钥包的版本不是 1"))
    );
}

#[test]
fn two_loops_are_refused_as_ambiguous() {
    let blob = seal_bundle(&bundle(1, SECRET), &CLIENT_SHAPE);
    let mut words = prefix_words(&CLIENT_SHAPE, blob.len());
    words.extend(loop_words(&CLIENT_SHAPE));
    words.extend(loop_words(&CLIENT_SHAPE));
    let image = macho(&words, &blob);

    assert_eq!(
        key_in(&mut image.as_slice(), CHUNK),
        Err(super::Fail::Unknown(
            "程序里不止一段解开密钥包的代码，分不清是哪一段"
        ))
    );
}

#[test]
fn an_image_without_the_loop_names_the_program_and_the_reason() {
    let dir = tempfile::tempdir().expect("temp dir");
    let framework = dir.path().join("Electron Framework");
    std::fs::write(&framework, macho(&[NOP; 64], &[0_u8; 8])).expect("image");

    let error = read_key(&framework).expect_err("nothing to recognize");
    assert_eq!(
        error,
        super::KeyError::Unrecognized {
            path: framework.clone(),
            reason: "程序里找不到解开密钥包的那段代码".to_string(),
        }
    );
    let missing = read_key(&dir.path().join("absent")).expect_err("no file");
    assert!(
        matches!(missing, super::KeyError::Read { path, .. } if path == dir.path().join("absent"))
    );
}

#[test]
fn the_key_is_derived_the_way_the_client_derives_it() {
    // keyId 的期望值由客户端自己的推导（Node，2026-12-07）对出。
    let key = AtRestKey::from_secret("0123456789abcdef0123456789abcdef");
    assert_eq!(key.key_id(), "ed11014c1d5b43f1");
    // 调试输出不带密钥本身。
    let debug = format!("{key:?}");
    assert!(debug.contains("ed11014c1d5b43f1") && debug.contains("<redacted>"), "{debug}");
}

/// 本机装着 WorkBuddy 时才跑（`cargo test -p ss-accounts -- --ignored`）：只读，不打印
/// 密钥，只断言读得出来。
#[test]
#[ignore]
#[cfg(target_os = "macos")]
fn the_installed_client_hands_over_a_key() {
    let framework = Path::new(
        "/Applications/WorkBuddy.app/Contents/Frameworks/Electron Framework.framework/Versions/A/Electron Framework",
    );
    if !framework.exists() {
        return;
    }
    let started = std::time::Instant::now();
    let key = read_key(framework).expect("the installed client's key");
    assert!(
        key.key_id().len() == 16
            && key.key_id().bytes().all(|byte| byte.is_ascii_hexdigit()),
        "key id shape"
    );
    eprintln!("framework scanned in {:?}", started.elapsed());
}

