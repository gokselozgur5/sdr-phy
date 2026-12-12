# PHY Engineering Requirements

Pre-implementation functional and real-time requirements governing the `sdr-phy` workspace from `v0.1.0` through `v1.0.0`.

## Functional DSP & Modem Requirements (`REQ-001`..`REQ-012`)

| ID | Subsystem | Planned Functional Requirement |
| :--- | :--- | :--- |
| `REQ-001` | Baseband Primitives | Provide `f32` complex IQ arithmetic, phase-continuous NCO frequency translation, direct/polyphase FIR filtering, and Root-Raised-Cosine (RRC) tap synthesis. |
| `REQ-002` | Single-Carrier Modems | Support Gray-coded BPSK, QPSK, and 16-QAM symbol mapping with exact/max-log soft Log-Likelihood Ratio (LLR) demapping. |
| `REQ-003` | Chirp Spread Spectrum | Support LoRa-compatible CSS modulation (`SF7`..`SF12`, configurable bandwidth) with conjugate dechirp and FFT bin peak detection. |
| `REQ-004` | OFDM Multi-Carrier | Support Radix-2/4 FFT/IFFT modulation, cyclic prefix insertion/removal, Schmidl-Cox packet/CFO synchronization, and comb-pilot ZF/MMSE equalization. |
| `REQ-005` | Gain & Carrier Sync | Provide exponential/RMS Automatic Gain Control (AGC) and second-order decision-directed Costas PLL carrier phase/frequency recovery. |
| `REQ-006` | Symbol Timing Sync | Provide fractional Farrow cubic/polyphase interpolation driven by Gardner (`2 SPS`) and Mueller-Muller (`1 SPS`) timing error detectors. |
| `REQ-007` | Burst Framing | Provide cross-correlation preamble detection, coarse data-aided CFO estimation, additive LFSR whitening, and CRC-32 payload integrity framing. |
| `REQ-008` | Convolutional FEC | Implement rate-1/2 constraint-length `K=7` (`171_8`, `133_8`) convolutional encoding with quantized soft-decision Viterbi traceback decoding. |
| `REQ-009` | Algebraic & Graph FEC | Implement `GF(2^8)` systematic Reed-Solomon `(255, 223)` outer coding and sparse parity-check LDPC layered min-sum belief propagation. |
| `REQ-010` | Telemetry Profiles | Provide standardized physical/framing profiles for ADS-B `1090ES` PPM, AIS `9600 bps` GMSK/HDLC, and AX.25 `1200/9600` packet telemetry. |
| `REQ-011` | Channel Impairments | Simulate deterministic seeded AWGN, Rician/Rayleigh tapped-delay multipath, oscillator phase noise, CFO, and sample clock ppm drift. |
| `REQ-012` | Streaming & Visualization | Provide SigMF metadata/dataset I/O, TCP/pipe RTL-SDR `u8`/`i16` IQ ingestion, and WASM/WebGPU live spectrum waterfall and constellation views. |

## Explicit Non-Goals

- **No Kernel Drivers or FPGA HDL:** Hardware vendor USB/PCIe drivers and Verilog/VHDL register transfer blocks are out of scope; live radios connect via standard user-space IQ streams (`rtl_tcp`, UDP/FIFO pipes, or SigMF captures).
- **No Upper-Layer Network Stacks:** TCP/IP routing, cryptographic key exchange, and MAC contention scheduling above burst framing belong to external consumer applications.
- **No Dynamic Allocation or Unsafe Assembly in Kernels:** Hand-written `unsafe` inline assembly and runtime heap growth inside sample-rate callbacks are prohibited across all workspace crates.
