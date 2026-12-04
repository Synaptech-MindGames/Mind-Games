"""Mind Games: discover and inspect an OpenBCI GUI LSL EEG stream.

Run after starting a Time Series LSL stream in OpenBCI GUI:
    python lsl_test.py

Optional:
    python lsl_test.py --name <exact-stream-name>
"""

import argparse
import time
EXPECTED_CHANNELS = 8
EXPECTED_FREQUENCY = 125
from pylsl import StreamInlet, resolve_streams


def main():
    parser = argparse.ArgumentParser(description='Inspect an OpenBCI LSL EEG stream')
    parser.add_argument('--name', help='Exact LSL stream name if multiple EEG streams exist')
    args = parser.parse_args()

    print('Discovering LSL streams (5 seconds)...')
    streams = resolve_streams(wait_time=5.0)
    if not streams:
        raise SystemExit('No LSL streams found. Check that OpenBCI GUI is streaming over LSL.')

    for index, stream in enumerate(streams):
        print(f'[{index}] name={stream.name()!r}, type={stream.type()!r}, '
              f'channels={stream.channel_count()}, rate={stream.nominal_srate()} Hz')

    if args.name:
        candidates = [s for s in streams if s.name() == args.name]
    else:
        candidates = [s for s in streams if s.channel_count() == EXPECTED_CHANNELS
                      and s.nominal_srate() > 0
                      and s.type().lower() in ('eeg', 'time series', 'timeseries')]
        if not candidates:
            candidates = [s for s in streams if s.channel_count() == EXPECTED_CHANNELS
                          and s.nominal_srate() > 0]

    if len(candidates) != 1:
        raise SystemExit('Could not identify one 16-channel EEG stream. '
                         'Run again with --name followed by the exact name shown above.')

    info = candidates[0]
    print(f'Connecting to: {info.name()}')
    if abs(info.nominal_srate() - EXPECTED_FREQUENCY) > 1.0:
        print('WARNING: Expected approximately 125 Hz for Cyton + Daisy.')
    inlet = StreamInlet(info, max_buflen=30)
    n_total = 0
    start = time.monotonic()
    print('Receiving chunks for 10 seconds...')
    try:
        while time.monotonic() - start < 10:
            samples, timestamps = inlet.pull_chunk(timeout=1.0, max_samples=256)
            if not samples:
                print('No samples this second.')
                continue
            if len(samples[0]) != info.channel_count():
                print('WARNING: Unexpected per-sample channel count!')
            n_total += len(samples)
            print(f'{len(samples):3d} samples x {len(samples[0])} channels; '
                  f'LSL timestamp={timestamps[-1]:.3f}; '
                  f'first 3 values={samples[-1][:3]}')
    except KeyboardInterrupt:
        pass
    elapsed = time.monotonic() - start
    print(f'Total: {n_total} samples in {elapsed:.1f}s '
          f'(~{n_total/elapsed:.1f} received samples/sec, incl. startup delay)')
    print('NOTE: Confirm data units and whether GUI output is raw/filtered before saving.')


if __name__ == '__main__':
    main()
