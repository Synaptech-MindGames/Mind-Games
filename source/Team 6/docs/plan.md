# Plan

## Phase 1

### Current to do

- There are two wireless modes, figure out which one we will use and focus on depending on accuracy and the frequenies it allows us
- Brainstorm games with these frequencies afterwords
- Figure out the different types of focus
- Figure out how motor movement influences these frequencies


### Download EEG Software

There are two programs
OpenBCI GUI 
    - Receives the data from the EEG and puts it into csv files but DOES NOT stream to programs
LSL
    - Adds an option to do direct data streaming from the GUi to your programs

We are going to request a bunch of csv's and txt files for different situations to test with our version of mindball.

This way we can actually test our program before we do live testing.

- https://openbci.com/downloads
    - Actually receives the data 
- https://github.com/sccn/labstreaminglayer
    - Takes a live 

### Objective 1: Figure out exactly what research we can do while Team 4 is working their magic

- The types of focus
- What sort of waves/focus we focus on, or do a little bit of everything
- Motor movements and how they affect these brain waves and different types of focus
- Identify the frequencies openbci Ultracortex Mark IV with CytonDaisy Board (16 channels) identifies, and relate them to motor movement studies

### Objective 2: Figure out the frequencies the openbci Ultracortex Mark IV with CytonDaisy Board (16 channels) can measure.

#### Frequencies the BCI picks up

1. Delta
    - 0.5–4 Hz
    - Associated mainly with slow-wave sleep/drowsiness; not a specific focus signal
2. Theta
    - 4–8 Hz
    - Can vary with working-memory/task demands; not uniquely tied to focus
3. Alpha
    - 8–13 Hz
    - Often decreases in task-relevant areas during attention; context and location matter
4. Mu (sensorimotor)
    - 8–13 Hz
    - Sensorimotor rhythm that often decreases during movement or motor imagery
5. Beta
    - 13–30 Hz
    - Sensorimotor/cognitive activity; changes are task-dependent, not a standalone focus measure
6. Low gamma
    - 30–45 Hz
    - Scalp readings in this range are easily contaminated by muscle activity
7. Higher gamma
    - 45–62.5 Hz
    - No validated focus association established here; 62.5 Hz is the Nyquist limit only at 125 Hz sampling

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
    - Affects sensorimotor mu/beta activity, with possible muscle and electrode-motion artifacts; not a focus-specific marker
2. Foot moving up and down. (right AND left)
    - Affects sensorimotor activity and movement artifacts; exact effects depend on task and channels
3. Left/right hand motor imagery
    - May change sensorimotor mu/beta activity; requires labeled trials and target-headset validation

## Phase 2

### Minigame brainstorming

1. Hand magic stuff
2. Analyze alternative focus and each person’s ability to maintain focus as compared to their counterparts
3. No clue from here, gl to us
4. Pico park recreation! That would be fun as hell
