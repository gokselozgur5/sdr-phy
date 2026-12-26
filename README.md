# sdr-phy

Architectural specification for a real-time Software-Defined Radio (SDR) physical-layer (PHY) digital modem and baseband DSP core in pure safe Rust.

`sdr-phy` defines a deterministic, zero-allocation sample processing pipeline across digital modulation, pulse shaping, carrier and symbol synchronization, burst framing, and forward error correction.

> **Status:** Active pre-implementation engineering specification.
>
> The crate boundaries and DSP formulations below specify the planned workspace architecture for milestones `v0.1.0` through `v1.0.0`.

## Engineering Specification Suite

- [PHY Requirements](docs/REQUIREMENTS.md) — Functional DSP/modem specs (`REQ-001`..`REQ-012`), non-goals, and zero-alloc/loss bounds (`REQ-013`..`REQ-022`).
- [Workspace Architecture](docs/ARCHITECTURE.md) — Acyclic crate dependency graph and locked streaming Rust trait contracts (`Iq32`, `PhyError`, `DspBlock`, `ConstellationMapper`).
- [Verification Matrix](docs/VERIFICATION.md) — Theoretical AWGN `Eb/N0` BER targets, sync lock gates, deterministic `u64` seeding, and repro-first CI checks.
- [v1.0 Roadmap](docs/ROADMAP.md) — Eight-milestone delivery plan (`v0.1.0`..`v1.0.0`) with crate ownership and Definition of Done thresholds.

## Planned Workspace Crates

| Crate | Layer | Planned Responsibility |
| :--- | :--- | :--- |
| `sdr-dsp` | Baseband Primitives | `Complex<f32>` IQ arithmetic, phase-continuous NCO mixer, FIR/polyphase filters, and Root-Raised-Cosine (RRC) tap design. |
| `sdr-mod` | Constellation & Shaping | Gray-coded BPSK, QPSK, 16-QAM, and Chirp Spread Spectrum (CSS) mappers, soft LLR demappers, and pulse shaping. |
| `sdr-sync` | Recovery Loops | Automatic Gain Control (AGC), second-order Costas carrier loop, and Gardner / Mueller-Muller timing error detectors. |
| `sdr-fec` | Framing & Coding | Correlation preamble detection, coarse CFO estimation, LFSR whitening, CRC-32 framing, Viterbi, Reed-Solomon, and LDPC FEC. |
| `sdr-ofdm` | Multi-Carrier PHY | Radix-2/4 FFT/IFFT modulation, cyclic prefix framing, Schmidl-Cox packet/CFO sync, and comb-pilot channel equalization. |
| `sdr-proto` | Telemetry Profiles | Standardized physical and framing modems for ADS-B `1090ES`, AIS `9600` GMSK, and AX.25 packet telemetry. |
| `sdr-channel` | Channel Impairment | Deterministic seeded AWGN, Rician multipath fading, phase noise, and carrier/sample clock offset simulation. |
| `sdr-viz` | Spectrum Studio | Portable `wasm32`/WebGPU live FFT spectrum waterfall and real-time IQ constellation viewer. |
| `sdr-cli` | Tooling & Bridges | Offline/live SigMF and RTL-SDR IQ streaming bridge, loop diagnostics, and `Eb/N0` BER waterfall benchmarks. |

## Core Architectural Principles

- **Zero-Allocation Hot Path:** Planned DSP blocks process caller-owned slice buffers using pre-allocated delay lines and fixed-capacity state machines.

- **Memory Safety:** Every workspace crate will enforce `#![forbid(unsafe_code)]` over deterministic `f32` baseband arithmetic.

- **Hardware-Agnostic Core:** Baseband mechanics remain decoupled from I/O drivers so identical pipelines execute across simulated channels, capture files, and live SDR frontends.

## Transceiver PHY Pipeline

```mermaid
flowchart LR
    TXB["Payload + CRC-32"] --> SCR["LFSR Whitening"]
    SCR --> ENC["Conv Encoder (r=1/2, K=7)"]
    ENC --> MAP["Gray Mapper + Preamble"]
    MAP --> TXF["RRC Interpolator"]
    TXF --> CH["Impairment Channel (AWGN / CFO)"]
    CH --> RXA["AGC + Matched RRC"]
    RXA --> TIM["Timing Loop (Gardner / M&M)"]
    TIM --> CAR["Costas Carrier PLL"]
    CAR --> VIT["Soft Viterbi + Descrambler"]
    VIT --> RXB["Verified Frame"]
```

## Signal Processing Formulation

- **Root-Raised-Cosine (RRC) Matched Filtering:** Split Nyquist pulse shaping with roll-off $\alpha \in [0.20, 0.50]$ and symbol period $T_s$ eliminates inter-symbol interference (ISI) when cascaded across transmitter and receiver:

