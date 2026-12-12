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

## License

Released under the [MIT License](LICENSE).
