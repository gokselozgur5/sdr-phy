# v1.0 Engineering Roadmap & Milestone Gates

Staged delivery plan from foundational baseband primitives (`v0.1.0`) to hardware-bridged real-time SIMD streaming (`v1.0.0`).

## Eight-Milestone Delivery Matrix

| Milestone | Primary Crates | Planned Engineering Scope | Definition of Done (DoD) |
| :--- | :--- | :--- | :--- |
| `v0.1.0` Baseband DSP & Pulse Shaping | `sdr-dsp` | `Iq32` complex math, phase-continuous NCO mixer, direct/polyphase FIR filters, and Root-Raised-Cosine tap generator. | `0` hot-path heap allocs; RRC stopband `> 50 dB` and noiseless cascaded `EVM < -40 dB`. |
| `v0.2.0` Digital Modems & Synchronization Loops | `sdr-mod`, `sdr-sync` | Gray BPSK/QPSK/16-QAM mappers, soft LLR demapper, RMS AGC, second-order Costas PLL, and Gardner/Mueller-Muller timing loops. | Uncoded AWGN loss `< 0.5 dB` at `BER = 1e-4`; CFO `<= 0.05 R_s` and `+/- 200 ppm` SFO lock within `<= 300` symbols. |
| `v0.3.0` Framing, Whitening & Forward Error Correction | `sdr-fec` | Cross-correlation preamble sync, coarse CFO estimator, LFSR scrambler, CRC-32 framing, and rate-1/2 `K=7` Viterbi codec. | `>= 4.2 dB` Viterbi coding gain at `BER = 1e-5`; `100%` rejection of malformed/corrupted frame headers without panics. |
| `v0.4.0` Impairment Channel & BER Benchmarks | `sdr-channel`, `sdr-cli` | Deterministic seeded AWGN, Rician multipath, phase noise, CFO/SFO channel simulator, and CLI `.iq`/`.wav` BER runner. | Bit-exact cross-platform Monte Carlo `Eb/N0` waterfall curves reproduced from fixed `u64` PRNG seeds. |
| `v0.5.0` OFDM Multi-Carrier PHY & LoRa Chirp Spread Spectrum | `sdr-dsp`, `sdr-mod`, `sdr-ofdm` | Radix-2/4 FFT/IFFT, cyclic prefix framing, Schmidl-Cox sync, comb-pilot equalization, and LoRa CSS (`SF7`..`SF12`) dechirp modem. | Schmidl-Cox detection `> 99.5%` at `10 dB SNR`; LoRa CSS `PER < 1%` from `-7.5 dB` (`SF7`) to `-20.0 dB` (`SF12`). |
| `v0.6.0` Reed-Solomon, Soft-Decision Viterbi & LDPC Belief Propagation | `sdr-fec` | `GF(2^8)` systematic `RS(255,223)` codec, 8-bit quantized LLR Viterbi, concatenated interleaving, and sparse LDPC min-sum decoder. | `RS(255,223)` corrects up to `16` byte errors/frame; concatenated `BER < 1e-7` at `4.5 dB`; LDPC `FER < 1e-4` at `<= 3.2 dB`. |
| `v0.7.0` Telemetry Protocol Profiles & WebGPU Waterfall Studio | `sdr-proto`, `sdr-viz` | Standardized ADS-B `1090ES`, AIS `9600` GMSK, and AX.25 packet transceivers plus `wasm32`/WebGPU spectrum waterfall & constellation UI. | Validated decode against golden ADS-B/AIS/AX.25 vectors; `60 FPS` zero-alloc ring-buffered WebGPU FFT waterfall build. |
| `v1.0.0` Zero-Alloc SIMD Streaming, IQ Hardware Bridge & Release | `sdr-dsp`, `sdr-cli` | Lock-free SPSC ring buffers, portable vectorized FIR/correlator kernels, SigMF + `rtl_tcp`/pipe IQ bridge, and API stability seal. | Sustained `>= 2.4 MS/s` single-core transceiver throughput (`< 2 ms` block latency), `0` open defects, and `v1.0.0` release audit. |

## Milestone Progression Rules

- **Sequential Gate Closure:** No milestone tag is sealed until every crate in scope passes `#![forbid(unsafe_code)]`, zero-allocation hot-path checks, and all quantitative `docs/VERIFICATION.md` thresholds.
- **Backward Contract Stability:** Trait signatures locked in `docs/ARCHITECTURE.md` (`DspBlock`, `ConstellationMapper`) remain additive across `v0.1.0`..`v1.0.0` so downstream protocol profiles require zero rewrites. `SyncLoop` and `FecCodec` are planned and not locked until a crate defines them.
- **Traceable Issue-to-Verification Linkage:** Every feature and defect fix ships through an atomic issue-linked pull request verified against deterministic `u64`-seeded channel tests.
