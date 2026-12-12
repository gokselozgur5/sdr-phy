# sdr-phy

Architectural specification for a real-time Software-Defined Radio (SDR) physical-layer (PHY) digital modem and baseband DSP core in pure safe Rust.

`sdr-phy` defines a deterministic, zero-allocation sample processing pipeline across digital modulation, pulse shaping, carrier and symbol synchronization, burst framing, and forward error correction.

> **Status:** Active pre-implementation engineering specification.
>
> The crate boundaries and DSP formulations below specify the planned workspace architecture for milestones `v0.1.0` through `v0.4.0`.

## Planned Workspace Crates

| Crate | Layer | Planned Responsibility |
| :--- | :--- | :--- |
| `sdr-dsp` | Baseband Primitives | `Complex<f32>` IQ arithmetic, phase-continuous NCO mixer, FIR/polyphase filters, and Root-Raised-Cosine (RRC) tap design. |
| `sdr-mod` | Constellation & Shaping | Gray-coded BPSK, QPSK, 16-QAM, and Chirp Spread Spectrum (CSS) mappers, soft LLR demappers, and pulse shaping. |
| `sdr-sync` | Recovery Loops | Automatic Gain Control (AGC), second-order Costas carrier loop, and Gardner / Mueller-Muller timing error detectors. |
| `sdr-fec` | Framing & Coding | Correlation preamble detection, coarse CFO estimation, LFSR whitening, CRC-32 framing, and rate-1/2 `K=7` Viterbi FEC. |
| `sdr-channel` | Channel Impairment | Deterministic seeded AWGN, Rician multipath fading, phase noise, and carrier/sample clock offset simulation. |
| `sdr-cli` | Tooling & Benchmarks | Offline `.iq` / `.wav` burst transceiver runner, synchronization loop diagnostics, and `Eb/N0` BER waterfall benchmarks. |

## Core Architectural Principles

- **Zero-Allocation Hot Path:** Planned DSP blocks process caller-owned slice buffers using pre-allocated delay lines and fixed-capacity state machines.

- **Memory Safety:** Every workspace crate will enforce `#![forbid(unsafe_code)]` over deterministic `f32` baseband arithmetic.

- **Hardware-Agnostic Core:** Baseband mechanics remain decoupled from I/O drivers so identical pipelines execute across simulated channels, capture files, and live SDR frontends.
