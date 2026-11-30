# Plan

## Phase 1

### Current to do

- Prefer wireless USB dongles over the Wi-Fi Shield; verify reliability, sample rate, and reconnection with the target headset.
- Brainstorm games with these frequencies afterwords
- Figure out the different types of focus
- Figure out how motor movement influences these frequencies


### EEG acquisition and streaming

OpenBCI GUI
    - Can be used for manual inspection and CSV recording; it is not the required interface acquisition path.
BrainFlow
    - Embedded, replaceable hardware backend. The interface owns headset connection management, data acquisition, multi-headset management, and reconnection.
LSL
    - Optional for external or network EEG streams; direct hardware acquisition does not depend on it.
Interface-to-game
    - TCP + MessagePack.

Four-headset compatibility and performance require hardware validation.

We are going to request a bunch of csv's and txt files for different situations to test with our version of mindball.

This way we can actually test our program before we do live testing.

- https://openbci.com/downloads
- https://github.com/sccn/labstreaminglayer

### Objective 1: Figure out exactly what research we can do while Team 4 is working their magic

- The types of focus
- What sort of waves/focus we focus on, or do a little bit of everything
- Motor movements and how they affect these brain waves and different types of focus
- Identify the frequencies openbci Ultracortex Mark IV with CytonDaisy Board (16 channels) identifies, and relate them to motor movement studies

### Objective 2: Figure out the frequencies the openbci Ultracortex Mark IV with CytonDaisy Board (16 channels) can measure.

#### Frequencies the BCI picks up

1. Delta
    - 0.5–4 Hz
    - Associated with ___
2. Theta
    - 4–8 Hz
    - Associated with ___
3. Alpha
    - 8–13 Hz
    - Associated with ___
4. Mu (sensorimotor)
    - 8–13 Hz
    - Associated with ___
5. Beta
    - 13–30 Hz
    - Associated with ___
6. Low gamma
    - 30–45 Hz
    - Associated with ___
7. Higher gamma
    - 45–62.5 Hz
    - Associated with ___

#### Different types of established focus

1. Focused (Selective) Attention
2. Sustained Attention
3. Alternating Attention
4. Divided Attention
5. Top-Down (Goal-directed) vs. Bottom-Up (Stimulus-driven) attention

### Objective 2: Figure out the motor movements and their impacts

#### Sources

- https://www.nemar.org/dataset/nm000328
    - Upper/lower hand/foot movement affecting EEG data
- https://data.mendeley.com/datasets/x8psbz3f6x/2
    - Provides EEG data samples

#### Motor Movements

1. Hand closing/opening
    - Affects ___
2. Foot moving up and down. (right AND left)
    - Affects ___
3. 
    - Affects ___

## Phase 2

### Minigame brainstorming

1. Hand magic stuff
2. Analyze alternative focus and each person’s ability to maintain focus as compared to their counterparts
3. No clue from here, gl to us
4. Pico park recreation! That would be fun as hell
