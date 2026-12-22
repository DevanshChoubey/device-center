# AirPods microphone while music stays in stereo (Linux): feasibility

Written 2026-12-22. A study: no wire id and no dependency was added, and nothing here is sent. The one code change masks
microphone sound in `dcx --trace-frames` and `dcx record`. **Not tested on hardware.** This is
not legal advice; the patent part states facts and leaves the question open.

## Recommendation

**No-go for a release now. Go for a passive capture by an AirPods owner**, which sends nothing from this app (see
[Smallest safe experiment](#smallest-safe-experiment)). Three things block a release:

1. **The start and stop messages have one origin.** Every implementation read that names its source copies them from
   LibrePods pull request 655. Other owners used them with success, but that is one source used many times. Our rule for an id BudsLink does
   not have asks for two independent sources (rule H2), so both messages must stay unsent.
2. **Stop may not put the earbuds back.** One owner reports that after the stop message music keeps playing from one
   earbud. The known remedy turns the sound profile off and on, which interrupts the music.
3. **AAC-ELD patents.** A decoder with a compatible copyright licence exists and is already on many Linux systems. Whether a
   patent licence is needed is a question for the owner, and perhaps a lawyer.

The technical path is sound: in the tests below the FFmpeg that Ubuntu ships decoded this exact format, with nothing
linked into our program.

## How it works

The normal headset profile (HFP) carries the microphone and also replaces the stereo music link (A2DP) with call quality. AirPods can instead send the
microphone over Apple's accessory protocol (AAP), the L2CAP channel this app already uses for battery and noise
control. A2DP is not involved, so music keeps its quality.

| Fact | Value | Source |
| :--- | :--- | :--- |
| Channel | L2CAP, PSM `0x1001`, the existing AAP link | [L1] `aacp_audio.rs:2` |
| Start | `04 00 04 00 58 00 00 00 09 00 00 01 82 00 00 00 04 96 00` | [L1] `aacp.rs:30-33` |
| Stop | `04 00 04 00 58 00 00 00 02 00 03 01` | [L1] `aacp.rs:34-36` |
| Audio packet | Header `04 00 04 00`, type `58 00`, subtype `01 00`, 22 bytes in all before the first frame | [L1] `aacp_audio.rs:4-20` |
| Frames in a packet | Repeated: timestamp (4 bytes, little endian), length (1 byte), one AAC-ELD frame | [L1] `aacp_audio.rs:22-41` |
| Codec settings | AudioSpecificConfig `F8 E6 30 00` | [L1] `eld.rs:14` |
| Sound | Mono, 480 samples a frame, played at 64 kHz | [L1] `eld.rs:2,9-11` |

What we can and cannot say about these:

- Read by the MPEG-4 layout, `F8 E6 30 00` is object type 39 (AAC-ELD), 48 kHz, one channel, 480-sample frames, no error
  resilience tools and **no low-delay SBR**. The last point matters: FFmpeg's decoder has no low-delay SBR.
- The settings say 48 kHz but the sound is 64 kHz. The frame rate agrees: an owner measured 133 frames a second [J], and
  64000 / 480 = 133.3. 48 kHz would give 100.
- In both control messages the two bytes at offset 8 (`09 00`, `02 00`) equal the number of bytes that follow. That is our
  reading. Nobody states what the start payload `00 01 82 00 00 00 04 96 00` means, so we must not vary it.
- The 22-byte header is unexplained beyond its first 8 bytes. No page read publishes a real audio packet.
- No answer to start or stop is documented. The only known sign of success is that audio packets arrive or cease.

## Evidence

"Hardware" is what the author or a commenter says; nobody states the AirPods firmware except [J].

| Implementation | Origin of the messages | Decoder | Hardware claimed | Reported problems |
| :--- | :--- | :--- | :--- | :--- |
| [L1] LibrePods PR 655, commit `99b0e58`, Linux; AGPL-3.0; open when read | Its description credits a LibrePods maintainer's own Bluetooth captures, not published on the pages read | FFmpeg, linked | AirPods Pro 3 (Fedora 44); Pro 2 with a recovery step after stop [s] | Stalls (restart after 2 s); "corrupted" music link after start or stop; fell back to call profile; mic mixed into desktop sound (fixed) |
| [J] Jaron-Wilson/crossdevice-audio PR 2, Android; merged 2026-11-26 | PR 655 and the LibrePods Android branch | Not noted | **AirPods Pro 2 (A3047/A3048), build `81.2675000075000000.6421`** | Stalls after about 0.2 s at times; music link drops about 5 s after a stream is abandoned; start is ignored during a call |
| [O] thisisgm/omarchy-pods PR 74, Linux; closed, replaced by a rewrite | PR 655 | FFmpeg, linked | AirPods Max 2 (A3454): 700 packets, 2800 frames, four a packet, no decode error | Stale "armed" state after the link was lost |
| [B] borislisandro/librepods PR 1, Linux; merged 2026-11-09 | A LibrePods fork | Not noted | AirPods Pro (A3063), Fedora 44 | **After stop, music plays from one earbud only**; no audio while neither earbud is worn (49 restarts in two minutes) |
| [H] han-um/USBPods-Pico2W-2-way-audio-implement; GPL-3.0 | "Direct translations" of PR 655 | FDK, built in | AirPods Pro 3 only, about a week of daily use | First sound can take a couple of seconds |
| [G] giiyms/usbpods-max; GPL-3.0 | PR 655 | FDK | AirPods Max 2 (A3454), 2026-09-02 | The computer's own Bluetooth can take the link |
| [S] superninjv/airpods-helper v0.3.0, Linux | PR 655 | FDK, loaded at run time | None of its own: decode tested with synthetic sound | Says real AirPods are untested |
| [D] DriftDeV/linpods, Linux; GPL-3.0 | Not stated (port of WPods) | GStreamer with FFmpeg | AirPods Pro 2 | Needs the automatic switch to the headset profile turned off |
| [M] haileyok/MagicPodsLinux, `hailey/mac-parity` | Not stated | Not stated | AirPods Pro 2, end to end | Same switch; heavy PipeWire changes can break routing |
| [A] abdulloh404/airpods-linux | Not stated | FDK 2.0.2, built in | Not stated | Turns the music profile off for a moment at start and stop |
| [X] Xzzz0/openpods, Linux; GPL-3.0 | Not stated (based on WPods) | FDK | Not stated | WirePlumber 0.5.18 crashed when its setting was changed while running |
| RaihanStark/airpods-tui, Linux | Not read | Not read | AirPods Pro 2 USB-C only (search result) | Not read |

[s] From an automatic summary of the end of a long page, not read word for word.

**Independence.** The one possible second source is a Wireshark plug-in, pabloaul/apple-wireshark commit `766db19`
(2026-04-29, before PR 655). It names message type `0x58` "Microphone Stream?", with the question mark, and reads subtype `0x0001`. It guesses
the Opus codec and has neither the start nor the stop bytes. It supports the type, not the messages. Projects that do not state an origin
are not proof of independence.

**Not proven anywhere we read:** AirPods 1 to 4, AirPods 5, the first AirPods Max, any Beats model. WPods lists AirPods 4 and 5 for its
Windows version without saying how it works. No behaviour with an iPhone connected at the same time was found.

## Decoder: copyright licence

| Decoder | Licence | Fits AGPL-3.0-or-later? | Decodes this stream? |
| :--- | :--- | :--- | :--- |
| FFmpeg `aac` (libavcodec) | LGPL-2.1-or-later; Debian and Ubuntu builds are GPL-2-or-later, one variant GPL-3-or-later [P1] | Yes: "or later" includes version 3, which may be combined with the AGPL | **Yes**, tested below |
| GStreamer `avdec_aac` | Plug-in LGPL [P2]; uses the FFmpeg above | Yes | Not tested; uses the same decoder. [D] uses it |
| Fraunhofer FDK AAC | Its own licence | **Disputed.** The FSF calls it free but incompatible with every GPL version [F]. Debian's note on the original library says the same [F]. Fedora's lawyers consider it compatible for the stripped version, because they believe its patents have ended [P3] | **Yes**, tested below, also with the stripped version |

FDK section 3 grants no patent licence and permits use "only for purposes that are authorized by appropriate patent
licenses" [P3]. With the FSF and Fedora in disagreement we should not use it, link it or load it by name.

If a system's FFmpeg was built with FDK, the program must ask for the decoder named `aac`, which is FFmpeg's own.

### What we measured

In a cloud container with Ubuntu 24.04, FFmpeg 6.1.1-3ubuntu5 and libfdk-aac 2.0.2-3~ubuntu4 (the stripped version), on a generated
1 kHz tone, on 2026-12-22. No recording of a person and no AirPods data was used. The test programs are not in the repository.

| Test | Result |
| :--- | :--- |
| FDK made 1000 AAC-ELD frames (48 kHz, mono, 480 samples, no SBR) | Its settings were `F8 E6 30 00`, the same four bytes as [L1] |
| FFmpeg `aac` decoded them | 1000 of 1000; the tone held 99.98% of the energy |
| Same at 60 kbit/s, and with 512-sample frames (settings `F8 E6 20 00`) | 1000 of 1000 each |
| Same at 16 kHz (settings `F8 F0 30 00`) | **0 of 1000**, while FDK decoded all. An outside project reports the same failure for that setting [E] |
| `ffmpeg` as a separate program, fed the frames through a pipe in packets of four at real speed | Decoded; the last sound of a packet came out about 31 ms after the packet went in, which is one packet |

So FFmpeg's AAC-ELD support is good enough for this setting, not in general. A synthetic tone does not prove that it
decodes what real AirPods send; [L1] and [O] say it does. The often repeated statement that the stripped FDK decodes only
AAC-LC is not true of Ubuntu's version: it decoded AAC-ELD without SBR.

### What the distributions ship

| | FFmpeg's `aac` decoder | FDK |
| :--- | :--- | :--- |
| Ubuntu 24.04 | Yes, in universe, checked in the container | Stripped version, in universe, checked |
| Debian | In its main section; the Ubuntu package derives from it. The current Debian package was not opened | Full version in non-free for Debian 13 and 14 [R]. A 2025 post says the stripped version was refused, after an objection by the security team [R] |
| Fedora | **Not confirmed.** `ffmpeg-free` is a reduced build; whether it has the `aac` decoder, and for which profiles, must be checked on a Fedora computer | Stripped version, `fdk-aac-free` [R] |

## Decoder: patents

Facts found:

- The Via LA licence for AAC covers AAC-ELD by name, according to a forum post that quotes its programme text [V1].
- Via LA says that makers of end-user encoder or decoder products need a licence, that no fee is due for distributing
  AAC sound, and that code "including in open source software" may need licences from the patent holders [V2].
- Wikipedia, from a patent list in a company filing, gives 2028 for the last baseline AAC patent and 2031 for the last
  patent on the extensions [V3]. Another page could not confirm that against the pool's own list, and patents
  of later members may be missing.
- Fedora ships AAC-LC because it believes those patents have ended. That belief does not extend to AAC-ELD [P3].
- Debian says it "will not knowingly distribute software encumbered by patents" [V4], and ships FFmpeg. We found no Debian
  statement on AAC-ELD.
- LibrePods lists "if we need a patent license" as an open task in PR 655.

**Open question for the owner:** is a program that contains no decoder, and hands the frames to a decoder the user's
system already has, a "decoder product" in the countries where it is offered? Not bundling keeps FFmpeg's code out of
our packages; nobody we read says that it settles the patent question. The Flatpak differs: its runtime comes from
Flathub, not from the user's distribution, and must be looked at separately.

## Privacy design

This is a microphone. These rules come before any convenience.

1. **Off by default, and never remembered as on.** After a start of the app, a reconnect, a resume from sleep or a stall, it is off.
2. **Start only by a click** on the switch, or by one typed `dcx` command that runs until Ctrl-C. Another app that opens
   the microphone never starts it (LibrePods does start it that way). Nor does a shortcut, a profile, an automation or a login.
   While it is off, no virtual microphone exists, so no app can choose it.
3. **Always visible.** The page, the device list and the tray show "Microphone on" with a stop button, from the moment
   start is sent until the stop is confirmed. The window's state never says "off" because we asked; it says so after packets have
   ceased. The tray icon changes shape, not only colour. If the desktop has no tray, the app sends a notification that stays.
   If neither can be shown, the switch refuses to start.
4. **On, stop, link lost and unknown are separate states:**

| State | Shown | Virtual microphone |
| :--- | :--- | :--- |
| Off | "Off" | Does not exist |
| Not available | The reason: model not proven, no decoder on this computer, no PipeWire, in a call, not connected | Does not exist |
| Starting | "Starting…", counted as on | Not yet offered |
| On | "Microphone on", the time, "Stop" | Exists |
| No sound arrives | "On, but no sound arrives": say whether the earbuds are reported out of the ears. **No silent restart**: stop after 5 s and say so | Exists, silent, then removed |
| Stopping | "Stopping…", still counted as on | Removed first |
| Stop not confirmed | "The earbuds did not confirm that the microphone is off. Put them in the case, or disconnect them." Never "Off" | Does not exist |
| Link lost | "Connection lost", never "Off" as a confirmed fact | Removed at once |

5. **Confirmation.** On means audio packets arrive. Off means none arrived for a time that hardware must tell us (first guess 1 s). An audio packet
   while the state is off is an incident: drop it undecoded, show it, and offer stop.
6. **Nothing is kept.** Sound is never written to disk, never logged, and lives only in bounded queues that drop the oldest frame.
   - **Done (2026-12-22):** `dcx --trace-frames` and `dcx record` keep only the type, subtype and length of a type `0x58`
     packet (`dc-protocol/src/airpods/scrub.rs`). Only the two control forms above pass whole; anything that may be sound is masked. The
     session logs a packet's type number only, and the app writes no crash report. A core dump made by the
     operating system holds the app's memory, which this cannot mask.
   - Packet lengths and times remain, and can show when someone speaks. Leave these packets out of a recording once the microphone exists.
   - Sound goes through private pipes or PipeWire, never through a named FIFO or a TCP port. LibrePods uses a named FIFO,
     and its author notes that other programs of the user can read it [s].
7. **Any app of the user can record from the virtual microphone while it is on.** PipeWire offers it like every microphone. The page
   says so and, where PipeWire tells us, names the apps that are recording.

### Stopping when things go wrong

| Event | What stops it |
| :--- | :--- |
| Switch, app close, logout, SIGTERM | Remove the virtual microphone, send stop, wait up to 2 s for packets to cease, then close the link |
| Suspend | The same, before sleep, holding a logind delay lock |
| Link lost | Remove the virtual microphone. A reconnect never starts it again |
| Panic or SIGKILL of the app | The kernel closes our end of the pipes and the PipeWire connection, so no app receives sound. A small **watcher process**, started with the microphone, holds a copy of the L2CAP socket and one end of a pipe; when the pipe closes it sends stop and exits |
| Watcher dies | The app stops the microphone |
| Both killed, power cut, kernel crash | We can send nothing. The kernel or the radio drops the link. Whether the earbuds then stop by themselves is **unknown**; [J] sees the music link drop about 5 s after an abandoned stream, which suggests that they notice |

At the next start the app does not send stop on its own. It watches for audio packets, and shows and offers stop if any
arrive. The watcher needs its own review: it is a second sender of a wire message, so its bytes must come from the same guard.

## Reaching other apps

A PipeWire node of class `Audio/Source`: mono, 64 kHz, with a name that says what it is ("Walk Pods microphone (Device Center)").
PipeWire converts the rate for apps that want 48 kHz.

Measured with PipeWire 1.0.5 in the container:

- A source made by a client (`pw-cat` with `media.class=Audio/Source`) was offered to other apps, and **vanished when that client
  was killed with SIGKILL**.
- A source made with `module-pipe-source`, as in LibrePods, was **still there after the program that loaded it had exited**, and its FIFO had
  mode `rw-rw-rw-`. In a normal session the folder around it is private to the user; it still is the wrong tool here.

So the source must belong to a client of ours. Ways to build it:

| Way | For | Against |
| :--- | :--- | :--- |
| Run the system's `ffmpeg` and `pw-cat` as child processes joined by pipes (**preferred for a first version**) | No new dependency, no `unsafe`; the app already runs `pw-dump` and `wpctl`; a decoder crash on bad data does not reach the app; missing programs give a clear reason | Raw frames need a container on the pipe (Matroska worked); adds about 30 ms; children need the same crash care |
| `pipewire` crate (0.10.1, MIT) and FFmpeg loaded at run time | Lower delay, direct view of who records | Needs an FFI crate with `unsafe` (rule B1), and FFmpeg's data layout changes between major versions |
| GStreamer pipeline | One stable interface | Large dependency; extra package |

**Delay.** One frame is 7.5 ms and [O] saw four a packet, so 30 ms pass before a packet is sent. [A] holds 40 to 80 ms to even
out the radio. With 30 ms for the child process and one or two PipeWire periods, our **estimate** is 110 to 180 ms, without the
earbuds' own delay. Nobody has published an end-to-end measurement. That is fine for calls and dictation, not for live monitoring. The
earbuds' clock and the computer's differ, so a long call needs small rate corrections or a rare dropped frame.

**The normal headset profile.** It stays, and is the way to use the microphone when this one is off.

- WirePlumber switches a headset to the call profile when an app records from it, and does so by default
  (`bluetooth.autoswitch-to-headset-profile`) [W]. An app that records from our source does not need that, but an app whose default
  microphone is the headset does. [D], [M] and [X] all ask for the switch to be off.
- The app already has this control as **"Keep music quality"** (`dc-desktop/src/mic.rs`). The microphone needs it on. The page asks the user to
  turn it on; it is not changed silently, and the default microphone is never changed without a click.
- During a call on the normal profile the start message is ignored [J], so the switch is not available then.
- The music link may need a reset (profile off, then back) after start and after stop [L1]. That stops the music for a moment, may pause
  players, and changes a system setting. We would not do it unasked: the page would offer "Restart sound" if hardware shows a need.

**Our AAP link.** The same L2CAP channel carries battery and noise control. Audio must be split off where packets are
received, into its own bounded queue that drops. Today `receive_packets` waits when its queue is full (`dc-transport/src/bluez/link.rs`), so
a slow listener would hold up battery reports. Its buffer of 65535 bytes is large enough. Conversational
awareness lowers the music when the user talks; LibrePods turns it off during recording. We do not send that setting (it is on our
never-sent list), so the page would tell the user.

## Smallest safe experiment

**Stage 1, passive: nothing is sent by us and no decoder is needed.** It answers the first blocker. This is the guide for an owner of
AirPods Pro 2, Pro 3 or Max 2 and an Apple device on which the same stream runs. Not tried by us.

1. **Be alone in a silent room and do not speak until step 5 is done.** The capture will hold the microphone's sound. Do not take calls,
   type passwords or use other Bluetooth devices: a system capture can hold their data too.
2. Write down the AirPods model number (A followed by four digits) and firmware, the Apple device's model and OS version, and the date.
3. Turn on Apple's Bluetooth logging for the device, following Apple's own instructions (we did not check its method or availability).
   Connect the AirPods, put both in the ears, and play music.
4. Start an audio recording that keeps the music in stereo (LibrePods' README says iOS does this over AAP). Write down the time. Wait 10 s,
   stop it, write down the time, wait 10 s. Do this three times. Note if music plays in both earbuds after each stop.
5. Turn the logging off, delete the audio recordings, and save the capture file on your own computer only.
6. Open it in Wireshark (its display filter is `btl2cap`) and find the L2CAP channel with PSM `0x1001`. Look for the packets whose data starts `04 00 04 00 58 00`.
7. Type what you share by hand into a new text file, from the list below. Then follow the last step of the list.

**Never share the capture file itself**, whole, trimmed or zipped, nor a screenshot of a packet's bytes.

| Share | Mask or leave out |
| :--- | :--- |
| Packets **to** the AirPods of type `58 00`, all bytes, if 32 bytes or shorter | Longer ones: only the first 8 bytes and the length |
| Packets **from** the AirPods of type `58 00` with subtype `01 00` (sound): time since the first packet, total length, first 8 bytes | **Every byte after the eighth.** This is your voice and your room |
| Packets from the AirPods of type `58 00` with any other subtype: the same three things | Every byte after the eighth, because we do not know what they hold |
| Model, firmware, OS version, the times of start and stop, and whether both earbuds played | Bluetooth addresses, device names, serial numbers, Apple account, phone numbers |
| | Every other packet. Type `1D 00` holds the name and serial numbers |
| | Pairing data and link keys anywhere in the capture |

Last: search the text file for your name, the AirPods' name, their serial number and both Bluetooth addresses, forwards and with the
bytes reversed. Send it only if none is there. When it has been accepted, delete the capture.

The other header bytes and the frame lengths are worth having too, but only through a masking script that is written and tested first, not by
hand.

Pass: the captured start and stop equal the two messages above. Then they have a second, independent source. Fail or different: we send
nothing, and record what differs. If the Apple device uses another way (HFP, or another message), the stage says nothing against PR 655,
but the ids stay unsent.

**Stage 2, active: only after stage 1 passes and the owner agrees.** A separate test program, not the app: start, count packets for 10 s
without decoding or storing them, stop, count for 10 s more, exit. Run it with music playing and the volume low.

| To check on hardware | Why |
| :--- | :--- |
| Time from start to the first packet; from stop to the last | The timeouts for "on" and "off" |
| Does music play in both earbuds during, after stop, and 30 s later? | The report in [B] |
| If not, does disconnecting restore it, without a profile reset? | Decides whether "Restart sound" is needed |
| Kill the program with SIGKILL: do packets cease, and when? Is the next connection normal? | The crash design |
| Put both earbuds in the case, then one | [B] reports no sound when neither is worn |
| Start during a phone call, and with an iPhone connected as well | [J]; the iPhone case is unknown |
| Frames a packet, packet lengths, timestamp step | The splitter's limits |

**Stage 3:** decode a tone, then a voice the owner chooses to record, with the owner's own system FFmpeg. Check delay and one hour of drift.

## Not done, and why

- **No codec in `dc-protocol` and no mock.** They were to be made only if the decoder question had a clean answer and with tests from
  published captures. Copyright has one, patents do not, and no published capture of an audio packet was found; a test
  would have checked our own invention (rule A6). The states above are ready to be drawn.
- **Nothing was added to the guard.** When the family is next changed, `58` belongs on the never-sent list in `airpods/guard.rs`, as an explicit refusal.

## Decisions for the owner

1. Patents: is using the system's FFmpeg for AAC-ELD acceptable, for the packages and for the Flatpak? Is a lawyer's view wanted first?
2. May we ask an AirPods owner for the passive capture (stage 1)? A masking script would allow more to be shared.
3. Is a start by click only right, although other apps then find the microphone only after the user turned it on?
4. If stop leaves music in one earbud, is a feature with "Restart sound" acceptable, or is that a no?
5. Are child processes (`ffmpeg`, `pw-cat`) acceptable as optional programs?

## Sources

Read 2026-12-22. Only facts were taken; no code was copied or run. Several sites could not be opened from the study's environment, so
the entries marked "search" rest on search results that quote the page and should be opened before anything relies on them.

- [L1] librepods-org/librepods, pull request 655, commit `99b0e580a93f2a26647f89816895ca1e5f70a3ec`, `linux-rust/src/bluetooth/aacp.rs`, `linux-rust/src/bluetooth/aacp_audio.rs`,
  `linux-rust/src/audio/eld.rs`, `hires_mic.rs`, `output.rs` (read in a clone), and <https://github.com/librepods-org/librepods/pull/655> (first half read, the rest as a summary)
- [J] <https://github.com/Jaron-Wilson/crossdevice-audio/pull/2>, commits `bc484d0`, `0e54ebd`
- [O] <https://github.com/thisisgm/omarchy-pods/pull/74>, commit `8ee811e85f6fb0a89d72f4b637002483dc4f08cd`
- [B] <https://github.com/borislisandro/librepods/pull/1>, commit `c3f4fef`
- [H] <https://github.com/han-um/USBPods-Pico2W-2-way-audio-implement>; [G] <https://github.com/giiyms/usbpods-max>
- [S] <https://github.com/superninjv/airpods-helper/releases/tag/v0.3.0>, commit `ace961aefc577c3512db5cff786e4ba25fbc4a6a`
- [D] <https://github.com/DriftDeV/linpods>; [M] <https://github.com/haileyok/MagicPodsLinux/tree/hailey/mac-parity>;
  [A] <https://github.com/abdulloh404/airpods-linux>; [X] <https://github.com/Xzzz0/openpods>; WPods <https://github.com/fpndev/WPods> (project pages, which name no commit)
- airpods-tui: search results only; the repository was not opened
- Wireshark plug-in: <https://github.com/pabloaul/apple-wireshark/commit/766db197e07aa8735d4b6b03ceced44cee237d69>
- [E] <https://github.com/homebridge-plugins/homebridge-eufy/pull/1152>
- [P1] `/usr/share/doc/libavcodec60/copyright` and [P3] `/usr/share/doc/libfdk-aac2/copyright` in the Ubuntu 24.04 packages; [P2] `gst-inspect-1.0 avdec_aac`, gstreamer1.0-libav 1.24.1
- [F] <https://www.gnu.org/licenses/license-list.html#fdk>, <https://metadata.ftp-master.debian.org/changelogs/non-free/f/fdk-aac/stable_copyright> (search)
- [R] <https://repology.org/project/fdk-aac/packages>, <https://www.openwall.com/lists/oss-security/2025/08/13/9>, <https://packages.fedoraproject.org/pkgs/fdk-aac-free/fdk-aac-free/index.html> (search)
- [V1] <https://forum.doom9.org/showthread.php?p=2027355>; [V2] <https://www.via-la.com/licensing-programs/aac/>; [V3] <https://en.wikipedia.org/wiki/Advanced_Audio_Coding>; [V4] <https://www.debian.org/legal/patent> (search)
- [W] <https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html> (search)
- FFmpeg's first AAC-ELD support, without low-delay SBR: <https://ffmpeg.org/pipermail/ffmpeg-cvslog/2013-October/070045.html> (search)
