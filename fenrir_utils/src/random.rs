//! Random numbers from a seeded, deterministic generator: the `Chacha8Rand` generator
//! (C2SP chacha8rand) and the range procedures of the Odin runtime, so a seed gives the same
//! numbers as in the Odin games.

/// The size in bytes of the key at the end of the buffer, which seeds the next refill.
const RNG_SEED_SIZE: usize = 32;
/// The size in bytes of the buffer that one refill fills.
const RNG_BUFFER_SIZE: usize = 1024;
/// The bytes of random output in the buffer after a refill: the buffer without the key.
const RNG_OUTPUT_PER_ITER: usize = RNG_BUFFER_SIZE - RNG_SEED_SIZE;

/// The state of the `Chacha8Rand` generator, the `Default_Random_State` of the Odin runtime: a
/// buffer of output followed by the key of the next refill, and the place of the next unread
/// output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefaultRandomState {
    /// The output of the last refill, followed by the key of the next refill.
    buffer: [u8; RNG_BUFFER_SIZE],
    /// The place in bytes of the next unread output in the buffer.
    offset: usize,
}

impl DefaultRandomState {
    /// Creates a state seeded with a number, as `rand.create_u64` of Odin: the key is the 8 bytes
    /// of the seed in little endian followed by zeros, and the first read refills the buffer.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut buffer = [0; RNG_BUFFER_SIZE];
        for (byte, seed_byte) in buffer
            .iter_mut()
            .skip(RNG_OUTPUT_PER_ITER)
            .zip(seed.to_le_bytes())
        {
            *byte = seed_byte;
        }

        Self {
            buffer,
            offset: RNG_OUTPUT_PER_ITER,
        }
    }
}

/// Returns the four words after one `ChaCha` quarter round of them.
#[must_use]
const fn quarter_round(a: u32, b: u32, c: u32, d: u32) -> (u32, u32, u32, u32) {
    let a = a.wrapping_add(b);
    let d = (d ^ a).rotate_left(16);
    let c = c.wrapping_add(d);
    let b = (b ^ c).rotate_left(12);
    let a = a.wrapping_add(b);
    let d = (d ^ a).rotate_left(8);
    let c = c.wrapping_add(d);
    let b = (b ^ c).rotate_left(7);

    (a, b, c, d)
}

/// Returns the little-endian word at a word index of the buffer, or 0 when it is outside the
/// buffer.
#[must_use]
fn read_word_of_buffer(buffer: &[u8; RNG_BUFFER_SIZE], index_of_word: usize) -> u32 {
    let mut bytes = [0; 4];
    if let Some(source) = buffer.get(index_of_word * 4..index_of_word * 4 + 4) {
        bytes.copy_from_slice(source);
    }

    u32::from_le_bytes(bytes)
}

/// Fills the whole buffer with `ChaCha8` output from the key at the end of the buffer, which
/// leaves the key of the next refill at its end, and starts reading at the start of the buffer
/// again.
fn refill_chacha8rand(state: &mut DefaultRandomState) {
    let key_start = RNG_OUTPUT_PER_ITER / 4;
    let s4 = read_word_of_buffer(&state.buffer, key_start);
    let s5 = read_word_of_buffer(&state.buffer, key_start + 1);
    let s6 = read_word_of_buffer(&state.buffer, key_start + 2);
    let s7 = read_word_of_buffer(&state.buffer, key_start + 3);
    let s8 = read_word_of_buffer(&state.buffer, key_start + 4);
    let s9 = read_word_of_buffer(&state.buffer, key_start + 5);
    let s10 = read_word_of_buffer(&state.buffer, key_start + 6);
    let s11 = read_word_of_buffer(&state.buffer, key_start + 7);
    let mut s12: u32 = 0;
    let (s13, s14, s15): (u32, u32, u32) = (0, 0, 0);

    const CHACHA_SIGMA_1: u32 = 0x3320_646e;
    let (p1, p5, p9, p13) = quarter_round(CHACHA_SIGMA_1, s5, s9, s13);

    const CHACHA_SIGMA_2: u32 = 0x7962_2d32;
    let (p2, p6, p10, p14) = quarter_round(CHACHA_SIGMA_2, s6, s10, s14);

    const CHACHA_SIGMA_3: u32 = 0x6b20_6574;
    let (p3, p7, p11, p15) = quarter_round(CHACHA_SIGMA_3, s7, s11, s15);

    const RNG_WORDS_PER_BUFFER: usize = RNG_BUFFER_SIZE / 4;
    let mut words = [0_u32; RNG_WORDS_PER_BUFFER];

    const CHACHA_GROUPS: usize = 4;
    for group in 0..CHACHA_GROUPS {
        const CHACHA_BLOCKS_PER_GROUP: usize = 4;
        for block in 0..CHACHA_BLOCKS_PER_GROUP {
            const CHACHA_SIGMA_0: u32 = 0x6170_7865;
            let (p0, p4, p8, p12) = quarter_round(CHACHA_SIGMA_0, s4, s8, s12);

            let (mut x0, mut x5, mut x10, mut x15) = quarter_round(p0, p5, p10, p15);
            let (mut x1, mut x6, mut x11, mut x12) = quarter_round(p1, p6, p11, p12);
            let (mut x2, mut x7, mut x8, mut x13) = quarter_round(p2, p7, p8, p13);
            let (mut x3, mut x4, mut x9, mut x14) = quarter_round(p3, p4, p9, p14);

            const CHACHA_ROUNDS: usize = 8;
            for _ in 0..(CHACHA_ROUNDS - 2) / 2 {
                (x0, x4, x8, x12) = quarter_round(x0, x4, x8, x12);
                (x1, x5, x9, x13) = quarter_round(x1, x5, x9, x13);
                (x2, x6, x10, x14) = quarter_round(x2, x6, x10, x14);
                (x3, x7, x11, x15) = quarter_round(x3, x7, x11, x15);

                (x0, x5, x10, x15) = quarter_round(x0, x5, x10, x15);
                (x1, x6, x11, x12) = quarter_round(x1, x6, x11, x12);
                (x2, x7, x8, x13) = quarter_round(x2, x7, x8, x13);
                (x3, x4, x9, x14) = quarter_round(x3, x4, x9, x14);
            }

            let words_of_block = [
                x0,
                x1,
                x2,
                x3,
                x4.wrapping_add(s4),
                x5.wrapping_add(s5),
                x6.wrapping_add(s6),
                x7.wrapping_add(s7),
                x8.wrapping_add(s8),
                x9.wrapping_add(s9),
                x10.wrapping_add(s10),
                x11.wrapping_add(s11),
                x12,
                x13.wrapping_add(s13),
                x14.wrapping_add(s14),
                x15.wrapping_add(s15),
            ];

            const CHACHA_WORDS_PER_BLOCK: usize = 16;
            let start_of_group = group * CHACHA_BLOCKS_PER_GROUP * CHACHA_WORDS_PER_BLOCK;
            for (index, word) in words_of_block.into_iter().enumerate() {
                if let Some(slot) =
                    words.get_mut(start_of_group + block + CHACHA_BLOCKS_PER_GROUP * index)
                {
                    *slot = word;
                }
            }

            s12 = s12.wrapping_add(1);
        }
    }

    let (bytes_of_words, _) = state.buffer.as_chunks_mut::<4>();
    for (bytes, word) in bytes_of_words.iter_mut().zip(words) {
        *bytes = word.to_le_bytes();
    }
    state.offset = 0;
}

