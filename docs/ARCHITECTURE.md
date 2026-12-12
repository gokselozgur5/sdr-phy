# Workspace Architecture & Streaming Contracts

Pre-implementation crate dependency graph, ownership boundaries, and locked streaming Rust trait signatures for `sdr-phy`.

## Acyclic Workspace Crate DAG

```mermaid
flowchart TD
    DSP["sdr-dsp (IQ, NCO, FIR, FFT, RingBuffer)"]
    MOD["sdr-mod (BPSK/QPSK/16-QAM/CSS, LLR, RRC)"]
    SYNC["sdr-sync (AGC, Costas PLL, Gardner/M&M)"]
    OFDM["sdr-ofdm (OFDM FFT/IFFT, Schmidl-Cox, Pilots)"]
    FEC["sdr-fec (Preamble, LFSR, CRC-32, Viterbi, RS, LDPC)"]
    CHAN["sdr-channel (Seeded AWGN, Rician, CFO/SFO)"]
    PROTO["sdr-proto (ADS-B 1090ES, AIS GMSK, AX.25)"]
    VIZ["sdr-viz (WASM/WebGPU Waterfall & Constellation)"]
    CLI["sdr-cli (SigMF/RTL-SDR Bridge & BER Runner)"]

    MOD --> DSP
    SYNC --> DSP
    OFDM --> DSP
    OFDM --> MOD
    CHAN --> DSP
    PROTO --> MOD
    PROTO --> SYNC
    PROTO --> FEC
    VIZ --> DSP
    CLI --> MOD
    CLI --> SYNC
    CLI --> OFDM
    CLI --> FEC
    CLI --> CHAN
    CLI --> PROTO
```

## Non-Overlapping Module Ownership Rules

- **Strict Upward Acyclicity:** `sdr-dsp` has zero internal workspace dependencies; `sdr-mod`, `sdr-sync`, and `sdr-fec` never depend on `sdr-channel`, `sdr-viz`, or `sdr-cli`.
- **Single-Owner Math Primitives:** Complex arithmetic, window functions, FIR/polyphase delay lines, Radix-2/4 FFT kernels, and SPSC ring buffers live exclusively in `sdr-dsp`.
- **Separation of Symbol vs. Bit Domains:** `sdr-mod`, `sdr-sync`, and `sdr-ofdm` operate strictly on `Iq32` samples and soft `f32`/`i8` LLRs; frame headers, scrambling, CRCs, and error-correcting codes belong exclusively to `sdr-fec` and `sdr-proto`.
- **I/O Isolation:** File descriptors, TCP sockets, CLI argument parsing, and GPU canvas bindings remain confined to `sdr-cli` and `sdr-viz` so core DSP crates compile cleanly for headless and `wasm32` targets.
