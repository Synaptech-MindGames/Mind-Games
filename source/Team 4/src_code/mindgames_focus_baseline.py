"""Mind Games: first EEG band-power/engagement experiment from an LSL stream.

Usage:
  conda install -c conda-forge numpy scipy matplotlib pylsl
  python mindgames_focus_baseline.py --name obci_eeg1 --seconds 40

Works with live OpenBCI GUI LSL or a recording replayed into LSL.
The score is an experimental EEG engagement proxy, NOT validated focus.
"""
import argparse
import time

import matplotlib.pyplot as plt
import numpy as np
from pylsl import StreamInlet, resolve_streams
from scipy.signal import welch

BANDS = {"theta": (4.0, 8.0), "alpha": (8.0, 13.0), "beta": (13.0, 30.0)}


def estimate_bands(window: np.ndarray, sfreq: float):
    """Return median channel-wise band powers and engagement ratio."""
    freqs, psd = welch(window, fs=sfreq, axis=0,
                       nperseg=min(window.shape[0], round(2 * sfreq)))
    df = freqs[1] - freqs[0]
    powers = {}
    for name, (low, high) in BANDS.items():
        mask = (freqs >= low) & (freqs < high)
        powers[name] = float(np.median(np.sum(psd[mask, :], axis=0) * df))
    ratio = powers["beta"] / max(powers["alpha"] + powers["theta"], 1e-12)
    return powers, ratio


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--name", default="obci_eeg1")
    ap.add_argument("--seconds", type=float, default=40.0)
    args = ap.parse_args()

    streams = resolve_streams(wait_time=10.0)
    matching = [stream for stream in streams if stream.name() == args.name]
    if not matching:
        print("Available streams:", [(s.name(), s.channel_count()) for s in streams])
        raise SystemExit("LSL stream not found. Start the GUI's LSL output or recording replay.")
    info = matching[0]
    sfreq = float(info.nominal_srate())
    if sfreq <= 0:
        raise SystemExit("Stream has no nominal sampling rate; inspect its metadata first.")
    inlet = StreamInlet(info)
    print(f"Receiving {info.name()}: {info.channel_count()} channels at {sfreq:g} Hz")
    print(f"Collecting {args.seconds:g} seconds. Keep the GUI stream/replay running.")

    chunks, clock_stamps = [], []
    t0 = time.monotonic()
    last_samples = t0
    while time.monotonic() - t0 < args.seconds:
        samples, stamps = inlet.pull_chunk(timeout=0.5, max_samples=512)
        if samples:
            chunks.extend(samples)
            clock_stamps.extend(stamps)
            last_samples = time.monotonic()
        if time.monotonic() - last_samples > 5.0:
            print("No new samples for 5 seconds; stopping early.")
            break

    eeg = np.asarray(chunks, dtype=float)
    ts = np.asarray(clock_stamps, dtype=float)
    if eeg.ndim != 2 or len(eeg) < round(4 * sfreq):
        raise SystemExit("Need at least 4 seconds of EEG data; check stream/playback.")
    if not np.isfinite(eeg).all():
        raise SystemExit("Non-finite EEG values detected; inspect the data quality first.")

    print("EEG array:", eeg.shape)
    print("LSL timestamp interval median:", np.median(np.diff(ts)), "seconds")
    print("Signal units are inherited from the GUI; verify them in GUI settings/metadata.")

    window_n = round(4.0 * sfreq)
    step_n = max(1, round(0.5 * sfreq))
    result_times, scores = [], []
    all_powers = []
    for end in range(window_n, len(eeg) + 1, step_n):
        powers, ratio = estimate_bands(eeg[end - window_n:end], sfreq)
        result_times.append(ts[end - 1] - ts[0])
        scores.append(ratio)
        all_powers.append(powers)

    print(f"Produced {len(scores)} scores. First 5: {np.round(scores[:5], 3).tolist()}")
    np.savetxt("focus_baseline.csv",
               np.column_stack([result_times, scores,
                                [[p['theta'], p['alpha'], p['beta']] for p in all_powers]]),
               delimiter=",", comments="", fmt="%.8g",
               header="time_from_start_s,engagement_ratio,theta_power,alpha_power,beta_power")
    print("Saved results to focus_baseline.csv")

    fig, ax = plt.subplots(figsize=(9, 4))
    ax.plot(result_times, scores)
    ax.set(xlabel="Time since beginning of captured LSL data (s)",
           ylabel="Beta / (Alpha + Theta)",
           title="EEG engagement index (experimental, not verified focus)")
    fig.tight_layout()
    fig.savefig("focus_baseline.png", dpi=160)
    print("Saved graph to focus_baseline.png")
    plt.show()


if __name__ == "__main__":
    main()