$$|H_{\text{RRC}}(f)| = \begin{cases} \sqrt{T_s}, & |f| \le \frac{1-\alpha}{2T_s} \\ \sqrt{\frac{T_s}{2}\left[1 + \cos\left(\frac{\pi T_s}{\alpha}\left(|f| - \frac{1-\alpha}{2T_s}\right)\right)\right]}, & \frac{1-\alpha}{2T_s} < |f| \le \frac{1+\alpha}{2T_s} \\ 0, & |f| > \frac{1+\alpha}{2T_s} \end{cases}$$

- **Second-Order Costas Carrier Recovery:** Decision-directed QPSK phase error detection drives a proportional-integral (PI) loop filter parameterized by damping factor $\zeta$ (nominally $\frac{1}{\sqrt{2}}$) and normalized natural frequency $\omega_n = \frac{B_L T_{\text{loop}}}{\zeta + \frac{1}{4\zeta}}$:

$$e_\phi[k] = \operatorname{sign}(I[k])\,Q[k] - \operatorname{sign}(Q[k])\,I[k], \qquad K_p = \frac{4\zeta\omega_n}{1 + 2\zeta\omega_n + \omega_n^2}, \qquad K_i = \frac{4\omega_n^2}{1 + 2\zeta\omega_n + \omega_n^2}$$

- **Forward Error Correction & AWGN Baseline:** Rate-$1/2$, constraint-length $K=7$ convolutional coding with octal generators $(171_8, 133_8)$ minimizes cumulative soft Euclidean branch metrics $\gamma_k^{(m)} = \sum_{j=0}^{1} \left(y_{k,j} - c_{m,j}\right)^2$, benchmarked against uncoded coherent BPSK/QPSK in AWGN:

$$\text{BER}_{\text{BPSK/QPSK}} = Q\left(\sqrt{\frac{2 E_b}{N_0}}\right), \qquad Q(x) = \frac{1}{2}\operatorname{erfc}\left(\frac{x}{\sqrt{2}}\right)$$

## Real-Time & Verification Invariants

| Invariant | Engineering Requirement | Verification Method |
| :--- | :--- | :--- |
| Zero-Alloc Hot Path | Zero heap allocations during steady-state IQ sample streaming | Custom counting allocator gate across block processing tests |
| AWGN Implementation Loss | Empirical uncoded BPSK/QPSK BER within `< 0.5 dB` of theoretical curve | Deterministic Monte Carlo simulation over `Eb/N0` from `0` to `10 dB` |
| Carrier CFO Pull-In Bounds | Deterministic phase and frequency lock within specified `Delta f / R_s` bounds | Swept carrier frequency offset and phase-step convergence tests |
| Timing Loop Stability | Bounded symbol timing jitter under fractional delay and clock ppm drift | Gardner and Mueller-Muller loopback convergence assertions |
| Safety & Frame Hardening | `#![forbid(unsafe_code)]` workspace-wide and bounded frame length checks | Compiler lint gates and truncated/corrupted burst rejection tests |

## Milestone Roadmap

| Milestone | Planned Scope |
| :--- | :--- |
| `v0.1.0` — Baseband DSP & Pulse Shaping | Zero-allocation complex IQ primitives, NCO mixer, FIR/polyphase filters, and Root-Raised-Cosine shaping. |
| `v0.2.0` — Digital Modems & Synchronization Loops | Gray-coded BPSK/QPSK/16-QAM/CSS mappers, AGC, Costas carrier loop, and Gardner/Mueller-Muller timing recovery. |
| `v0.3.0` — Framing, Whitening & Forward Error Correction | Correlation preamble detector, CFO estimation, LFSR scrambler, CRC-32, and rate-1/2 `K=7` Viterbi FEC. |
| `v0.4.0` — Impairment Channel & BER Benchmarks | Deterministic AWGN/Rician/CFO channel simulator, `Eb/N0` waterfall benchmarks, and WASM/CLI tools. |
| `v0.5.0` — OFDM Multi-Carrier PHY & LoRa Chirp Spread Spectrum | Radix-2/4 FFT/IFFT, cyclic prefix, pilot channel equalization, Schmidl-Cox sync, and LoRa CSS dechirp demodulation. |
| `v0.6.0` — Reed-Solomon, Soft-Decision Viterbi & LDPC Belief Propagation | `GF(2^8)` Reed-Solomon codecs, quantized LLR soft Viterbi, concatenated framing, and sparse-graph LDPC min-sum decoding. |
| `v0.7.0` — Telemetry Protocol Profiles & WebGPU Waterfall Studio | Standardized ADS-B `1090ES`, AIS GMSK, and AX.25 packet modems plus WASM/WebGPU live spectrum waterfall and constellation viewer. |
| `v1.0.0` — Zero-Alloc SIMD Streaming, IQ Hardware Bridge & Release | Lock-free SPSC ring buffers, SIMD FIR/correlator kernels, SigMF/RTL-SDR IQ streaming bridge, and 1.0 release. |

## License

Released under the [MIT License](LICENSE).
