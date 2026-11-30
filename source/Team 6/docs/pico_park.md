# Game plan

Pico park!!

The interface owns headset connection management, data acquisition, multi-headset management, and reconnection through BrainFlow as an embedded, replaceable hardware backend. LSL is optional for external or network EEG streams, and interface-to-game communication uses TCP + MessagePack.

Also we need to figure out the game engine
There will be three modes, BCI mode, WASD/space mode, and hand tracking mode

The target is up to 4 headsets connected to one device; compatibility and performance require hardware validation. The game is intended to support LAN play.

So

## Libraries

Language - Rust
Engine - Bevy 0.20.1
2D physics - Avian2D 0.8	
LAN multiplayer - Lightyear 0.31	
Networked physics - lightyear_avian2d 0.31	
Input management - Leafwing Input Manager 0.22	
Interface-to-game communication - TCP + MessagePack (rmp-serde)
Serialization - Serde	
Game UI - Bevy UI	
Audio - Bevy Audio	
Testing - cargo test + Proptest

## Goals

1. Prefer wireless USB dongles over the Wi-Fi Shield. Use LSL only for optional external or network EEG streams.

2. Investigate open source recreations of Pico park, and if none exist, gotta get to creating one.
    I am completely down for making everything in Rust (Helps AI catch bugs and create programs that actually run) and specifically choosing libraries in Rust that will help to minimize ai slop.

3. Confirm it'll work on all OS's.

5. Will connect through LAN hosting (Local Area Network hosting), specifically direct client-server networking over a private IPv4 network

6. 2D game. Use github.com/Vanndavid/picopark-online as a reference when recreating in rust + bevy

7. Request data samples
    1. Clench left hand and hold. plus sporadic hand clenches
    2. Clench right hand and hold plus sporadic hand clenches
    3. Blink for jump