# Workspace Architecture & Streaming Contracts

Pre-implementation crate dependency graph, ownership boundaries, and locked streaming Rust trait signatures for `sdr-phy`.

## Acyclic Workspace Crate DAG

```mermaid
flowchart TD
    DSP["sdr-dsp (IQ, NCO, FIR, RRC, FFT, RingBuffer)"]
    MOD["sdr-mod (BPSK/QPSK/16-QAM/CSS, LLR)"]
    SYNC["sdr-sync (AGC, Costas PLL, Gardner/M&M)"]
    OFDM["sdr-ofdm (Schmidl-Cox, Pilots)"]
    FEC["sdr-fec (Preamble, LFSR, CRC-32, Viterbi, RS, LDPC)"]
    CHAN["sdr-channel (Seeded AWGN, Rician, CFO/SFO)"]
    PROTO["sdr-proto (ADS-B 1090ES, AIS GMSK, AX.25)"]
    VIZ["sdr-viz (WASM/WebGPU Waterfall & Constellation)"]
    CLI["sdr-cli (SigMF/RTL-SDR Bridge & BER Runner)"]

    MOD --> DSP
    SYNC --> DSP
    OFDM --> DSP
    FEC --> DSP
    CHAN --> DSP
    PROTO --> DSP
    VIZ --> DSP
    CLI --> CHAN
    CLI --> DSP
    CLI --> MOD
    OFDM -. planned .-> MOD
    PROTO -. planned .-> MOD
    PROTO -. planned .-> SYNC
    PROTO -. planned .-> FEC
    CLI -. planned .-> SYNC
    CLI -. planned .-> OFDM
    CLI -. planned .-> FEC
    CLI -. planned .-> PROTO
```

Solid edges are declared dependencies, and dotted edges are planned.

## Non-Overlapping Module Ownership Rules

- **Strict Upward Acyclicity:** `sdr-dsp` has zero internal workspace dependencies; `sdr-mod`, `sdr-sync`, and `sdr-fec` never depend on `sdr-channel`, `sdr-viz`, or `sdr-cli`.
- **Single-Owner Math Primitives:** Complex arithmetic, FIR/polyphase delay lines, Radix-2/4 FFT kernels, and SPSC ring buffers live exclusively in `sdr-dsp`.
- **Separation of Symbol vs. Bit Domains:** `sdr-mod`, `sdr-sync`, and `sdr-ofdm` operate strictly on `Iq32` samples and soft `f32`/`i8` LLRs; frame headers, scrambling, CRCs, and error-correcting codes belong exclusively to `sdr-fec` and `sdr-proto`.
- **I/O Isolation:** File descriptors, TCP sockets, CLI argument parsing, and GPU canvas bindings remain confined to `sdr-cli` and `sdr-viz` so core DSP crates compile cleanly for headless and `wasm32` targets.

## Locked Streaming Rust Contracts

All baseband processing blocks operate on caller-owned slices with pre-allocated internal state and return explicit counts or `PhyError` values.

A crate may define its own error type when a caller has to tell apart outcomes that `PhyError` cannot express.
For example, `estimate_coarse_frequency` returns `CoarseFrequencyError` so that the detection outcomes `InsufficientPower` and `InsufficientCorrelation` stay distinct.

```rust
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Iq32 { pub re: f32, pub im: f32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhyError {
    BufferTooSmall { required: usize, provided: usize },
    InvalidParameter(&'static str),
    CrcMismatch { expected: u32, computed: u32 },
    UncorrectableFrame,
}

pub trait DspBlock {
    type In: Copy;
    type Out: Copy;
    fn process(&mut self, input: &[Self::In], output: &mut [Self::Out]) -> Result<usize, PhyError>;
    fn reset(&mut self);
}

pub trait ConstellationMapper {
    fn bits_per_symbol(&self) -> usize;
    fn map_bits(&self, bits: &[u8], symbols: &mut [Iq32]) -> Result<usize, PhyError>;
    fn demap_llr(&self, symbols: &[Iq32], noise_var: f32, llrs: &mut [f32]) -> Result<usize, PhyError>;
}
```

## Planned Contracts (Not Implemented)

The two traits below are planned and not locked.

No crate defines them, so their signatures may change.

```rust
pub trait SyncLoop {
    fn step(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<(usize, f32), PhyError>;
    fn is_locked(&self) -> bool;
    fn loop_error(&self) -> f32;
    fn reset(&mut self);
}

pub trait FecCodec {
    fn encode(&mut self, payload: &[u8], encoded: &mut [u8]) -> Result<usize, PhyError>;
    fn decode_soft(&mut self, llrs: &[f32], decoded: &mut [u8]) -> Result<usize, PhyError>;
}
```

What exists today:

- In `sdr-sync`, `DspBlock` is implemented by `CostasLoop`, `GardnerTiming`, `GardnerAcquisition`, `CubicFarrow`, `RmsGain` and `PreambleDetector`.
- `MuellerMullerTiming` does not implement `DspBlock`; it streams through its own `push`, `process` and `reset`.
- `CarrierLock` (`update`, `is_locked`, `reset`) is a separate detector fed by the caller.
- `CostasLoop` exposes `frequency()` and no loop error. `seed_frequency()` sets that estimate in radians per symbol from a coarse result; it keeps the phase and rejects a nonfinite or out-of-limit value without changing the loop.
- `estimate_coarse_frequency` returns cycles per sample, so the caller multiplies by `TAU` and by the samples per symbol before seeding.
- `GardnerTiming` exposes `timing_error()` and `fractional_phase()`.
- `sdr-fec` has no shared codec trait. Its exports are concrete and include `ConvolutionalEncoder`, `ViterbiTrellis`, `decode_terminated`, `encode_rs`, `RsParityEncoder`, `rs_syndromes`, `rs_error_locator`, `rs_error_positions`, `rs_correct`, `rs_correct_erasures`, `StreamingViterbi`, `Whitener`, `FrameParser`, `encode_frame`, `PayloadCrc` and `SoftBitQuantizer`. `rs_correct` and `rs_correct_erasures` are the Reed-Solomon decoding calls, while the syndrome and locator functions are steps of them.
