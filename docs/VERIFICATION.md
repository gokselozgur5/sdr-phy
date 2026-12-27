# PHY Verification Matrix & Quality Gates

Quantitative signal-processing acceptance thresholds and continuous verification protocols for `sdr-phy`.

## Theoretical AWGN BER & Signal-Integrity Formulation

- **Coherent BPSK / Gray QPSK Baseline:** Empirical Monte Carlo bit-error rate across $E_b/N_0 \in [0, 10]\,\text{dB}$ (minimum $10^6$ bits or $200$ bit errors per operating point) must track $P_b = Q\!\left(\sqrt{2 E_b / N_0}\right)$ within $< 0.5\,\text{dB}$ implementation loss at $P_b = 10^{-4}$.
- **Gray 16-QAM Baseline:** Empirical BER across $E_b/N_0 \in [4, 14]\,\text{dB}$ must track $P_b \approx \frac{3}{4} Q\!\left(\sqrt{\frac{4}{5}\frac{E_b}{N_0}}\right)$ within $< 0.6\,\text{dB}$ at $P_b = 10^{-4}$.
- **RRC Spectral & EVM Fidelity:** Cascaded transmitter/receiver Root-Raised-Cosine filters ($\alpha \in \{0.25, 0.35\}$, span $\ge 10$ symbols) must exhibit first-sidelobe stopband rejection $> 50\,\text{dB}$ and noiseless loopback $\text{EVM}_{\text{rms}} < -40\,\text{dB}$ ($< 1.0\%$).

## Quantitative Subsystem Verification Matrix

| Subsystem | Test Stimulus | Pass Criterion |
| :--- | :--- | :--- |
| RRC & Polyphase FIR | Impulse and swept-tone frequency response | Passband ripple `< 0.05 dB`, stopband attenuation `> 50 dB`, loopback `EVM < -40 dB`. |
| Uncoded BPSK / QPSK | Seeded AWGN sweep (`0`..`10 dB Eb/N0`) | Empirical `Eb/N0` at `BER = 1e-4` within `< 0.5 dB` of theoretical `8.40 dB` (`8.90 dB` max). |
| Uncoded Gray 16-QAM | Seeded AWGN sweep (`4`..`14 dB Eb/N0`) | Empirical `Eb/N0` at `BER = 1e-4` within `< 0.6 dB` of theoretical `12.20 dB` (`12.80 dB` max). |
| Costas Carrier PLL | Phase step `pi/4` + CFO `|Delta f / R_s| = 0.05` at `12 dB` | Steady-state lock within `<= 250` symbols; residual RMS phase jitter `< 2.5 deg`. |
| Gardner / M&M Timing | Fractional step `0.45 T_s` + `+/- 200 ppm` SFO at `12 dB` | Symbol timing convergence within `<= 300` symbols; residual timing RMS `< 0.04 T_s`. |
| OFDM + Schmidl-Cox | Multipath 3-tap Rician + fractional CFO `0.35 Delta f_sc` | Packet detection rate `> 99.5%` at `10 dB SNR`; pilot equalized QPSK loss `< 0.8 dB`. |
| LoRa CSS Demodulator | AWGN sensitivity sweep (`SF7`..`SF12`, `125 kHz` BW) | `PER < 1%` at `-7.5 dB SNR` (`SF7`) scaling monotonically to `-20.0 dB SNR` (`SF12`). |
| Soft Viterbi (`r=1/2, K=7`) | Quantized LLR QPSK AWGN (`2`..`6 dB Eb/N0`) | `BER <= 1e-5` at `Eb/N0 <= 4.8 dB` (`>= 4.2 dB` net coding gain vs. uncoded `9.6 dB`). |
| `RS(255,223)` + Viterbi | Concatenated interleaved burst-error & AWGN channel | Zero residual byte errors up to `t = 16` corrupted bytes/frame; `BER < 1e-7` at `4.5 dB`. |
| LDPC Layered Min-Sum | Rate-1/2 block (`N >= 648`, max `25` iterations) | `FER < 1e-4` within `<= 3.2 dB Eb/N0` with deterministic early parity termination. |

## Deterministic Channel Seeding Rule

- **Explicit 64-Bit PRNG Seeding:** Every stochastic channel test in `sdr-channel` (`AwgnChannel`, `RicianChannel`, `PhaseNoise`) must accept an explicit `u64` seed (canonical baseline `0x5344_525F_5048_5931`) using a portable, platform-independent PRNG (`Xoshiro256StarStar`) and deterministic Gaussian transform.
- **Zero Non-Deterministic Entropy in Tests:** Calling OS entropy (`getrandom`, `thread_rng`, or wall-clock timestamps) inside unit, integration, or BER regression tests is strictly prohibited so failures reproduce identically across machines.

## Repro-First Defect Resolution Protocol

1. **Isolate Minimal Failing Stimulus:** Capture the exact IQ sample vector, frame payload, or `u64` channel seed triggering loop unlock, BER regression, or parser rejection failure.
2. **Commit Reproduction Test First:** Land an atomic failing or regression-guarded unit test demonstrating the exact signal-processing or framing defect before modifying production code.
3. **Commit Surgical Fix Separately:** Apply the minimal mathematical or state-machine fix in a dedicated follow-up commit and verify all theoretical margins remain intact.

## Continuous Integration Quality Gates

| CI Gate | Enforcement Command / Mechanism | Blocking Threshold |
| :--- | :--- | :--- |
| Formatting & Lints | `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` | Zero formatting diffs and zero compiler or Clippy warnings. |
| API Documentation | `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps` & `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p sdr-viz --features webgpu --no-deps` | Zero rustdoc warnings with default features and in the `webgpu` items of `sdr-viz`. |
| Safe Rust Invariant | `#![forbid(unsafe_code)]` crate-root attribute scan + build check | `100%` of workspace crates compile without `unsafe` blocks. |
| Zero-Alloc Hot Path | Custom `GlobalAlloc` counter wrapping steady-state `process` / `step` loops | Exactly `0` heap allocations and `0` deallocations after initialization. |
| DSP & BER Suite | `cargo test --workspace --release` seeded loopback, lock, and Monte Carlo gates | `100%` pass across EVM, CFO/SFO pull-in, and `Eb/N0` implementation-loss bounds. |
| Portable WASM Build | `cargo check -p sdr-dsp -p sdr-mod -p sdr-sync -p sdr-fec -p sdr-viz -p sdr-ofdm -p sdr-channel -p sdr-proto --target wasm32-unknown-unknown` | Clean cross-target compilation with zero OS-coupled dependencies in core crates. |
| WebGPU Feature Gate | For `sdr-viz`: `cargo check --features webgpu --target wasm32-unknown-unknown`, `cargo clippy --features gpu-tests --all-targets -- -D warnings` & `cargo test --features gpu-tests --test gpu_waterfall --test gpu_scatter` | Clean `wasm32` type check and lint; texture and vertex buffer writes pass validation on a no-op device. CI runs the GPU memory read-backs with `-- --ignored` on the Mesa software Vulkan adapter and prints the adapter name. |