/// Returns the next 64 random bits of the generator, as `rand.uint64` of Odin: 8 bytes of the
/// buffer in little endian, which are then erased.
#[must_use]
pub(crate) fn uint64(generator: &mut DefaultRandomState) -> u64 {
    if generator.offset >= RNG_OUTPUT_PER_ITER {
        refill_chacha8rand(generator);
    }

    let mut bytes = [0; 8];
    if let Some(source) = generator
        .buffer
        .get_mut(generator.offset..generator.offset + 8)
    {
        bytes.copy_from_slice(source);
        source.fill(0);
    }
    generator.offset += 8;

    u64::from_le_bytes(bytes)
}

/// Returns a random number from 0 up to `i64::MAX`, as `rand.int63` of Odin.
#[must_use]
pub(crate) fn int63(generator: &mut DefaultRandomState) -> i64 {
    (uint64(generator) & (u64::MAX >> 1)).cast_signed()
}

/// Returns a random number from 0 up to but not including `n`, as `rand.int63_max` of Odin.
///
/// # Panics
///
/// Panics when `n` is not above 0, as Odin does.
#[must_use]
pub(crate) fn int63_max(n: i64, generator: &mut DefaultRandomState) -> i64 {
    assert!(n > 0, "Invalid argument to int63_max");
    if n & (n - 1) == 0 {
        return int63(generator) & (n - 1);
    }

    let max = ((1_u64 << 63) - 1 - (1_u64 << 63) % n.unsigned_abs()).cast_signed();
    let mut value = int63(generator);
    while value > max {
        value = int63(generator);
    }

    value % n
}

/// Returns a random number from 0 up to but not including `n`, as `rand.int_max` of Odin, whose
/// `int` has 64 bits.
///
/// # Panics
///
/// Panics when `n` is not above 0, as Odin does.
#[must_use]
pub fn int_max(n: i64, generator: &mut DefaultRandomState) -> i64 {
    assert!(n > 0, "Invalid argument to int_max");
    int63_max(n, generator)
}

/// Returns a random number from `lo` up to but not including `hi`, as `rand.int64_range` of Odin.
///
/// # Panics
///
/// Panics when `lo` is not below `hi`, as Odin does.
#[must_use]
pub(crate) fn int64_range(lo: i64, hi: i64, generator: &mut DefaultRandomState) -> i64 {
    assert!(
        lo < hi,
        "Invalid arguments to int64_range: lo must be less than hi"
    );
    let range = hi.cast_unsigned().wrapping_sub(lo.cast_unsigned());
    if range & range.wrapping_sub(1) == 0 {
        return lo.wrapping_add((uint64(generator) & range.wrapping_sub(1)).cast_signed());
    }

    let threshold = range.wrapping_neg() % range;
    let mut value = uint64(generator);
    while value < threshold {
        value = uint64(generator);
    }

    lo.wrapping_add((value % range).cast_signed())
}

/// Returns a random number from `smallest` up to and including `largest`, or 0 when `largest` is
/// below `smallest`.
#[must_use]
pub fn get_random_i32_between(
    smallest: i32,
    largest: i32,
    generator: &mut DefaultRandomState,
) -> i32 {
    if largest < smallest {
        return 0;
    }

    let result = int64_range(i64::from(smallest), i64::from(largest) + 1, generator);
    i32::try_from(result).unwrap_or(0)
}

#[cfg(test)]
#[path = "random_tests.rs"]
mod tests;
